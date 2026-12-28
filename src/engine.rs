// Vòng câu: quăng, shake, kéo. Chỉ đọc màn hình + giả lập chuột/phím, không can thiệp vào Roblox.
use crate::config::{AFTER, CAST, NAV_KEY, QUIT, SHAKE_MS, SHAKE_TIMEOUT_MS, SLOT, TOGGLE};
use crate::rodname;
use crate::vision::{self, Frame, Pilot, Skin, Vision};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(i32)]
pub enum Stage { Off, NoGame, Paused, Equip, Cast, Shake, Learn, Reel }
const STAGES: [Stage; 8] = [Stage::Off, Stage::NoGame, Stage::Paused, Stage::Equip, Stage::Cast, Stage::Shake, Stage::Learn, Stage::Reel];

static RUNNING: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);
static WORKED: AtomicU64 = AtomicU64::new(0); // ms
static STAGE: AtomicI32 = AtomicI32::new(0);
static FISH: AtomicU32 = AtomicU32::new(0);
static BAR: AtomicU32 = AtomicU32::new(0);
static BAR_W: AtomicU32 = AtomicU32::new(0);
pub static REELS: AtomicI32 = AtomicI32::new(0);
pub static INSIDE: AtomicI32 = AtomicI32::new(0);
pub static FRAMES: AtomicI32 = AtomicI32::new(0);
pub static KEYS_OFF: AtomicBool = AtomicBool::new(false); // đang đổi phím tắt trong app
pub static NO_SLOTS: AtomicBool = AtomicBool::new(false);
pub static ROD: Mutex<Option<Arc<Skin>>> = Mutex::new(None);
static LOG: Mutex<Option<(PathBuf, File)>> = Mutex::new(None);

pub fn stage() -> Stage {
    STAGES[STAGE.load(SeqCst) as usize]
}
pub fn set_stage(s: Stage) {
    STAGE.store(s as i32, SeqCst)
}
// cá, giữa thanh, độ rộng thanh; theo pixel trên track rộng 778
pub fn gauge() -> (f32, f32, f32) {
    let g = |a: &AtomicU32| f32::from_bits(a.load(SeqCst));
    (g(&FISH), g(&BAR), g(&BAR_W))
}
pub fn set_gauge(fish: f64, bar: Option<(f64, f64)>) {
    FISH.store((fish as f32).to_bits(), SeqCst);
    if let Some((x, w)) = bar {
        BAR.store((x as f32).to_bits(), SeqCst);
        BAR_W.store((w as f32).to_bits(), SeqCst);
    }
}
pub fn worked_secs() -> u64 {
    WORKED.load(SeqCst) / 1000
}
pub fn running() -> bool {
    RUNNING.load(SeqCst)
}
pub fn toggle() {
    if !RUNNING.fetch_xor(true, SeqCst) {
        NO_SLOTS.store(false, SeqCst);
    }
}
pub fn stop() {
    RUNNING.store(false, SeqCst);
    STOPPED.store(true, SeqCst);
    sleep(Duration::from_millis(80));
    hold(false);
}

fn ms() -> u64 {
    static T: OnceLock<Instant> = OnceLock::new();
    T.get_or_init(Instant::now).elapsed().as_millis() as u64
}
fn secs() -> f64 {
    static T: OnceLock<Instant> = OnceLock::new();
    T.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub fn start(quit_pressed: impl Fn() + Send + 'static) {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        hold(false); // đừng để chuột kẹt ở trạng thái đang giữ
        old(i);
    }));
    unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
    spawn(move || {
        let mut was = true;
        while !STOPPED.load(SeqCst) {
            let down = |k: i32| unsafe { GetAsyncKeyState(k) } < 0;
            let key = down(TOGGLE.get());
            if KEYS_OFF.load(SeqCst) {
                was = true;
            } else {
                if key && !was {
                    toggle();
                }
                was = key;
                if down(QUIT.get()) {
                    RUNNING.store(false, SeqCst);
                    quit_pressed();
                    return;
                }
            }
            sleep(Duration::from_millis(15));
        }
    });
    spawn(|| {
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
        let mut e = Engine { game: std::ptr::null_mut(), odd: false, usual_top: 87, last_slot: 0, bites: (0, 0), cut_off: false, name_ink: vec![], rod_slot: None };
        while !STOPPED.load(SeqCst) {
            if e.ready() {
                let t = ms();
                e.fishing();
                hold(false);
                WORKED.fetch_add(ms() - t, SeqCst);
                continue;
            }
            set_stage(if !running() { Stage::Off } else if find_game().is_none() { Stage::NoGame } else { Stage::Paused });
            sleep(Duration::from_millis(if running() { 100 } else { 50 }));
        }
    });
}

// Tự chạy trong số giây cho trước và ghi log + ảnh dải thanh câu, dùng để kiểm tra
pub fn record(seconds: f64, dir: &str) {
    if let Ok(f) = File::create(format!("{dir}/live.log")) {
        *LOG.lock().unwrap() = Some((dir.into(), f));
    }
    toggle();
    focus();
    sleep(Duration::from_secs_f64(seconds));
    stop();
}

fn log(s: String) {
    if let Some((_, f)) = &mut *LOG.lock().unwrap() {
        let _ = writeln!(f, "{} {s}", ms());
    }
}

fn shot(f: &Frame, name: &str) {
    if let Some((dir, _)) = &*LOG.lock().unwrap() {
        let _ = std::fs::write(dir.join(format!("s{}_{name}.bmp", ms())), bmp(f.w, f.h, &f.p));
    }
}

pub fn bmp(w: i32, h: i32, p: &[u32]) -> Vec<u8> {
    let mut b = b"BM".to_vec();
    for v in [54 + p.len() as i32 * 4, 0, 54, 40, w, -h, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    b.extend(p.iter().flat_map(|c| c.to_le_bytes()));
    b
}

fn find_game() -> Option<HWND> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> i32 {
        if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return 1;
        }
        let (mut name, mut n) = ([0u16; 512], 512);
        let ok = QueryFullProcessImageNameW(p, 0, name.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok != 0 && String::from_utf16_lossy(&name[..n as usize]).ends_with("\\RobloxPlayerBeta.exe") {
            *(out as *mut HWND) = h;
            return 0;
        }
        1
    }
    let mut h: HWND = std::ptr::null_mut();
    unsafe { EnumWindows(Some(each), &mut h as *mut HWND as LPARAM) };
    (!h.is_null()).then_some(h)
}

// Đưa Roblox ra trước
pub fn focus() {
    if let Some(h) = find_game() {
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
}

fn hold(on: bool) {
    // chạm chuột thật giữa chừng sẽ nhả nút mà macro không biết: nhìn trạng thái thật để bấm lại
    let lost = on && unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } >= 0;
    if HELD.swap(on, SeqCst) != on || lost {
        unsafe { mouse_event(if on { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }, 0, 0, 0, 0) };
    }
}

fn key(vk: u8) {
    unsafe {
        let sc = MapVirtualKeyW(vk as u32, 0) as u8;
        keybd_event(vk, sc, 0, 0);
        sleep(Duration::from_millis(15));
        keybd_event(vk, sc, KEYEVENTF_KEYUP, 0);
    }
}

struct Engine {
    game: HWND,
    odd: bool,
    usual_top: i32, // vị trí giao diện; cập nhật mỗi lần nhận ra bình thường
    last_slot: i32,
    bites: (u32, u64),     // số lần cá cắn và lần chờ lâu nhất (ms), để biết bao lâu là hụt
    cut_off: bool,         // lượt kéo trước bị ngắt giữa chừng (rời cửa sổ game): kéo tiếp thì vẫn là cần đó
    name_ink: Vec<u8>,     // hình chữ của tên cần lần trước, chưa đổi thì khỏi đọc lại
    rod_slot: Option<i32>, // x của ô để cần, biết được sau lần bấm đầu tiên
}

impl Engine {
    fn ready(&mut self) -> bool {
        if !running() || STOPPED.load(SeqCst) {
            return false;
        }
        unsafe {
            if self.game.is_null() || IsWindow(self.game) == 0 {
                self.game = find_game().unwrap_or(std::ptr::null_mut());
            }
            !self.game.is_null() && GetForegroundWindow() == self.game
        }
    }

    fn wait(&mut self, for_ms: u64) -> bool {
        let end = ms() + for_ms;
        while ms() < end {
            if !self.ready() {
                return false;
            }
            sleep(Duration::from_millis(5));
        }
        true
    }

    fn client(&self) -> Option<(i32, i32, i32, i32)> {
        let (mut r, mut o) = (RECT::default(), POINT::default());
        unsafe { (GetClientRect(self.game, &mut r) != 0 && ClientToScreen(self.game, &mut o) != 0).then_some((o.x, o.y, r.right, r.bottom)) }
    }

    fn capture(&self) -> Option<Frame> {
        let (ox, oy, cw, ch) = self.client()?;
        if cw < 400 {
            return None;
        }
        let s = cw as f64 / 1919.0;
        let x = ox + (cw as f64 / 2.0 - vision::CX as f64 * s) as i32;
        let y = oy + (ch as f64 * 0.74) as i32;
        let (w, h) = ((vision::WIDTH as f64 * s) as i32, (ch as f64 * 0.255) as i32);
        let (fw, fh) = (vision::WIDTH, (h as f64 / s) as i32);
        unsafe {
            let src = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(src);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: fw, biHeight: -fh, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            let mut f = None;
            if !bmp.is_null() {
                let old = SelectObject(dc, bmp);
                let ok = if (s - 1.0).abs() < 0.002 {
                    BitBlt(dc, 0, 0, fw, fh, src, x, y, SRCCOPY)
                } else {
                    SetStretchBltMode(dc, HALFTONE);
                    StretchBlt(dc, 0, 0, fw, fh, src, x, y, w, h, SRCCOPY)
                };
                GdiFlush();
                if ok != 0 {
                    let p = std::slice::from_raw_parts(bits as *const u32, (fw * fh) as usize);
                    f = Some(Frame { w: fw, h: fh, p: p.iter().map(|c| c & 0xFFFFFF).collect() });
                }
                SelectObject(dc, old);
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), src);
            f
        }
    }

    // Chuột nằm ngoài game (vd. màn hình khác) thì click sẽ trúng cửa sổ khác
    fn mouse_into_game(&self) {
        let Some((x, y, w, h)) = self.client() else { return };
        let mut p = POINT::default();
        unsafe {
            GetCursorPos(&mut p);
            if p.x < x || p.y < y || p.x >= x + w || p.y >= y + h {
                SetCursorPos(x + w / 2, y + h / 3);
            }
        }
    }

    fn fishing(&mut self) {
        let mut top = self.find_stable(0);
        if top.is_none() {
            self.mouse_into_game();
            set_stage(Stage::Equip);
            if !self.hold_rod() {
                return;
            }
            self.read_rod();
            set_stage(Stage::Cast);
            log("cast".into());
            hold(true);
            let ok = self.wait(CAST.get() as u64);
            hold(false);
            if !ok || !self.wait(700) {
                return;
            }
            top = self.shake();
            if top.is_none() {
                NO_SLOTS.store(false, SeqCst); // có thể lúc nãy game đang tải: lần sau thử cầm cần lại
                // dây có thể còn ngoài nước, quăng tiếp chỉ là thu dây: cất cần, hold_rod sẽ rút lại
                if self.rod_slot.is_some() && self.ready() {
                    key(0x30 + SLOT.get() as u8);
                    self.wait(500);
                }
            }
        }
        else if !self.cut_off {
            vision::HELD_ROD.lock().unwrap().clear(); // người chơi tự quăng: không chắc đang cầm cần nào
            self.name_ink.clear();
        }
        while let Some(t) = top {
            self.reel(t);
            self.cut_off = !self.ready();
            top = self.find_stable(AFTER.get() as u64);
        }
    }

    fn read_rod(&mut self) {
        let ink = self.capture().filter(|_| !NO_SLOTS.load(SeqCst)).and_then(|f| rodname::mask(&f));
        let Some((h, ink)) = ink else {
            vision::HELD_ROD.lock().unwrap().clear();
            self.name_ink.clear();
            return;
        };
        if ink == self.name_ink {
            return;
        }
        let name = rodname::read(h, &ink).unwrap_or_default();
        log(format!("rod name {name:?}"));
        *vision::HELD_ROD.lock().unwrap() = name;
        self.name_ink = ink;
    }

    // Bấm phím ô cần khi đang cầm sẵn sẽ thành cất cần, nên phải nhìn viền ô trước và sau khi bấm
    fn hold_rod(&mut self) -> bool {
        if SLOT.get() != self.last_slot {
            self.rod_slot = None;
            self.last_slot = SLOT.get();
        }
        if NO_SLOTS.load(SeqCst) {
            return true; // không nhìn thấy viền ô đồ: thôi tự cầm cần
        }
        let selected = |e: &Engine| e.capture().and_then(|f| vision::selected_slot(&f));
        if let Some(rod) = self.rod_slot {
            for _ in 0..12 {
                // sau khi câu xong thanh đồ cần chút thời gian để hiện lại
                match selected(self) {
                    Some(x) if (x - rod).abs() <= 2 => return true,
                    Some(_) => break,
                    None if !self.wait(50) => return false,
                    None => {}
                }
            }
        }
        for _ in 0..2 {
            log("press rod key".into());
            key(0x30 + SLOT.get() as u8);
            if !self.wait(500) {
                return false;
            }
            if let Some(x) = selected(self) {
                self.rod_slot = Some(x);
                log(format!("rod slot x {x}"));
                return self.wait(300);
            }
        }
        NO_SLOTS.store(true, SeqCst); // bấm 2 lần nên trạng thái trở về như cũ
        true
    }

    fn shake(&mut self) -> Option<i32> {
        set_stage(Stage::Shake);
        log("shake".into());
        let before = self.capture();
        let mut changed = 0;
        self.odd = false;
        key(NAV_KEY);
        let start = ms();
        let mut nav = start;
        let limit = if self.bites.0 >= 3 { (self.bites.1 * 3 + 3000).min(SHAKE_TIMEOUT_MS) } else { SHAKE_TIMEOUT_MS };
        while self.ready() && ms() - start < limit {
            let f = self.capture();
            if let Some(f) = &f {
                if (2..f.h - 92).any(|t| vision::layout(f, t).is_some()) {
                    // đã vào minigame: ngừng Enter ngay; nhận nhầm thì shake tiếp
                    let bite = ms() - start;
                    let t = self.find_stable(1000);
                    if t.is_some() || !self.ready() {
                        if t.is_some() {
                            self.bites = (self.bites.0 + 1, self.bites.1.max(bite));
                        }
                        return t;
                    }
                    log("false layout".into());
                    shot(f, "false");
                }
            }
            // shortcut: camera xoay mạnh lúc shake có thể bị nhầm là cần lạ; reel tự thoát sau 1,5 giây nếu không học được gì
            let odd = matches!((&f, &before), (Some(f), Some(b)) if f.h == b.h && vision::appeared(b, f, self.usual_top));
            changed = if odd { changed + 1 } else { 0 };
            if changed == 6 {
                self.odd = true;
                log("odd rod".into());
                return Some(self.usual_top);
            }
            if ms() - nav > 6000 {
                key(NAV_KEY);
                nav = ms();
            }
            key(0x0D);
            sleep(Duration::from_millis(SHAKE_MS));
        }
        if self.ready() {
            log(format!("no bite after {limit}"));
            self.bites = (0, 0); // lỡ rút ngắn quá tay thì các lần sau lại chờ đủ lâu
        }
        None
    }

    // Giao diện trượt lên lúc mở đầu, nên chờ nó đứng yên 3 khung hình
    fn find_stable(&mut self, for_ms: u64) -> Option<i32> {
        let end = ms() + for_ms;
        let (mut last, mut n) = (-1, 0);
        loop {
            let t = self.capture().and_then(|f| vision::find(&f, !vision::has_saved()));
            match t {
                Some(t) if (t - last).abs() <= 1 => {
                    n += 1;
                    if n == 2 {
                        self.usual_top = t;
                        self.odd = false;
                        return Some(t);
                    }
                }
                _ => n = 0,
            }
            last = t.unwrap_or(-1);
            if t.is_none() && ms() >= end {
                return None;
            }
            sleep(Duration::from_millis(10));
            if !self.ready() {
                return None;
            }
        }
    }

    fn reel(&mut self, mut top: i32) {
        let Some(mut last) = self.capture() else { return };
        let mut v = Vision::begin(&last, top, self.odd);
        let mut p = Pilot::default();
        log(format!("reel top {top}{}", if v.learned { format!(" reuse w {}", v.bar_w) } else { String::new() }));
        shot(&last, "start");
        let t0 = secs();
        let (mut alive, mut told) = (t0, false);
        let mut push = (t0, 0.0); // lúc bắt đầu giữ chuột và vị trí thanh khi đó; khoảng 2 giây đầu game giữ thanh đứng yên
        while self.ready() {
            let Some(f) = self.capture() else { break };
            let t = secs();
            let mut layout = [0, -1, 1].iter().any(|d| vision::layout(&f, top + d).is_some());
            if t - t0 < 1.0 {
                // giao diện còn trượt nốt vài pixel: bám theo và học lại
                if let Some(n) = vision::find(&f, !vision::has_saved()) {
                    let off = (n - top).abs();
                    if off <= 20 && (!layout || off > 1) {
                        top = n;
                        self.usual_top = n;
                        self.odd = false;
                        layout = true;
                        v = Vision::begin(&f, top, false);
                        log(format!("moved top {n}"));
                    }
                }
            }
            let seen = v.update(&f, layout || self.odd);
            if v.still_on(layout, self.odd, seen) {
                alive = t;
                last = f;
            }
            if t - alive > 1.4 {
                break; // chiêu của một số cần chớp che giao diện gần 1 giây
            }
            if !seen {
                hold(ms() / 40 % 2 == 0);
                log("blind".into());
                sleep(Duration::from_millis(5));
                continue;
            }
            set_stage(if v.learned { Stage::Reel } else { Stage::Learn });
            set_gauge(v.fish, None);
            if v.learned && t - t0 > 0.15 {
                set_gauge(v.fish, Some((v.bar, v.bar_w)));
                FRAMES.fetch_add(1, SeqCst);
                INSIDE.fetch_add(((v.fish - v.bar).abs() <= v.bar_w / 2.0) as i32, SeqCst);
                if !told {
                    told = true;
                    log(format!("learned w {} after {:.2}", v.bar_w, t - t0));
                    shot(&last, "learned");
                }
                ROD.lock().unwrap().clone_from(&v.mine);
                let on = p.hold(v.fish, v.bar, v.bar_w, t);
                if !on || !HELD.load(SeqCst) || t - t0 < 2.5 {
                    push = (t, v.bar);
                } else if t - push.0 > 0.6 {
                    // giữ mãi mà thanh không sang phải: game đã mất cú bấm, nhả ra bấm lại
                    if v.bar < push.1 + 4.0 && v.bar + v.bar_w / 2.0 < 770.0 {
                        log("press again".into());
                        hold(false);
                        sleep(Duration::from_millis(20));
                    }
                    push = (t, v.bar);
                }
                hold(on);
            } else {
                // thả cho thanh trượt để học; mãi không trượt thì đẩy thử. Chưa từng thấy vạch cá ở giữa thì có thể
                // không phải thanh câu (vd. trang chủ Roblox): đừng bấm gì
                hold(v.centred && t - t0 > 4.0 && ((t - t0) * 2.0) as i32 % 2 == 0);
            }
            log(format!("f {:.0} {:.0} {} {:.1} {} 1", v.fish, v.bar, v.bar_w, v.cost, HELD.load(SeqCst) as i32));
            sleep(Duration::from_millis(1));
        }
        if v.learned {
            REELS.fetch_add(1, SeqCst);
        }
        hold(false);
        let paused = if self.ready() { "" } else { " (paused)" };
        log(format!("end{paused} {}", v.finish()));
        shot(&last, "last");
    }
}

pub fn key_free(vk: i32) -> bool {
    // phím macro tự bấm: "\", Enter, 1-9
    vk != NAV_KEY as i32 && vk != 0x0D && !(0x30..=0x39).contains(&vk)
}
