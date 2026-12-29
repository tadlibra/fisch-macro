// Giao diện: vẽ cả cửa sổ vào một khung 880x760 rồi đưa lên màn hình. Mỗi lần vẽ tạo lại danh sách nút để bắt chuột.
use crate::config::{self, tr, Opt, AFTER, CAST, ENGLISH, KD, QUIT, SLOT, TOGGLE, TOPMOST};
use crate::engine::{self, Stage};
use crate::sea::{self, Sea, Sprite};
use crate::vision;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const W: i32 = 880;
pub const H: i32 = 760;
const NAVY: u32 = 0x14213D;
const DEEP: u32 = 0x0C2447;
const BARK: u32 = 0x2B1712;
const WOOD: u32 = 0x6B3F26;
const WOOD_DARK: u32 = 0x4A2A1A;
const PLANK: u32 = 0x8E5A36;
const CREAM: u32 = 0xFFEFC9;
const SUN: u32 = 0xFFD34D;
const CORAL: u32 = 0xFF7A59;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Id { Lang, Min, Close, Slide(usize), Key(usize), Top, Go }

#[derive(PartialEq)]
pub enum Act { None, Minimize, Close, Topmost }

type Rect = (i32, i32, i32, i32); // x, y, rộng, cao
fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

#[derive(Clone, Copy, PartialEq)]
enum Kind { Wood, Button, Well }

struct Slider { opt: &'static Opt, step: i32, vi: &'static str, en: &'static str }
static SLIDERS: [Slider; 4] = [
    Slider { opt: &CAST, step: 50, vi: "Giữ chuột khi quăng", en: "Cast hold time" },
    Slider { opt: &AFTER, step: 100, vi: "Nghỉ giữa hai con", en: "Pause between fish" },
    Slider { opt: &KD, step: 5, vi: "Độ êm khi kéo", en: "Reel smoothness" },
    Slider { opt: &SLOT, step: 1, vi: "Ô để cần câu", en: "Rod slot" },
];
const TRACK: (i32, i32) = (472, 356); // x và độ dài rãnh trượt

fn tone(c: u32, k: f64) -> u32 {
    sea::blend(c, if k > 0.0 { 0xFFFFFF } else { 0 }, k.abs())
}

// ---- chữ: vẽ Tahoma không khử răng cưa ở cỡ nhỏ rồi phóng to, ra chữ pixel có đủ dấu tiếng Việt ----
struct Mask { w: i32, h: i32, on: Vec<bool> }
struct Fonts { dc: HDC, made: HashMap<(i32, bool), HFONT>, seen: HashMap<(String, i32, bool, i32), Rc<Mask>> }

impl Fonts {
    fn mask(&mut self, text: &str, size: i32, bold: bool, wrap: i32) -> Rc<Mask> {
        if text.is_empty() {
            return Rc::new(Mask { w: 4, h: 4, on: vec![false; 16] }); // DrawTextW sập với con trỏ của chuỗi rỗng
        }
        let key = (text.to_string(), size, bold, wrap);
        if let Some(m) = self.seen.get(&key) {
            return m.clone();
        }
        if self.seen.len() > 400 {
            self.seen.clear(); // đồng hồ đổi chữ mỗi giây
        }
        let face: Vec<u16> = "Tahoma\0".encode_utf16().collect();
        let t: Vec<u16> = text.encode_utf16().collect();
        let font = *self.made.entry((size, bold)).or_insert_with(|| unsafe {
            CreateFontW(-size, 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, NONANTIALIASED_QUALITY as u32, 0, face.as_ptr())
        });
        let flags = DT_NOPREFIX | DT_WORDBREAK;
        let m = unsafe {
            SelectObject(self.dc, font);
            let mut r = RECT { right: if wrap > 0 { wrap } else { 4000 }, ..Default::default() };
            DrawTextW(self.dc, t.as_ptr(), t.len() as i32, &mut r, flags | DT_CALCRECT);
            let (w, h) = (r.right + 4, r.bottom + 4); // chừa mép cho viền chữ
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() {
                return Rc::new(Mask { w: 4, h: 4, on: vec![false; 16] });
            }
            let old = SelectObject(self.dc, bmp);
            SetTextColor(self.dc, 0xFFFFFF);
            SetBkMode(self.dc, TRANSPARENT as i32);
            let mut at = RECT { left: 2, top: 2, right: r.right + 2, bottom: h };
            DrawTextW(self.dc, t.as_ptr(), t.len() as i32, &mut at, flags | DT_NOCLIP);
            GdiFlush();
            let on = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).iter().map(|c| c & 0xFFFFFF != 0).collect();
            SelectObject(self.dc, old);
            DeleteObject(bmp);
            Mask { w, h, on }
        };
        let m = Rc::new(m);
        self.seen.insert(key, m.clone());
        m
    }
}

#[derive(Clone, Copy)]
struct Look { size: i32, scale: i32, bold: bool, outline: bool, wrap: i32 }
const BODY: Look = Look { size: 12, scale: 2, bold: false, outline: false, wrap: 0 };
const HEAD: Look = Look { bold: true, ..BODY };

struct Canvas { p: Vec<u32>, fonts: Fonts }

impl Canvas {
    fn rect(&mut self, (x, y, w, h): Rect, c: u32) {
        let (x0, x1) = (x.clamp(0, W), (x + w).clamp(0, W));
        for y in y.max(0)..(y + h).min(H) {
            if x1 > x0 {
                self.p[(y * W + x0) as usize..(y * W + x1) as usize].fill(c);
            }
        }
    }

    // Khung ghép từ ô 4 px, khuyết góc
    fn panel(&mut self, kind: Kind, r: Rect, fill: u32, edge: u32, down: bool) {
        const U: i32 = 4;
        let (x, y, w, h) = r;
        self.rect((x + U, y, w - 2 * U, h), edge);
        self.rect((x, y + U, w, h - 2 * U), edge);
        self.rect((x + U, y + U, w - 2 * U, h - 2 * U), fill);
        let top = match kind { Kind::Well => -0.35, _ if down => -0.25, _ => 0.28 };
        self.rect((x + U, y + U, w - 2 * U, U), tone(fill, top));
        if kind == Kind::Button && !down {
            self.rect((x + U, y + h - 2 * U, w - 2 * U, U), tone(fill, -0.25));
        }
        if kind != Kind::Wood {
            return;
        }
        for (i, py) in (y + U..y + h - U).step_by(40).enumerate() {
            let i = i as i32;
            if i > 0 {
                self.rect((x + U, py, w - 2 * U, U), tone(fill, -0.22));
            }
            if py + 24 < y + h - U {
                self.rect((x + 60 + i * 137 % (w - 160) / U * U, py + 20, 48 + i * 29 % 60 / U * U, U), tone(fill, -0.1));
                for nail in [x + 2 * U, x + w - 3 * U] {
                    self.rect((nail, py + 16, U, U), tone(fill, 0.45));
                }
            }
        }
    }

    fn sprite(&mut self, s: Sprite, x: i32, y: i32, scale: i32, flip: bool) {
        sea::each(s, flip, |i, j, c| self.rect((x + i * scale, y + j * scale, scale, scale), c));
    }

    // x, y là góc trên trái của chữ; trả về kích thước đã phóng to
    fn text(&mut self, x: i32, y: i32, t: &str, c: u32, l: Look) -> (i32, i32) {
        let m = self.fonts.mask(t, l.size, l.bold, l.wrap / l.scale);
        let on = |i: i32, j: i32| i >= 0 && j >= 0 && i < m.w && j < m.h && m.on[(j * m.w + i) as usize];
        for j in 0..m.h {
            for i in 0..m.w {
                let ink = if on(i, j) {
                    c
                } else if l.outline && (-1..=1).any(|a| (-1..=1).any(|b| on(i + a, j + b))) {
                    DEEP
                } else {
                    continue;
                };
                self.rect((x + (i - 2) * l.scale, y + (j - 2) * l.scale, l.scale, l.scale), ink);
            }
        }
        ((m.w - 4) * l.scale, (m.h - 4) * l.scale)
    }

    fn width(&mut self, t: &str, l: Look) -> i32 {
        (self.fonts.mask(t, l.size, l.bold, l.wrap / l.scale).w - 4) * l.scale
    }
    fn centred(&mut self, r: Rect, t: &str, c: u32, l: Look) {
        let m = self.fonts.mask(t, l.size, l.bold, 0);
        self.text(r.0 + (r.2 - (m.w - 4) * l.scale) / 2, r.1 + (r.3 - (m.h - 4) * l.scale) / 2, t, c, l);
    }
    fn right(&mut self, x: i32, y: i32, t: &str, c: u32) {
        let w = self.width(t, BODY);
        self.text(x - w, y, t, c, BODY);
    }
}

pub struct Ui {
    c: Canvas,
    sea: Sea,
    spots: Vec<(Id, Rect)>,
    mouse: (i32, i32),
    hover: Option<(Id, Instant)>,
    pressed: Option<Id>,
    focus: Option<Id>, // chỉ hiện viền khi dùng bàn phím
    asking: Option<usize>,
    keys_back: Option<Instant>,
    note: Option<(&'static str, Instant)>,
    caught: i32,
    last_fish: f32,
    flip: bool,
    stepped: Instant,
}

impl Ui {
    pub fn new() -> Ui {
        let mut sea = Sea::new();
        sea.step(0.0);
        let fonts = Fonts { dc: unsafe { CreateCompatibleDC(std::ptr::null_mut()) }, made: HashMap::new(), seen: HashMap::new() };
        Ui {
            c: Canvas { p: vec![0; (W * H) as usize], fonts },
            sea, spots: vec![], mouse: (-1, -1), hover: None, pressed: None, focus: None, asking: None, keys_back: None,
            note: None, caught: 0, last_fish: 0.0, flip: false, stepped: Instant::now(),
        }
    }

    pub fn pixels(&self) -> &[u32] {
        &self.c.p
    }

    // Cảnh biển 12 hình/giây, thanh câu mượt hơn khi đang kéo. Trả về true nếu cần đưa hình mới lên
    pub fn tick(&mut self) -> bool {
        if self.keys_back.is_some_and(|t| Instant::now() > t) {
            self.keys_back = None;
            engine::KEYS_OFF.store(false, SeqCst);
        }
        let dt = self.stepped.elapsed().as_secs_f64();
        if dt > 0.08 {
            self.stepped = Instant::now();
            self.sea.step(dt.min(0.2));
        } else if engine::stage() != Stage::Reel {
            return false;
        }
        self.draw();
        true
    }

    // ---- vẽ ----
    fn button(&mut self, id: Id, r: Rect, fill: u32) {
        self.spots.push((id, r));
        let hot = inside(r, self.mouse.0, self.mouse.1);
        let edge = if self.focus == Some(id) { SUN } else { BARK };
        self.c.panel(Kind::Button, r, if hot { tone(fill, 0.15) } else { fill }, edge, hot && self.pressed == Some(id));
    }

    pub fn draw(&mut self) {
        let en = ENGLISH.get() == 1;
        let (stage, on) = (engine::stage(), engine::running());
        for y in 0..H {
            let row = &self.sea.buf[(y / 4 * sea::W) as usize..][..sea::W as usize];
            for (d, s) in self.c.p[(y * W) as usize..][..W as usize].chunks_exact_mut(4).zip(row) {
                d.fill(*s);
            }
        }
        self.spots.clear();
        let key = |o: &Opt| key_name(o.get());

        // thanh tiêu đề
        self.c.text(32, 11, "Fisch Macro", NAVY, HEAD);
        let lang = if en { "Tiếng Việt" } else { "English" }; // nút ghi tên ngôn ngữ sẽ đổi sang
        let w = self.c.width(lang, BODY) + 24;
        let r = (780 - w, 8, w, 32);
        self.button(Id::Lang, r, PLANK);
        self.c.centred(r, lang, CREAM, BODY);
        self.button(Id::Min, (792, 8, 36, 32), PLANK);
        self.c.rect((804, 22, 12, 4), CREAM);
        self.button(Id::Close, (832, 8, 36, 32), PLANK);
        for (x, y) in [(844, 18), (852, 18), (848, 22), (844, 26), (852, 26)] {
            self.c.rect((x, y, 4, 4), CREAM);
        }

        // trạng thái
        let (s, mut h) = match stage {
            Stage::NoGame => (tr("Chưa thấy Roblox", "Roblox not found"), tr("Mở Fisch lên, macro sẽ tự bắt đầu.", "Open Fisch and the macro will start by itself.").into()),
            Stage::Paused => (tr("Đang tạm dừng", "Paused"), tr("Bấm vào cửa sổ Roblox để câu tiếp.", "Click the Roblox window to keep fishing.").into()),
            Stage::Equip => (tr("Đang cầm cần", "Equipping rod"), if en { format!("Checking hotbar slot {}.", SLOT.get()) } else { format!("Kiểm tra ô {} trong thanh đồ.", SLOT.get()) }),
            Stage::Cast => (tr("Đang quăng", "Casting"), String::new()),
            Stage::Shake => (tr("Đang chờ cá cắn", "Waiting for a bite"), tr("Roblox phải bật UI Navigation Toggle.", "Roblox needs UI Navigation Toggle turned on.").into()),
            Stage::Learn => (tr("Đang xem thanh câu", "Studying the bar"), tr("Cần lạ thì mất khoảng 2 giây để học.", "A new rod takes about 2 seconds to learn.").into()),
            Stage::Reel => {
                let rod = vision::title(engine::ROD.lock().unwrap().as_ref());
                (tr("Đang kéo cá", "Reeling"), rod.unwrap_or_else(|| tr("Cần mới, sẽ được lưu sau con này.", "New rod. It will be saved after this fish.").into()))
            }
            Stage::Off => (tr("Sẵn sàng", "Ready"), if en { format!("Stand near water, then press {}.", key(&TOGGLE)) } else { format!("Đứng gần nước rồi bấm {}.", key(&TOGGLE)) }),
        };
        if on && engine::NO_SLOTS.load(SeqCst) && stage != Stage::Reel {
            h = tr("Không nhìn thấy thanh đồ. Bạn hãy tự cầm cần.", "Can't see the hotbar. Equip the rod yourself.").into();
        }
        self.note = self.note.filter(|n| Instant::now() < n.1);
        if let Some((n, _)) = self.note {
            h = n.into();
        }
        self.c.text(31, 50, s, NAVY, Look { size: 13, scale: 3, ..HEAD });
        self.c.text(32, 100, &h, NAVY, Look { wrap: 420, ..BODY });

        self.gauge(stage);

        self.stats();
        self.settings();

        let r = (320, 704, 240, 52);
        self.button(Id::Go, r, CORAL);
        let (word, k) = (if on { tr("Dừng câu", "Stop") } else { tr("Bắt đầu câu", "Start fishing") }, key(&TOGGLE));
        let (a, b) = (self.c.width(word, HEAD), self.c.width(&k, BODY));
        let x = 320 + (240 - a - b - 14) / 2;
        self.c.text(x, 714, word, BARK, HEAD);
        self.c.text(x + a + 14, 714, &k, BARK, BODY);
        self.tooltip();
    }

    // Thanh câu tượng trưng: xanh khi cá nằm trong thanh, cam khi cá lọt ra ngoài
    fn gauge(&mut self, stage: Stage) {
        const X: i32 = 51;
        let live = stage == Stage::Reel;
        let hooked = live || stage == Stage::Learn;
        let (fish, bar, bar_w) = engine::gauge();
        let f = if hooked { fish } else { vision::HALF_TRACK as f32 };
        let (bx, bw) = if live && bar_w > 0.0 { (bar, bar_w) } else { (vision::HALF_TRACK as f32, 240.0) };
        self.c.panel(Kind::Well, (X - 4, 232, 786, 52), DEEP, CREAM, false);
        let good = !live || (f - bx).abs() <= bw / 2.0;
        let (c, w) = (if good { 0x63C95C } else { 0xFF8A2B }, (bw as i32).max(24));
        let x = (X + (bx - bw / 2.0).round() as i32).clamp(X, X + 778 - w);
        self.c.panel(Kind::Button, (x, 238, w, 40), c, if good { 0x1D5B3A } else { 0x8A3A12 }, false);
        for k in 0..3 {
            // mũi tên hai đầu
            for i in 0..5 - 2 * k {
                let y = 246 + (k + i) * 4;
                if w > 60 {
                    self.c.rect((x + 20 - k * 4, y, 4, 4), tone(c, 0.55));
                    self.c.rect((x + w - 24 + k * 4, y, 4, 4), tone(c, 0.55));
                }
            }
        }
        let fx = X + f as i32;
        self.c.rect((fx - 4, 228, 8, 60), NAVY);
        self.c.rect((fx - 2, 230, 4, 56), 0xFFFFFF);
        if (f - self.last_fish).abs() > 1.0 {
            self.flip = f < self.last_fish;
            self.last_fish = f;
        }
        self.c.sprite(sea::CLOWN, fx - 34, 190, 4, self.flip);
        self.sea.hook = hooked.then_some((fx / 4, 48)); // dây câu nối thẳng xuống con cá
    }

    fn stats(&mut self) {
        self.c.panel(Kind::Wood, (28, 376, 404, 324), WOOD, BARK, false);
        self.c.text(52, 391, tr("Thống kê", "Stats"), CREAM, HEAD);
        let reels = engine::REELS.load(SeqCst);
        if reels > self.caught {
            self.sea.catch();
        }
        self.caught = reels;
        let frames = engine::FRAMES.load(SeqCst);
        let share = if frames == 0 { "–".into() } else { format!("{:.0}%", 100.0 * engine::INSIDE.load(SeqCst) as f64 / frames as f64) };
        let t = engine::worked_secs();
        let time = if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) };
        for (y, n, cap) in [(434, reels.to_string(), tr("lượt kéo cá", "fish reeled")), (520, share, tr("giữ cá trong thanh", "fish kept in bar")), (606, time, tr("thời gian câu", "time fishing"))] {
            self.c.text(52, y, &n, SUN, Look { scale: 3, outline: true, ..HEAD });
            self.c.text(52, y + 43, cap, CREAM, BODY);
        }
    }

    fn settings(&mut self) {
        self.c.panel(Kind::Wood, (448, 376, 404, 324), WOOD, BARK, false);
        for (i, s) in SLIDERS.iter().enumerate() {
            let (y, v) = (388 + i as i32 * 54, s.opt.get());
            self.c.text(472, y, tr(s.vi, s.en), CREAM, BODY);
            let secs = |d: usize| {
                let n = format!("{:.d$}", v as f64 / 1000.0);
                if ENGLISH.get() == 1 { format!("{n} s") } else { format!("{} giây", n.replace('.', ",")) }
            };
            let val = match i { 0 => secs(2), 1 => secs(1), 2 => v.to_string(), _ => format!("{} {v}", tr("ô", "slot")) };
            self.c.right(828, y, &val, SUN);
            let id = Id::Slide(i);
            self.spots.push((id, (TRACK.0, y + 28, TRACK.1, 24)));
            self.c.panel(Kind::Well, (TRACK.0, y + 32, TRACK.1, 16), 0x1C80B8, if self.focus == Some(id) { SUN } else { BARK }, false);
            let x = (v - s.opt.min) * (TRACK.1 - 20) / (s.opt.max - s.opt.min);
            self.c.sprite(sea::BOBBER, TRACK.0 + x, y + 30, 4, false);
        }
        self.c.text(472, 611, tr("Bật/tắt", "Start/stop"), CREAM, BODY);
        self.c.right(744, 611, tr("Thoát", "Quit"), CREAM);
        let x = 480 + self.c.width(tr("Bật/tắt", "Start/stop"), BODY) + 4;
        for (i, x, o) in [(0, x, &TOGGLE), (1, 752, &QUIT)] {
            let r = (x, 606, 76, 40);
            self.button(Id::Key(i), r, PLANK);
            let t = if self.asking == Some(i) { tr("nhấn", "press").to_string() + "…" } else { key_name(o.get()) };
            self.c.centred((r.0, r.1 - 2, r.2, r.3), &t, CREAM, BODY);
        }
        self.c.text(472, 655, tr("Luôn nổi trên cùng", "Always on top"), CREAM, BODY);
        self.spots.push((Id::Top, (472, 650, 356, 36)));
        self.c.panel(Kind::Well, (792, 652, 36, 32), WOOD_DARK, if self.focus == Some(Id::Top) { SUN } else { BARK }, false);
        if TOPMOST.get() == 1 {
            self.c.sprite(sea::TICK, 800, 659, 3, false);
        }
    }

    fn tooltip(&mut self) {
        let now = self.at(self.mouse.0, self.mouse.1);
        if now != self.hover.map(|h| h.0) {
            self.hover = now.map(|id| (id, Instant::now()));
        }
        let Some((id, since)) = self.hover else { return };
        if since.elapsed() < Duration::from_millis(600) || self.pressed.is_some() {
            return;
        }
        let t = match id {
            Id::Slide(2) => tr("Thanh lắc qua lại thì tăng, đuổi cá chậm thì giảm", "Raise it if the bar wobbles, lower it if the bar lags behind the fish"),
            Id::Key(_) => tr("Bấm rồi nhấn phím mới", "Click, then press a new key"),
            Id::Min => tr("Thu nhỏ", "Minimize"),
            Id::Close => tr("Đóng", "Close"),
            _ => return,
        };
        let l = Look { wrap: 340, ..BODY };
        let m = self.c.fonts.mask(t, l.size, l.bold, l.wrap / l.scale);
        let (w, h) = ((m.w - 4) * 2 + 24, (m.h - 4) * 2 + 20);
        let (x, y) = ((self.mouse.0 + 12).min(W - w - 8), if self.mouse.1 + 28 + h > H { self.mouse.1 - h - 8 } else { self.mouse.1 + 28 });
        self.c.panel(Kind::Well, (x, y, w, h), NAVY, CREAM, false);
        self.c.text(x + 12, y + 9, t, CREAM, l);
    }

    // ---- chuột và phím ----
    pub fn at(&self, x: i32, y: i32) -> Option<Id> {
        self.spots.iter().find(|s| inside(s.1, x, y)).map(|s| s.0)
    }

    pub fn mouse_move(&mut self, x: i32, y: i32) {
        self.mouse = (x, y);
        if let Some(Id::Slide(i)) = self.pressed {
            let s = &SLIDERS[i];
            let k = ((x - TRACK.0 - 10) as f64 / (TRACK.1 - 20) as f64).clamp(0.0, 1.0) * (s.opt.max - s.opt.min) as f64;
            s.opt.set(s.opt.min + (k / s.step as f64).round() as i32 * s.step);
        }
    }

    pub fn mouse_down(&mut self, x: i32, y: i32) {
        let id = self.at(x, y);
        self.focus = None;
        self.leave(id);
        self.pressed = id;
        self.mouse_move(x, y);
    }

    pub fn mouse_up(&mut self, x: i32, y: i32) -> Act {
        let id = self.pressed.take();
        match id {
            Some(Id::Slide(_)) => config::save(),
            Some(i) if self.at(x, y) == id => return self.click(i),
            _ => {}
        }
        Act::None
    }

    // Rời khỏi nút đang chờ phím
    pub fn leave(&mut self, to: Option<Id>) {
        if self.asking.is_some() && !matches!(to, Some(Id::Key(_))) {
            self.end_ask();
        }
    }

    fn say(&mut self, s: &'static str) {
        self.note = Some((s, Instant::now() + Duration::from_secs(4)));
    }

    fn end_ask(&mut self) {
        self.asking = None;
        self.keys_back = Some(Instant::now() + Duration::from_millis(400)); // chờ nhả phím vừa chọn
    }

    fn click(&mut self, id: Id) -> Act {
        match id {
            Id::Lang => {
                self.note = None;
                ENGLISH.set(1 - ENGLISH.get());
                config::save();
            }
            Id::Min => return Act::Minimize,
            Id::Close => return Act::Close,
            Id::Go => {
                engine::toggle();
                if engine::running() {
                    engine::focus();
                }
            }
            Id::Top => {
                TOPMOST.set(1 - TOPMOST.get());
                config::save();
                return Act::Topmost;
            }
            Id::Key(i) => {
                self.asking = Some(i);
                self.keys_back = None;
                engine::KEYS_OFF.store(true, SeqCst);
            }
            Id::Slide(_) => {}
        }
        Act::None
    }

    pub fn key(&mut self, vk: i32, shift: bool) -> Act {
        let k = vk as u16;
        if let Some(i) = self.asking {
            let (mine, other) = if i == 0 { (&TOGGLE, &QUIT) } else { (&QUIT, &TOGGLE) };
            if k == VK_ESCAPE {
                self.end_ask();
            } else if !engine::key_free(vk) {
                self.say(tr("Macro đang dùng phím này. Chọn phím khác.", "The macro uses this key. Pick another one."));
            } else if vk == other.get() {
                self.say(tr("Phím này đã gán cho nút còn lại. Chọn phím khác.", "The other shortcut uses this key. Pick another one."));
            } else {
                mine.set(vk);
                config::save();
                self.end_ask();
            }
            return Act::None;
        }
        match k {
            VK_TAB => {
                let n = self.spots.len();
                let at = self.focus.and_then(|f| self.spots.iter().position(|s| s.0 == f));
                let next = match at { Some(i) => (i + if shift { n - 1 } else { 1 }) % n, None if shift => n - 1, None => 0 };
                let id = self.spots[next].0;
                self.leave(Some(id));
                self.focus = Some(id);
            }
            VK_RETURN | VK_SPACE => {
                if let Some(id) = self.focus {
                    return self.click(id);
                }
            }
            VK_LEFT | VK_RIGHT => {
                if let Some(Id::Slide(i)) = self.focus {
                    let s = &SLIDERS[i];
                    s.opt.set(s.opt.get() + if k == VK_LEFT { -s.step } else { s.step });
                    config::save();
                }
            }
            _ => {}
        }
        Act::None
    }
}

fn key_name(vk: i32) -> String {
    if (0x70..=0x87).contains(&vk) {
        return format!("F{}", vk - 0x6F);
    }
    let mut b = [0u16; 32];
    let extended = matches!(vk as u16, VK_PRIOR | VK_NEXT | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_INSERT | VK_DELETE);
    let n = unsafe { GetKeyNameTextW((MapVirtualKeyW(vk as u32, 0) << 16 | (extended as u32) << 24) as i32, b.as_mut_ptr(), 32) };
    if n > 0 { String::from_utf16_lossy(&b[..n as usize]).chars().take(6).collect() } else { format!("#{vk}") }
}

// Chụp các trạng thái: FISCH_SHOT=<thư mục> cargo test shots
#[test]
fn shots() {
    let Ok(dir) = std::env::var("FISCH_SHOT") else { return };
    let empty = std::path::Path::new(&dir).join("empty");
    vision::load_skins(&empty).unwrap();
    let mut u = Ui::new();
    let snap = |u: &mut Ui, n: &str| {
        for _ in 0..12 {
            u.sea.step(0.1);
        }
        u.draw();
        std::fs::write(format!("{dir}/{n}.bmp"), engine::bmp(W, H, u.pixels())).unwrap();
    };
    u.draw();
    snap(&mut u, "ui1");
    vision::load_skins(std::path::Path::new("Skins")).unwrap();
    engine::set_stage(Stage::Reel);
    engine::set_gauge(300.0, Some((260.0, 311.0)));
    engine::REELS.store(27, SeqCst);
    engine::FRAMES.store(1000, SeqCst);
    engine::INSIDE.store(978, SeqCst);
    *engine::ROD.lock().unwrap() = vision::library().first().cloned();
    snap(&mut u, "ui2");
    engine::set_gauge(560.0, Some((260.0, 311.0)));
    ENGLISH.set(1);
    snap(&mut u, "ui3");
    ENGLISH.set(0);
}

// Mọi trạng thái, ngôn ngữ đều phải vẽ được
#[test]
fn every_stage_draws() {
    let mut u = Ui::new();
    for en in [1, 0] {
        ENGLISH.set(en);
        for s in [Stage::NoGame, Stage::Paused, Stage::Equip, Stage::Cast, Stage::Shake, Stage::Learn, Stage::Reel, Stage::Off] {
            engine::set_stage(s);
            for (fish, bar, w) in [(0.0, 0.0, 0.0), (389.0, 389.0, 778.0), (778.0, 20.0, 40.0)] {
                engine::set_gauge(fish, Some((bar, w)));
                u.draw();
            }
        }
    }
}
