// Game Fisch giả trong bộ nhớ, để chạy cả vòng câu mà không đụng tới Roblox, chuột hay màn hình.
// Đồng hồ là đồng hồ ảo: mỗi lần chụp tốn 16 ms, nên 10 phút câu chỉ mất chừng một phút thật.
// Ảnh lấy từ game thật: FISCH_SIM=<thư mục> cargo test long_run -- --nocapture
use super::*;
use crate::vision::sim::{load, Lcg, ONE};
use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Line { Idle, Water(u64), Reel(u64), Caught(u64) } // kèm thời điểm bắt đầu

struct Rod { name: &'static str, ui: Frame, bg: Frame, top: i32, l: i32, full: i32 }
impl Rod {
    fn centipede(&self) -> bool {
        ["chasm", "mega_full"].contains(&self.name)
    }
}

pub struct World {
    t: f64, // ms
    end: f64,
    rnd: Lcg,
    rod: Rod,
    pics: [Frame; 4], // thanh đồ có cầm cần, không cầm, ẩn thanh đồ, vừa bắt được cá
    noise: Vec<i32>,
    line: Line,
    equipped: bool,
    nav: bool,
    mouse: Option<f64>,
    enters: i32,
    away: (f64, f64), // khoảng thời gian người chơi chuyển sang cửa sổ khác
    trouble: bool,
    lag: VecDeque<bool>,
    bar: f64, vb: f64, fish: f64, goal: f64, w: f64, prog: f64,
    vortex: Option<(f64, f64)>, // lúc hiện, vị trí
    slash: f64,
    caught: i32, lost: i32, failed: i32,
    menus: i32, slot_keys: i32, clicks: i32, // Enter mở nhầm menu, số lần bấm phím ô cần, bấm chuột thừa sau khi cá lên
    inside: (i32, i32),
    last_catch: f64, longest: f64,
}

thread_local!(static WORLD: RefCell<Option<World>> = const { RefCell::new(None) });
pub fn with<R>(f: impl FnOnce(&mut World) -> R) -> Option<R> {
    WORLD.with(|w| w.borrow_mut().as_mut().map(f))
}

impl World {
    fn chance(&mut self, percent: i32) -> bool {
        self.trouble && self.rnd.next(100) < percent
    }
    pub fn now(&self) -> f64 {
        self.t
    }
    pub fn front(&mut self) -> bool {
        self.t < self.end && !(self.away.0..self.away.1).contains(&self.t)
    }
    pub fn pass(&mut self, ms: f64) {
        let to = self.t + ms;
        while self.t < to {
            let dt = (to - self.t).min(4.0);
            self.t += dt;
            self.step(dt / 1000.0);
        }
    }
    pub fn mouse_down(&self) -> bool {
        self.mouse.is_some()
    }
    pub fn mouse(&mut self, on: bool) {
        if on {
            self.clicks += matches!(self.line, Line::Caught(at) if self.t - at as f64 > 100.0 && self.t - (at as f64) < 900.0) as i32;
            self.mouse = Some(self.t);
            return;
        }
        let Some(since) = self.mouse.take() else { return };
        match self.line {
            Line::Idle if self.equipped && self.t - since > 250.0 => {
                if self.chance(8) { self.failed += 1 } else { self.line = Line::Water(self.t as u64); self.enters = 2 + self.rnd.next(8) }
            }
            Line::Water(_) if self.t - since > 250.0 => self.line = Line::Idle, // quăng lúc dây còn ngoài nước là thu dây
            _ => {}
        }
    }
    // Nút SHAKE: hiện khoảng 1,2 giây sau khi dây xuống nước, mỗi lần Enter trúng là nhảy chỗ khác
    pub fn button(&mut self) -> Option<(i32, i32)> {
        self.pass(40.0);
        matches!(self.line, Line::Water(at) if self.t > at as f64 + 1200.0).then_some((500 + self.enters * 9, 400))
    }
    pub fn key(&mut self, vk: u8) {
        self.slot_keys += (vk == b'1') as i32;
        if vk == 0x0D && self.nav && !matches!(self.line, Line::Water(at) if self.t > at as f64 + 1200.0) { self.menus += 1 }
        match vk {
            b'1' if !matches!(self.line, Line::Reel(_)) => {
                self.equipped = !self.equipped;
                if matches!(self.line, Line::Water(_)) { self.line = Line::Idle }
            }
            NAV_KEY => self.nav = !self.nav,
            0x0D if self.nav => if let Line::Water(at) = self.line {
                self.enters -= 1;
                if self.enters <= 0 && self.t > at as f64 + 1200.0 {
                    self.line = Line::Reel(self.t as u64);
                    self.nav = false;
                    (self.bar, self.vb, self.fish, self.goal, self.w, self.prog) = (389.0, 0.0, 389.0, 389.0, self.rod.full as f64, 0.1);
                    (self.vortex, self.slash) = (None, 0.0);
                }
            },
            _ => {}
        }
    }

    fn step(&mut self, dt: f64) {
        if self.t > self.away.1 && self.chance(1) && self.rnd.next(150) == 0 {
            self.away = (self.t, self.t + 1000.0 + self.rnd.next(4000) as f64);
        }
        match self.line {
            Line::Caught(at) if self.t - at as f64 > 900.0 => self.line = Line::Idle,
            Line::Reel(at) => {
                let down = self.mouse.is_some() && self.front();
                self.lag.push_back(down);
                let held = if self.lag.len() > 9 { self.lag.pop_front().unwrap() } else { false };
                let age = self.t - at as f64;
                if age < 2000.0 {
                    return;
                }
                self.vb += if held { 700.0 } else { -700.0 } * dt;
                self.bar += self.vb * dt;
                let half = self.w / 2.0;
                if self.bar < half { (self.bar, self.vb) = (half, 0.0) }
                if self.bar > 778.0 - half { (self.bar, self.vb) = (778.0 - half, 0.0) }
                if self.rnd.next(300) == 0 { self.goal = (20 + self.rnd.next(738)) as f64 }
                self.fish += ((self.goal - self.fish) * 3.0).clamp(-260.0, 260.0) * dt;
                if self.rod.centipede() {
                    match self.vortex {
                        None if self.rnd.next(400) == 0 => self.vortex = Some((self.t, 60.0 + self.rnd.next(self.w as i32 - 120) as f64)),
                        Some((from, _)) if self.t - from > 3000.0 => self.vortex = None,
                        Some(_) => self.w = (self.w - 22.0 * dt).max(self.rod.full as f64 * 0.75),
                        _ => {}
                    }
                    if self.t - self.slash > 2500.0 { self.slash = self.t }
                }
                let ok = (self.fish - self.bar).abs() <= self.w / 2.0;
                self.inside = (self.inside.0 + ok as i32, self.inside.1 + 1);
                self.prog += if ok { 0.16 } else { -0.12 } * dt;
                if self.prog >= 1.0 || self.prog <= 0.0 {
                    if self.prog >= 1.0 { self.caught += 1 } else { self.lost += 1 }
                    self.longest = self.longest.max(self.t - self.last_catch);
                    self.last_catch = self.t;
                    self.line = if self.prog >= 1.0 { Line::Caught(self.t as u64) } else { Line::Idle };
                }
            }
            _ => {}
        }
    }

    pub fn capture(&mut self) -> Frame {
        self.pass(16.0);
        let since = |at: u64| self.t - at as f64;
        let mut f = match self.line {
            Line::Reel(at) => self.reel_ui(since(at)),
            Line::Caught(at) if since(at) < 60.0 => self.pics[3].clone(), // game hiện lại thanh đồ gần như ngay lập tức
            Line::Water(at) if (300.0..1500.0).contains(&since(at)) => self.pics[2].clone(),
            _ if self.mouse.is_some_and(|m| self.t - m > 100.0) => self.pics[2].clone(), // đang vung cần thì thanh đồ cũng ẩn
            _ => self.pics[if self.equipped { 0 } else { 1 }].clone(),
        };
        let shift = self.t as usize * 7919;
        for (k, c) in f.p.iter_mut().enumerate() {
            let ch = |s: usize| (((*c >> (8 * s) & 255) as i32 + self.noise[(k * 4 + s + shift) & 65535]).clamp(0, 255) as u32) << (8 * s);
            *c = ch(0) | ch(1) | ch(2);
        }
        f
    }

    fn reel_ui(&self, age: f64) -> Frame {
        let r = &self.rod;
        let mut f = r.bg.clone();
        let (w, h) = (f.w, f.h);
        let copy = |f: &mut Frame, x: i32, y: i32, tx: i32, ty: i32| if (0..w).contains(&tx) && (0..h).contains(&ty) { f.p[(ty * w + tx) as usize] = r.ui.p[(y * w + x) as usize] };
        let bw = self.w.round() as i32;
        let left = (31.0 + self.bar - (bw - 1) as f64 / 2.0).round() as i32;
        for y in r.top + 3..r.top + 58 {
            for u in 0..bw {
                let mut sx = r.l + if u < bw / 2 { u } else { r.full - (bw - u) };
                if (sx - vision::CX).abs() < 9 { sx = vision::CX - 10 }
                copy(&mut f, sx, y, left + u, y);
                // Duskwire: cá ra ngoài thì thanh tối đi, ngả đỏ
                let i = (y * w + left + u) as usize;
                if r.name == "dusk" && (r.top + 11..=r.top + 50).contains(&y) && (0..w).contains(&(left + u)) {
                    let c = 110 * (bw - u) / bw * (bw - u) / bw / 2;
                    f.p[i] = if (self.fish - self.bar).abs() < self.w / 2.0 { (c * 0x10101) as u32 } else { (c / 2 * 0x10000 + c / 8 * 0x101) as u32 };
                }
            }
        }
        // thanh tiến trình
        if r.centipede() {
            for y in r.top + 84..r.top + 93 {
                for x in 211..629 {
                    f.p[(y * w + x) as usize] = if ((x - 211) as f64) < self.prog * 418.0 { 0xA24343 } else { 0x181110 };
                }
            }
        }
        if let Some((_, at)) = self.vortex {
            let cx = left as f64 + at;
            for y in r.top + 8..r.top + 54 {
                for x in (cx as i32 - 50).max(0)..(cx as i32 + 50).min(w) {
                    let d = ((x as f64 - cx).powi(2) + ((y - r.top - 31) as f64 * 1.8).powi(2)).sqrt();
                    let i = (y * w + x) as usize;
                    f.p[i] = crate::sea::blend(f.p[i], if (d / 5.0 + self.t / 90.0) as i32 % 2 == 0 { 0xB8C8F0 } else { 0x505070 }, (1.0 - d / 50.0).clamp(0.0, 1.0));
                }
            }
        }
        let fx = (31.0 + self.fish).round() as i32;
        for y in 0..62 {
            for u in -4..=4 { copy(&mut f, vision::CX + u, r.top + y, fx + u, r.top + y) }
        }
        if self.slash > 0.0 && self.t - self.slash < 180.0 {
            for y in r.top - 20..r.top + 85 {
                for k in 0..5 {
                    let x = fx + (r.top + 32 - y) / 2 + k;
                    if (0..w).contains(&x) { f.p[(y * w + x) as usize] = 0xFFFFFF }
                }
            }
        }
        // lúc đầu giao diện trượt lên từ dưới
        let down = (75.0 * (1.0 - age / 350.0).max(0.0).powi(2)) as i32;
        if down > 0 {
            let mut g = self.pics[2].clone();
            for y in down..h { for x in 0..w { g.p[(y * w + x) as usize] = f.p[((y - down) * w + x) as usize] } }
            return g;
        }
        f
    }
}

fn rod(dir: &str, name: &'static str, l: i32, r: i32) -> Rod {
    let ui = load(dir, name);
    let top = if name == "mega_full" { 85 } else { vision::find(&ui, true).unwrap_or(87) };
    let mut bg = ui.clone();
    for y in top - 2..top + 64 {
        for x in l - 3..=r + 3 {
            bg.p[(y * 840 + x) as usize] = ui.p[(y * 840 + 34 + (x - l + 3) % (l - 40)) as usize];
        }
    }
    Rod { name, ui, bg, top, l, full: r - l + 1 }
}

#[test]
fn long_run() {
    let Ok(dir) = std::env::var("FISCH_SIM") else { return };
    let mins: f64 = std::env::var("FISCH_MINUTES").ok().and_then(|v| v.parse().ok()).unwrap_or(4.0);
    let seed: u32 = std::env::var("FISCH_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(7);
    let only = std::env::var("FISCH_ROD").unwrap_or_default();
    let _one = ONE.lock();
    let skins = std::path::Path::new(&dir).join("skins_world");
    let _ = std::fs::remove_dir_all(&skins);
    let mut bad = vec![];
    for (name, l, r) in [("chasm", 184, 655), ("mega_full", 184, 655), ("orig", 224, 618), ("cat", 261, 581), ("milk", 191, 649), ("snow", 244, 588), ("guitar", 264, 578), ("note", 382, 460), ("dusk", 363, 477)] {
        if !only.is_empty() && only != name { continue }
        let _ = std::fs::remove_dir_all(&skins); // ảnh thanh đồ luôn ghi cùng một tên cần
        vision::load_skins(&skins).unwrap();
        for trouble in [false, true] {
            let mut rnd = Lcg(seed);
            let noise = (0..65536).map(|_| rnd.next(7) - 3).collect();
            let w = World {
                t: 0.0, end: mins * 60000.0, rnd, rod: rod(&dir, name, l, r), pics: ["hot_on", "hot_off", "sea", "caught"].map(|n| load(&dir, n)), noise,
                line: Line::Idle, equipped: trouble, nav: trouble, mouse: None, enters: 0, away: (0.0, 0.0), trouble, lag: VecDeque::new(),
                bar: 389.0, vb: 0.0, fish: 389.0, goal: 389.0, w: 0.0, prog: 0.0, vortex: None, slash: 0.0,
                caught: 0, lost: 0, failed: 0, menus: 0, slot_keys: 0, clicks: 0, inside: (0, 1), last_catch: 0.0, longest: 0.0,
            };
            WORLD.with(|x| *x.borrow_mut() = Some(w));
            NO_SLOTS.store(false, SeqCst);
            HELD.store(false, SeqCst);
            vision::HELD_ROD.lock().unwrap().clear();
            RUNNING.store(true, SeqCst);
            if let Ok(d) = std::env::var("FISCH_LOG") {
                *LOG.lock().unwrap() = Some((d.clone().into(), File::create(format!("{d}/{name}_{trouble}.log")).unwrap()));
            }
            let mut e = Engine::new();
            while with(|w| w.t < w.end).unwrap() {
                if e.ready() { e.fishing(); hold(false) } else { sleep(Duration::from_millis(50)) }
            }
            RUNNING.store(false, SeqCst);
            let w = WORLD.with(|x| x.borrow_mut().take()).unwrap();
            let share = 100.0 * w.inside.0 as f64 / w.inside.1 as f64;
            let gap = w.longest.max(w.t - w.last_catch) / 1000.0;
            println!("{name:6} sự cố {trouble:5} bắt {:3} hụt {:2} trong thanh {share:5.1}% | {:.1} giây/con, lâu nhất {gap:.0} giây | quăng hụt {} | mở nhầm menu {} phím 1: {} chuột thừa {}", w.caught, w.lost, w.t / 1000.0 / w.caught.max(1) as f64, w.failed, w.menus, w.slot_keys, w.clicks);
            if w.lost * 10 > w.caught || gap > 60.0 { bad.push(name) }
        }
    }
    *LOG.lock().unwrap() = None;
    assert!(bad.iter().all(|n| ["note", "guitar", "dusk"].contains(n)), "{bad:?}"); // các ca khó đã biết: thanh rất hẹp hoặc bố cục lạ
}
