// Người dùng chỉnh trong app, lưu ở settings.ini cạnh Fisch.exe
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::OnceLock;

pub struct Opt {
    name: &'static str,
    pub min: i32,
    pub max: i32,
    val: AtomicI32,
}

impl Opt {
    const fn new(name: &'static str, min: i32, max: i32, v: i32) -> Opt {
        Opt { name, min, max, val: AtomicI32::new(v) }
    }
    pub fn get(&self) -> i32 {
        self.val.load(Relaxed)
    }
    pub fn set(&self, v: i32) {
        self.val.store(v.clamp(self.min, self.max), Relaxed)
    }
}

pub static CAST: Opt = Opt::new("CastMs", 300, 2000, 1000); // giữ chuột bao lâu khi quăng
pub static AFTER: Opt = Opt::new("AfterMs", 800, 5000, 1200); // nghỉ sau khi câu xong
pub static KD: Opt = Opt::new("KdPercent", 25, 90, 55); // phanh thanh sớm hay muộn
pub static SLOT: Opt = Opt::new("RodSlot", 1, 9, 1); // ô để cần câu
pub static TOGGLE: Opt = Opt::new("ToggleKey", 1, 254, 0x75); // F6
pub static QUIT: Opt = Opt::new("QuitKey", 1, 254, 0x77); // F8
pub static TOPMOST: Opt = Opt::new("Topmost", 0, 1, 0);
pub static ENGLISH: Opt = Opt::new("English", 0, 1, 0);
static ALL: [&Opt; 8] = [&CAST, &AFTER, &KD, &SLOT, &TOGGLE, &QUIT, &TOPMOST, &ENGLISH];
static FILE: OnceLock<PathBuf> = OnceLock::new();

pub const SHAKE_MS: u64 = 40; // khoảng cách giữa các lần Enter khi shake
pub const SHAKE_TIMEOUT_MS: u64 = 20000; // quá lâu không có cá thì quăng lại
pub const NAV_KEY: u8 = 0xDC; // phím UI Navigation của Roblox: "\"

pub fn load(path: PathBuf) {
    parse(&std::fs::read_to_string(&path).unwrap_or_default());
    let _ = FILE.set(path);
}

fn parse(text: &str) {
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        if let (Some(o), Ok(v)) = (ALL.iter().find(|o| o.name == k.trim()), v.trim().parse()) {
            o.set(v);
        }
    }
}

pub fn save() {
    if let Some(f) = FILE.get() {
        let text: String = ALL.iter().map(|o| format!("{}={}\r\n", o.name, o.get())).collect();
        let _ = std::fs::write(f, text);
    }
}

// Chọn câu theo ngôn ngữ đang dùng
pub fn tr(vi: &'static str, en: &'static str) -> &'static str {
    if ENGLISH.get() == 1 { en } else { vi }
}

#[test]
fn settings_survive_bad_lines() {
    parse("CastMs=99999\nRodSlot=abc\nrubbish\nKdPercent = 70\r\n");
    assert_eq!((CAST.get(), SLOT.get(), KD.get()), (2000, 1, 70));
    parse("CastMs=1000\nKdPercent=55");
}
