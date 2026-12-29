// Đọc tên cần trên ô đồ đang cầm bằng bộ OCR có sẵn của Windows. Không đọc được thì trả về None, macro vẫn câu bình thường.
use crate::vision::{selected_slot, Frame};
use windows::core::{h, Result};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

const W: i32 = 63; // lòng ô
const ZOOM: i32 = 4;

// Chỉ giữ chữ trắng: tên cần màu trắng, còn enchant/mutation đứng trước thì có màu, đôi khi kèm viền trắng
pub fn mask(f: &Frame) -> Option<(i32, Vec<u8>)> {
    let x0 = selected_slot(f)? + 2;
    let v = |x: i32, y: i32| {
        let c = f.p[(y * f.w + x) as usize];
        let (a, b, c) = ((c & 255) as i32, (c >> 8 & 255) as i32, (c >> 16 & 255) as i32);
        (a.min(b).min(c), a.max(b).max(c))
    };
    let top = (170..f.h - 20).find(|&y| (x0..x0 + W).filter(|&x| v(x, y).0 > 200).count() as i32 > W * 9 / 10)? + 2;
    let h = f.h - 3 - top;
    let vivid = |x: i32, y: i32| {
        let (lo, hi) = v(x0 + x.clamp(0, W - 1), top + y.clamp(0, h - 1));
        hi > 170 && hi - lo > 90
    };
    let ink = (0..W * h)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            let (lo, hi) = v(x0 + x, top + y);
            if hi - lo > 34 || (x < 9 && y < 12) || (-2..=2).any(|i| (-2..=2).any(|j| vivid(x + i, y + j))) { 0 } else { ((lo - 90) * 255 / 165).clamp(0, 255) as u8 } // góc trái trên là số của ô
        })
        .collect();
    Some((h, ink))
}

pub fn read(h: i32, ink: &[u8]) -> Option<String> {
    ocr(h, ink).ok().map(|s| clean(&s)).filter(|s| s.chars().filter(|c| c.is_alphabetic()).count() >= 3)
}

fn ocr(h: i32, ink: &[u8]) -> Result<String> {
    // phóng to mượt, chữ đen nền trắng, chừa lề
    let (pad, w2, h2) = (24, W * ZOOM + 48, h * ZOOM + 48);
    let at = |x: i32, y: i32| if (0..W).contains(&x) && (0..h).contains(&y) { ink[(y * W + x) as usize] as f32 } else { 0.0 };
    let mut out = vec![255u8; (w2 * h2) as usize];
    for y in 0..h2 {
        for x in 0..w2 {
            let (u, v) = (((x - pad) as f32 + 0.5) / ZOOM as f32 - 0.5, ((y - pad) as f32 + 0.5) / ZOOM as f32 - 0.5);
            let (i, j) = (u.floor(), v.floor());
            let (a, b, i, j) = (u - i, v - j, i as i32, j as i32);
            let c = (at(i, j) * (1.0 - a) + at(i + 1, j) * a) * (1.0 - b) + (at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a) * b;
            out[(y * w2 + x) as usize] = 255 - c as u8;
        }
    }
    let wr = DataWriter::new()?;
    wr.WriteBytes(&out)?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&wr.DetachBuffer()?, BitmapPixelFormat::Gray8, w2, h2)?;
    let engine = Language::CreateLanguage(h!("en-US")).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)).or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())?;
    Ok(engine.RecognizeAsync(&bmp)?.join()?.Text()?.to_string())
}

// Tên này thành tên file
fn clean(s: &str) -> String {
    let s: String = s.replace(['’', '‘', '`', '´'], "'").chars().filter(|c| c.is_alphanumeric() || " '-".contains(*c)).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c| " '-".contains(c)).to_string()
}

// OCR đôi khi sai một hai chữ cái giữa các lần đọc
pub fn alike(a: &str, b: &str) -> bool {
    let f = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<Vec<_>>();
    let (a, b) = (f(a), f(b));
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diag + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()] <= a.len().min(b.len()) / 7
}

#[test]
fn names_alike() {
    assert!(alike("Leviathan's Fang Rod", "Leviathans Fang Red"));
    assert!(!alike("Rod Of The Zenith", "Leviathan's Fang Rod"));
    assert!(!alike("Fast Rod", "Long Rod"));
    assert!(!alike("", "Long Rod"));
}

// FISCH_NAMES = thư mục ảnh dải game dạng .raw (840x257)
#[test]
fn reads_names() {
    let Ok(dir) = std::env::var("FISCH_NAMES") else { return };
    for e in std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "raw")) {
        let b = std::fs::read(e.path()).unwrap();
        let f = Frame { w: 840, h: 257, p: b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() };
        let t = std::time::Instant::now();
        let m = mask(&f);
        println!("{:?} {:?} {:?} {} ms", e.file_name(), m.as_ref().map(|m| m.0), m.and_then(|(h, i)| read(h, &i)), t.elapsed().as_millis());
    }
}
