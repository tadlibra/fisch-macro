// Mô phỏng 6 loại cần trên ảnh thật. Cần thư mục ảnh: FISCH_SIM=<thư mục> cargo test sim -- --nocapture
use super::*;
use std::collections::VecDeque;
use std::fmt::Write;

pub struct Lcg(pub u32);
impl Lcg {
    pub fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

pub fn load(dir: &str, n: &str) -> Frame {
    let b = std::fs::read(format!("{dir}/{n}.raw")).unwrap();
    Frame { w: 840, h: 257, p: b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() }
}

fn copy(a: &Frame, x: i32, y: i32, b: &mut Frame, tx: i32, ty: i32) {
    if (0..b.w).contains(&tx) {
        b.p[(ty * b.w + tx) as usize] = a.px(x, y);
    }
}

pub static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); // thư viện cần là biến chung

#[test]
fn six_rods() {
    let Ok(dir) = std::env::var("FISCH_SIM") else { return };
    let _one = ONE.lock();
    let skins = Path::new(&dir).join("skins_rs");
    let _ = std::fs::remove_dir_all(&skins);
    load_skins(&skins).unwrap();
    for n in ["orig", "cat", "milk", "black", "white", "blue", "snow", "note", "guitar", "noreel"] {
        println!("find {n} top {}", find(&load(&dir, n), true).unwrap_or(-1));
    }
    assert!(find(&load(&dir, "noreel"), true).is_none());
    let (mut trace, mut worst) = (String::new(), vec![]);
    for (i, (name, bl, br)) in [("orig", 763, 1157), ("cat", 800, 1120), ("milk", 730, 1188), ("snow", 783, 1127), ("note", 921, 999), ("guitar", 803, 1117)].into_iter().enumerate() {
        for shrink in [false, true] {
            if shrink {
                load_skins(&skins).unwrap();
            }
            let odd = name == "guitar";
            let src = load(&dir, name);
            let top = find(&src, true).unwrap_or(87);
            let (l, r) = (bl - 539, br - 539);
            let (full, cx) = (r - l + 1, 420);
            let mut rnd = Lcg(5);
            let mut bg = src.clone();
            for y in top - 2..top + 64 {
                for x in l - 3..=r + 3 {
                    copy(&src, 34 + (x - l + 3) % (l - 40), y, &mut bg, x, y);
                }
            }
            let noise: Vec<i32> = (0..65536).map(|_| rnd.next(7) - 3).collect();
            let (mut bar, mut vb, mut fish, mut goal, mut w, mut hold) = (389.0f64, 0.0, 389.0f64, 389.0f64, full, false);
            let mut q = VecDeque::from([false, false]);
            let mut p = Pilot::default();
            let mut v: Option<Vision> = None;
            let (mut err, mut max, mut inside, mut count, mut slow, mut spent) = (0.0f64, 0.0f64, 0, 0, 0.0f64, 0.0f64);
            for t in 0..800i32 {
                if t > 40 {
                    q.push_back(hold);
                    vb += if q.pop_front().unwrap() { 700.0 } else { -700.0 } * 0.016;
                    bar += vb * 0.016;
                    if shrink && t > 300 {
                        let tw = if (t / 250) % 2 == 0 { (full as f64 * 0.42) as i32 } else { full };
                        w += (tw - w).signum() * (tw - w).abs().min(12);
                    }
                    let half = w as f64 / 2.0;
                    if bar < half {
                        (bar, vb) = (half, 0.0);
                    }
                    if bar > 778.0 - half {
                        (bar, vb) = (778.0 - half, 0.0);
                    }
                    if t > 70 {
                        if rnd.next(60) == 0 {
                            goal = (20 + rnd.next(738)) as f64;
                        }
                        fish += ((goal - fish) * 0.05).clamp(-5.0, 5.0);
                    }
                }
                let mut f = bg.clone();
                if i == 2 {
                    for y in top + 16..top + 46 {
                        for x in 32..808 {
                            if (x + y / 2 + t) % 90 < 14 && y % 30 > 8 && y % 30 < 20 {
                                f.p[(y * 840 + x) as usize] = 0xF0F0F0;
                            }
                        }
                    }
                }
                let b_left = (31.0 + bar - (w - 1) as f64 / 2.0).round_ties_even() as i32;
                for y in top + 3..top + 58 {
                    for u in 0..w {
                        let mut sx = l + if u < w / 2 { u } else { full - (w - u) };
                        if (sx - cx).abs() < 9 {
                            sx = cx - 10;
                        }
                        copy(&src, sx, y, &mut f, b_left + u, y);
                    }
                }
                let fx = (31.0 + fish).round_ties_even() as i32;
                for y in 0..62 {
                    for u in -4..=4 {
                        copy(&src, cx + u, top + y, &mut f, fx + u, top + y);
                    }
                }
                for (k, c) in f.p.iter_mut().enumerate() {
                    let ch = |s: usize| (((*c >> (8 * s) & 255) as i32 + noise[(k * 4 + s + t as usize * 7919) & 65535]).clamp(0, 255) as u32) << (8 * s);
                    *c = ch(0) | ch(1) | ch(2);
                }
                if t == 0 || t == 280 {
                    v = Some(Vision::begin(&f, top, odd));
                    if t == 0 {
                        continue;
                    }
                }
                let v = v.as_mut().unwrap();
                let at = std::time::Instant::now();
                v.update(&f, true);
                let ms = at.elapsed().as_secs_f64() * 1000.0;
                spent += ms;
                slow = slow.max(ms);
                writeln!(trace, "{name} {} {t} {:.1} {:.1} {} {:.3} {}", shrink as i32, v.fish, v.bar, v.bar_w, v.cost, v.learned as i32).unwrap();
                hold = v.learned && p.hold(v.fish, &[], v.bar, v.bar_w, t as f64 * 0.016);
                if v.learned {
                    let e = (v.bar - bar).abs();
                    err += e;
                    max = max.max(e);
                    count += 1;
                    inside += ((fish - bar).abs() <= w as f64 / 2.0) as i32;
                }
            }
            let share = 100 * inside / count.max(1);
            println!("{name:6} shrink {shrink:5} barErr {:.1} max {max:.0} inside {share}% avg {:.2} ms max {slow:.1} ms  {}", err / count as f64, spent / 800.0, v.unwrap().finish());
            // thanh của "note" chỉ rộng 78 px, "guitar" bị bóp là hai ca khó đã biết
            worst.push((name, count > 700 && share >= if name == "note" { 50 } else if odd { 65 } else { 88 }));
        }
    }
    std::fs::write(Path::new(&dir).join("trace_rs.txt"), trace).unwrap();
    assert!(worst.iter().all(|w| w.1), "{worst:?}");
    assert_eq!(library().len(), 6);
}

// Trang chủ Roblox có khung giống thanh câu nhưng không có vạch cá ở giữa
#[test]
fn home_page() {
    let Ok(dir) = std::env::var("FISCH_SIM") else { return };
    let f = load(&dir, "home");
    let top = find(&f, false);
    println!("home top {top:?}");
    assert!(find(&f, true).is_none());
    if let Some(t) = top {
        assert!(!Vision::begin(&f, t, false).centred);
    }
}

// Hai cần có thanh giống hệt nhau vẫn là hai mục riêng
#[test]
fn rods_sharing_a_bar() {
    let _one = ONE.lock();
    let dir = std::env::temp_dir().join(format!("fisch_rods_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let old: Vec<u8> = [40u32].iter().chain(&vec![7; MARK + 40 * K]).flat_map(|v| v.to_le_bytes()).collect(); // file kiểu cũ, chưa có tên cần
    std::fs::write(dir.join("Rod Of The Zenith.skin"), &old).unwrap();
    load_skins(&dir).unwrap();
    let hold = |n: &str| {
        *HELD_ROD.lock().unwrap() = n.into();
        own(library()[0].clone()).name()
    };
    assert_eq!(hold(""), "Rod Of The Zenith");
    assert_eq!(hold("Leviathan's Fang Rod"), "Leviathan's Fang Rod");
    assert_eq!(hold("Rod Of The Zenith"), "Rod Of The Zenith");
    assert_eq!(hold("Leviathans Fang Red"), "Leviathan's Fang Rod"); // OCR sai chữ
    assert!(library()[0].rename("Cần của tôi"));
    assert_eq!(hold("Leviathan's Fang Rod"), "Cần của tôi"); // người dùng đổi tên vẫn nhận ra
    load_skins(&dir).unwrap(); // mở lại app
    assert_eq!(library().len(), 2);
    assert_eq!(hold("Leviathan's Fang Rod"), "Cần của tôi");
    assert_eq!(hold("Rod Of The Zenith"), "Rod Of The Zenith");
    assert_eq!(library().len(), 2);
    HELD_ROD.lock().unwrap().clear();
    let _ = std::fs::remove_dir_all(&dir);
}

// Phát lại các khung hình chụp từ game: FISCH_REPLAY=thư mục <ms>.raw kèm Skins
#[test]
fn replay() {
    let Ok(dir) = std::env::var("FISCH_REPLAY") else { return };
    let _one = ONE.lock();
    load_skins(&Path::new(&dir).join("Skins")).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".raw").map(String::from)).collect();
    names.sort();
    *HELD_ROD.lock().unwrap() = std::env::var("FISCH_ROD").unwrap_or_default();
    let mut v: Option<(Vision, i32)> = None;
    let (mut old, mut t0) = (false, 0);
    for n in names {
        let ms: i32 = n.parse().unwrap_or(0);
        let f = load(&dir, &n);
        let on = (2..f.h - 92).any(|t| layout(&f, t).is_some());
        if v.is_none() || (on && !old) {
            if let Some(t) = find(&f, false) {
                v = Some((Vision::begin(&f, t, false), t));
                t0 = ms;
            }
        }
        old = on;
        // như engine: giây đầu giao diện còn trượt nên dò lại chỗ
        if let Some((v, t)) = v.as_mut().filter(|_| ms - t0 < 1000) {
            let near = [0, -1, 1].iter().any(|d| layout(&f, *t + d).is_some());
            if let Some(m) = find(&f, false).filter(|m| !near || (2..=20).contains(&(m - *t).abs())) {
                (*v, *t) = (Vision::begin(&f, m, false), m);
            }
        }
        if let Some((v, t)) = &mut v {
            let l = [0, -1, 1].iter().any(|d| layout(&f, *t + d).is_some());
            let seen = v.update(&f, l);
            assert!(on || !v.still_on(l, false, seen), "{n}: hết thanh câu mà vẫn tưởng đang kéo");
            println!("{n} any {} layout {} seen {} fish {:.0} score {:.2} bar {:.0} w {} cost {:.1} base {:.1}", on as i32, l as i32, seen as i32, v.fish, v.fish_score, v.bar, v.bar_w, v.cost, v.base_cost);
        }
    }
}

// Người chơi thu nhỏ cửa sổ Roblox giữa lúc kéo: khung hình thấp hẳn đi, app không được sập
#[test]
fn window_shrinks_mid_reel() {
    let _one = ONE.lock();
    let tall = Frame { w: WIDTH, h: 367, p: vec![0x204060; (WIDTH * 367) as usize] };
    for h in [0, 40, 100, 150, 200] {
        let low = Frame { w: WIDTH, h, p: vec![0x204060; (WIDTH * h) as usize] };
        let mut v = Vision::begin(&tall, 180, true);
        v.update(&low, true);
        Vision::begin(&low, 180, true).update(&low, true);
        appeared(&low, &low, 180);
        assert!(find(&low, false).is_none() && selected_slot(&low).is_none() && crate::rodname::mask(&low).is_none());
    }
}

// Cần trang trí che kín hai mép thanh câu (vd. Chasm-Stalker): vẫn tìm ra nhờ thanh tiến trình
#[test]
fn progress_bar_alone() {
    let mut f = Frame { w: WIDTH, h: 257, p: vec![0x50403A; (WIDTH * 257) as usize] };
    assert!(find(&f, false).is_none());
    for y in 168..=178 {
        for x in CX - HALF_PROG - 1..=CX + HALF_PROG {
            let border = y == 168 || y == 178 || x == CX - HALF_PROG - 1 || x == CX + HALF_PROG;
            f.p[(y * WIDTH + x) as usize] = if border { 0x7C5A58 } else if x < CX { 0xA24343 } else { 0x17110F };
        }
    }
    assert_eq!(find(&f, false), Some(85));
}

// Ảnh thật lúc đánh Megalodon: vào giữa chừng, thanh đang bị bóp còn 411 px, vạch cá lệch trái
#[test]
fn joins_with_squeezed_bar() {
    let Ok(dir) = std::env::var("FISCH_SIM") else { return };
    let _one = ONE.lock();
    load_skins(Path::new("Skins")).unwrap();
    let f = load(&dir, "mega");
    let t0 = std::time::Instant::now();
    let v = Vision::begin(&f, find(&f, false).unwrap(), false);
    println!("mega fish {} bar {} w {} {:?}", v.fish, v.bar, v.bar_w, t0.elapsed());
    assert!(v.learned && (v.fish - 225.0).abs() < 4.0 && (v.bar - 205.0).abs() < 8.0 && (v.bar_w - 411.0).abs() < 10.0);
}

// Duskwire: thanh đen chuyển màu dần trên nền gần đen, vào giữa chừng dễ đoán lệch chỗ
#[test]
fn finds_dark_bar() {
    let Ok(dir) = std::env::var("FISCH_SIM") else { return };
    let _one = ONE.lock();
    load_skins(Path::new("Skins")).unwrap();
    for (name, fish, bar) in [("note2", 296.0, 80.0), ("dusk", 389.0, 389.0)] {
        let f = load(&dir, name);
        let v = Vision::begin(&f, find(&f, false).unwrap(), false);
        println!("{name} fish {} bar {} w {}", v.fish, v.bar, v.bar_w);
        assert!((v.fish - fish).abs() < 3.0 && (v.bar - bar).abs() < 3.0);
    }
}

// FISCH_FULL = thư mục ảnh cả cửa sổ game 1920x1009; tên bắt đầu bằng "shake" là ảnh có nút
#[test]
fn sees_shake_button() {
    let Ok(dir) = std::env::var("FISCH_FULL") else { return };
    for p in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
        let f = Frame { w: 1920, h: 1009, p: std::fs::read(&p).unwrap().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() };
        assert_eq!(shake_button(&f).is_some(), p.file_name().unwrap().to_string_lossy().starts_with("shake"), "{p:?}");
    }
}

// Không cầm gì thì không ô nào sáng viền, nhưng thanh đồ vẫn đang hiện (màu đo từ ảnh chụp game)
#[test]
fn hotbar_without_item() {
    let _one = ONE.lock();
    *HELD_ROD.lock().unwrap() = "Pinion's Aria".into();
    let mut f = Frame { w: WIDTH, h: 261, p: vec![0x3B2A26; (WIDTH * 261) as usize] };
    assert!(!hotbar(&f));
    for y in 197..261 {
        for x in 111..731 {
            f.p[(y * WIDTH + x) as usize] = 0x110D0D;
        }
    }
    assert!(selected_slot(&f).is_none() && hotbar(&f));
    HELD_ROD.lock().unwrap().clear();
    assert!(!hotbar(&f)); // cần khác: như 2.0.1
}

// Duskwire thanh rất hẹp, lọt vào trong thanh của cần khác: không được lấy dữ liệu của nó cho cần đó
#[test]
fn other_rods_do_not_use_duskwire() {
    let _one = ONE.lock();
    let dir = std::env::temp_dir().join("fisch_dusk_test");
    for held in ["Fast Rod"] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy("Skins/Duskwire.skin", dir.join("Duskwire.skin")).unwrap();
        load_skins(&dir).unwrap();
        *HELD_ROD.lock().unwrap() = held.into();
        let mut f = Frame { w: WIDTH, h: 257, p: vec![0x50403A; (WIDTH * 257) as usize] };
        let top = 87;
        let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| f.p[(y * WIDTH + x) as usize] = c));
        fill(L0, L0 + N, top + 16, top + 46, 0x202028); // track
        fill(CX - 117, CX + 117, top + 11, top + 51, 0x3C6E9A); // thanh rộng 234
        fill(CX - 4, CX + 5, top, top + 61, 0xFFFFFF); // vạch cá trắng như Duskwire
        let mut v = Vision::begin(&f, top, true);
        for _ in 0..5 {
            v.update(&f, true);
        }
        println!("held {held:?} learned {} w {} from {:?}", v.learned, v.bar_w, v.mine.as_ref().map(|k| k.name()));
        assert!(!v.learned || (v.bar_w - 234.0).abs() < 6.0, "{held:?}: w {}", v.bar_w);
    }
    HELD_ROD.lock().unwrap().clear();
    let _ = std::fs::remove_dir_all(&dir);
}
// Cầm Duskwire mà cảnh sau thanh tối gần bằng track, hoặc tên bị đọc lẫn enchant: vẫn phải nhận ra
#[test]
fn duskwire_over_dark_scene() {
    let _one = ONE.lock();
    let dir = std::env::temp_dir().join("fisch_dusk_dark_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy("Skins/Duskwire.skin", dir.join("Duskwire.skin")).unwrap();
    load_skins(&dir).unwrap();
    let k = library()[0].clone();
    let (top, l) = (87, HALF_TRACK - 58);
    for held in ["Duskwire", "Yu etid Duskwire", ""] {
        *HELD_ROD.lock().unwrap() = held.into();
        for (scene, dark) in [(0, 0..0), (1, 0..330), (2, 250..600)] {
            for centred in [true, false] {
                let mut f = Frame { w: WIDTH, h: 257, p: (0..WIDTH * 257).map(|i| if dark.contains(&(i % WIDTH)) { 0x232328 } else { 0x909090 }).collect() };
                let mut put = |x: i32, y: i32, c: u32| f.p[((top + y) * WIDTH + L0 + x) as usize] = c;
                (16..46).for_each(|y| (0..N).for_each(|x| put(x, y, 0x202028))); // track
                for y in 11..51 {
                    let r = (0..K).min_by_key(|r| (ROWS[*r] - y).abs()).unwrap();
                    (0..k.w).for_each(|x| put(l + x, y, k.tmpl[x as usize * K + r]));
                }
                (0..61).for_each(|y| (-4..5).for_each(|x| put(HALF_TRACK + x, y, 0xFFFFFF))); // vạch cá
                let v = Vision::begin(&f, top, centred);
                assert!(v.learned && v.bar_w == 116.0 && (v.bar - HALF_TRACK as f64).abs() < 6.0, "{held} scene {scene} centred {centred}: learned {} w {} bar {}", v.learned, v.bar_w, v.bar);
            }
        }
    }
    HELD_ROD.lock().unwrap().clear();
    let _ = std::fs::remove_dir_all(&dir);
}

// Duskwire trong chỗ tối: cá ra ngoài thì thanh đen lẫn vào cảnh, chỉ còn nốt nhạc trắng giữa thanh. Chạy cả vòng nhìn và lái
#[test]
fn duskwire_follows_its_note() {
    let _one = ONE.lock();
    let _ = load_skins(Path::new("Skins"));
    let (top, half) = (87, 39.0);
    for held in ["Duskwire", ""] {
        *HELD_ROD.lock().unwrap() = held.into();
        let (mut off, mut inside, mut n) = (0.0f64, 0, 0);
        for seed in 1..=6u32 {
            let mut rnd = Lcg(seed);
            let draw = |bar: f64, fish: f64, seed: i32| {
                let mut f = Frame { w: WIDTH, h: 257, p: vec![0x09090B; (WIDTH * 257) as usize] };
                let mut put = |x: i32, y: i32, c: u32| if (0..N).contains(&x) { f.p[((top + y) * WIDTH + L0 + x) as usize] = c };
                (16..46).for_each(|y| (0..N).for_each(|x| put(x, y, 0x020202)));
                let (b, a) = (bar.round() as i32, fish.round() as i32);
                (11..51).for_each(|y| (b - 39..b + 39).for_each(|x| put(x, y, 0x010101)));
                for (r, row) in NOTE.iter().enumerate() {
                    for (i, c) in row.bytes().enumerate() {
                        put(b - NOTE_MID + i as i32, 20 + r as i32, match c { b'#' => 0xE5E5E5, b'+' => 0x606060, _ => 0 });
                    }
                }
                (0..61).for_each(|y| (a - 4..a + 5).for_each(|x| put(x, y, 0xFFFFFF)));
                (0..40).for_each(|i| put(a - 60 + i * 3 + seed % 5, i + 5, 0x109878)); // vệt chém ngang vạch cá
                f
            };
            let (mut bar, mut vb, mut fish, mut goal) = (389.0f64, 0.0f64, 389.0f64, 389.0f64);
            let mut v = Vision::begin(&draw(bar, fish, 0), top, true);
            let (mut p, mut lag) = (Pilot::default(), std::collections::VecDeque::from(vec![false; 4]));
            for i in 0..1500 {
                if rnd.next(60) == 0 { goal = (60 + rnd.next(658)) as f64; }
                if i > 100 { fish += ((goal - fish) * 0.06).clamp(-4.0, 4.0); }
                let f = draw(bar, fish, i);
                let seen = v.update(&f, false);
                let on = seen && v.learned && p.hold(v.fish, &[], v.bar, v.bar_w, i as f64 * 0.02);
                if i > 200 {
                    off = off.max((v.bar - bar).abs());
                    inside += ((fish - bar).abs() < half) as i32;
                    n += 1;
                }
                lag.push_back(on);
                vb += if lag.pop_front().unwrap() { 26.0 } else { -26.0 }; // 1300 px/s², đo trong game
                bar += vb * 0.02;
                if !(half..=N as f64 - half).contains(&bar) { (bar, vb) = (bar.clamp(half, N as f64 - half), -0.5 * vb); }
            }
        }
        println!("held {held:?} lệch nhất {off:.0} px, cá trong thanh {}%", inside * 100 / n);
        assert!(off < 16.0 && inside * 100 / n > 75, "{held:?} {off} {inside}/{n}");
    }
    HELD_ROD.lock().unwrap().clear();
}

// Champions Rod: chữ trên ô chạy sát viền trắng, vẫn phải biết là đang cầm
#[test]
fn slot_with_long_name() {
    let mut f = Frame { w: WIDTH, h: 261, p: vec![0x3B2A26; (WIDTH * 261) as usize] };
    let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| f.p[(y * WIDTH + x) as usize] = c));
    fill(110, 178, 197, 261, 0xFFFFFF);
    fill(111, 177, 198, 261, 0x0E0E0E);
    fill(113, 175, 215, 230, 0xF8F8F8); // chữ
    assert_eq!(selected_slot(&f), Some(110));
}

// Thanh trắng rộng chạm mép phải: mép của chính thanh trông như mép track, đừng nhận phần track tối bên kia làm thanh
#[test]
fn white_bar_at_the_end() {
    let (top, w) = (87, 427);
    for l in [0, 175, N - w] {
        let mut f = Frame { w: WIDTH, h: 257, p: vec![0x2A2220; (WIDTH * 257) as usize] };
        let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| f.p[(y * WIDTH + x) as usize] = c));
        fill(L0, L0 + N, top + 16, top + 46, 0x0C0A0A);
        fill(L0 + l, L0 + l + w, top + 11, top + 51, 0xF0F0F0);
        let (left, wide, _) = seam(&f, top, l + w / 2).unwrap();
        assert!((left - l).abs() < 3 && (wide - w).abs() < 5, "{l}: {left} {wide}");
    }
}

// Thanh Duskwire rộng hẹp theo enchant, và nốt nhạc không thấy được trên cảnh sáng: vẫn phải tìm đúng giữa thanh
#[test]
fn duskwire_widths_and_bright_water() {
    let _one = ONE.lock();
    let _ = load_skins(Path::new("Skins"));
    *HELD_ROD.lock().unwrap() = "Duskwire".into();
    let top = 87;
    for (scene, track) in [(0x4B3C48, 0x121012), (0x4BFFBE, 0x123F2F)] {
        for w in [78, 116] {
            let draw = |mid: i32, fish: i32| {
                let mut f = Frame { w: WIDTH, h: 257, p: vec![scene; (WIDTH * 257) as usize] };
                let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| f.p[((top + y) * WIDTH + L0 + x) as usize] = c));
                fill(0, N, 16, 46, track);
                let l = mid - w / 2;
                (0..w).for_each(|x| fill(l + x, l + x + 1, 11, 51, 0x010101 * (48 - x).max(0) as u32));
                fill(l, l + 1, 11, 51, 0x6E6E6E);
                fill(fish - 4, fish + 5, 0, 61, 0xFFFFFF);
                f
            };
            let mut v = Vision::begin(&draw(389, 389), top, true);
            for i in 0..300 {
                let (mid, fish) = (389 + i, 389 + i * 9 / 10);
                v.update(&draw(mid, fish), true);
                assert!(i < 3 || ((v.bar - mid as f64).abs() < 3.0 && (v.bar_w - w as f64).abs() < 5.0), "scene {scene:x} w {w} i {i}: bar {} w {} that {mid}", v.bar, v.bar_w);
            }
        }
    }
    HELD_ROD.lock().unwrap().clear();
}

// Cần có vạch cá là hình con cá (có mắt, miệng, khe đuôi). Học được cả khi bật macro giữa chừng, lúc thanh nằm ở mép
#[test]
fn fish_shaped_marker() {
    let _one = ONE.lock();
    let dir = std::env::temp_dir().join("fisch_icon_test");
    for skins in ["", "Skins"] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if !skins.is_empty() {
            std::fs::read_dir(skins).unwrap().flatten().for_each(|e| std::fs::copy(e.path(), dir.join(e.file_name())).map(|_| ()).unwrap());
        }
        load_skins(&dir).unwrap();
        let (top, w) = (87, 236);
        let draw = |bar: f64, fish: f64, skin: u32| {
            let mut f = Frame { w: WIDTH, h: 257, p: vec![0xF02008; (WIDTH * 257) as usize] };
            let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| f.p[((top + y) * WIDTH + L0 + x) as usize] = c));
            fill(0, N, 16, 46, 0x200000);
            fill(CX - L0 - HALF_PROG, CX - L0 + HALF_PROG, 84, 93, 0x400808);
            let (l, a) = (bar.round() as i32 - w / 2, fish.round() as i32);
            fill(l, l + w, 10, 52, 0x601018);
            fill(l + 2, l + w - 2, 12, 50, 0xB02828);
            for y in -7..56 {
                let half = if y < 14 { 3 + (y + 7) * 8 / 21 } else if y < 41 { 11 - (y - 14) * 7 / 27 } else { 4 + (y - 41) * 7 / 14 };
                fill(a - half, a + half + 1, y, y + 1, skin);
            }
            fill(a - 6, a + 7, 15, 17, 0xA04008); // miệng
            fill(a - 5, a + 6, 53, 56, 0x702000); // khe đuôi
            f
        };
        for (mut bar, mut fish) in [(389.0f64, 389.0f64), (118.0, 430.0), (118.0, 389.0)] {
            let f = draw(bar, fish, 0xFFE040);
            let t = find(&f, false).unwrap();
            let mut v = Vision::begin(&f, t, false);
            let (mut p, mut lag, mut rnd) = (Pilot::default(), VecDeque::from(vec![false; 4]), Lcg(3));
            let (mut vb, mut goal, mut inside) = (0.0, fish, 0);
            for i in 0..400 {
                if i % 50 == 40 {
                    goal = (60 + rnd.next(658)) as f64;
                }
                fish += ((goal - fish) * 0.06).clamp(-4.0, 4.0);
                let skin = if i / 60 % 2 == 1 { 0xFF8020 } else { 0xFFE040 }; // bị chém thì cá đổi sang cam
                let mut f = draw(bar, fish, skin);
                if i >= 200 {
                    // cá ra khỏi thanh thì game rung cả giao diện, cả ngang lẫn dọc
                    f = f.moved(rnd.next(21) as i32 - 10);
                    f.p.rotate_left(rnd.next(9) as usize * WIDTH as usize);
                    if layout(&f, v.top).is_none() {
                        f = v.follow(&f, t).unwrap_or_else(|| panic!("{i}: lạc khi rung")).0;
                    }
                }
                let on = v.update(&f, true) && v.learned && p.hold(v.fish, &[], v.bar, v.bar_w, i as f64 * 0.02);
                // rung ngang thì cả thanh lẫn cá cùng lệch, lái chỉ cần đúng khoảng cách giữa hai thứ
                let (db, df) = (v.bar - bar, v.fish - fish);
                let slack = if i < 200 { 9.0 } else { 14.0 };
                assert!(i < 8 || (v.learned && (db - df).abs() < 9.0 && db.abs() < slack && df.abs() < slack), "{skins:?} {i}: learned {} bar {}/{bar} fish {}/{fish}", v.learned, v.bar, v.fish);
                inside += (i >= 100 && (fish - bar).abs() < w as f64 / 2.0) as i32;
                lag.push_back(on);
                vb += if lag.pop_front().unwrap() { 26.0 } else { -26.0 };
                bar += vb * 0.02;
                let half = w as f64 / 2.0;
                if !(half..=N as f64 - half).contains(&bar) {
                    (bar, vb) = (bar.clamp(half, N as f64 - half), -0.5 * vb);
                }
            }
            assert!(inside > 270, "{inside}/300");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// Thú cưng hình quả cầu xanh từng bị nhận là nút SHAKE, làm macro bật UI Navigation. Nút thật là vòng xanh ruột tối
#[test]
fn blue_orb_is_not_shake() {
    for (hole, want) in [(0, false), (58, true)] {
        let mut f = Frame { w: 600, h: 500, p: vec![0x202028; 600 * 500] };
        for y in 0..500 {
            for x in 0..600 {
                let d = (x - 300) * (x - 300) + (y - 250) * (y - 250);
                if d <= 65 * 65 && d >= hole * hole {
                    f.p[(y * 600 + x) as usize] = 0x28C8E8;
                }
            }
        }
        assert_eq!(shake_button(&f).is_some(), want, "{hole}");
    }
}

// Nước xanh khắp màn hình từng làm việc tìm nút SHAKE mất 10 giây, macro bỏ lỡ cả thanh câu
#[test]
fn blue_water_is_fast() {
    let mut f = Frame { w: 1919, h: 1057, p: vec![0; 1919 * 1057] };
    for (i, c) in f.p.iter_mut().enumerate() {
        let (x, y) = (i % 1919, i / 1919);
        *c = if y > 600 && (x / 4 + y) % 44 < 18 { 0x802090 } else { 0x3C7CD0 };
    }
    let start = std::time::Instant::now();
    assert_eq!(shake_button(&f), None);
    assert!(start.elapsed().as_millis() < 1500, "{:?}", start.elapsed());
}

// Evil Pitchfork: nền đất đỏ lốm đốm, thanh trắng có hai mũi tên, cá ra ngoài thì thanh đổi sang nâu tối.
// Trước đây nhận khung lệch 23 px rồi học nhầm nửa thanh, cá vừa ra ngoài là mất dấu
#[test]
fn bar_that_goes_dark() {
    let _one = ONE.lock();
    let dir = std::env::temp_dir().join("fisch_dark_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    load_skins(&dir).unwrap();
    let (top, w, mut rnd) = (90, 311, Lcg(5));
    let ground: Vec<u32> = (0..WIDTH * 269).map(|_| { let k = rnd.next(70) as u32; (0x30 + k) << 16 | (5 + k / 4) << 8 | 4 }).collect();
    let draw = |bar: i32, fish: i32| {
        let mut f = Frame { w: WIDTH, h: 269, p: ground.clone() };
        let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| f.p[((top + y) * WIDTH + L0 + x) as usize] = c));
        fill(0, N, 16, 49, 0x735048);
        fill(0, N, 17, 48, 0x360501);
        fill(180, 598, 83, 95, 0x615255);
        fill(181, 597, 84, 94, 0x3C0D07);
        let l = bar - w / 2;
        let (body, arrow) = if (bar - fish).abs() < w / 2 { (0xF1F1F1, 0x808080) } else { (0x58342B, 0x848587) };
        fill(l, l + w, 11, 52, body);
        fill(l + 20, l + 46, 28, 36, arrow);
        fill(l + w - 46, l + w - 20, 28, 36, arrow);
        fill(fish - 4, fish + 5, 0, 62, 0x671515);
        f
    };
    let f = draw(389, 389);
    let t = find(&f, true).unwrap();
    assert!((t - top).abs() <= 2, "đỉnh {t}");
    let mut v = Vision::begin(&f, t, false);
    for i in 0..200 {
        let bar = if i < 20 { 389 } else { 389 - ((i - 20) * 6).min(230) };
        let fish = 389 + if i < 120 { 0 } else { (i - 120) * 3 };
        assert!(v.update(&draw(bar, fish), true), "{i}");
        assert!(i < 8 || (v.learned && (v.bar - bar as f64).abs() < 5.0 && (v.fish - fish as f64).abs() < 5.0 && (v.bar_w - w as f64).abs() < 5.0), "{i}: bar {}/{bar} w {} fish {}/{fish}", v.bar, v.bar_w, v.fish);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
