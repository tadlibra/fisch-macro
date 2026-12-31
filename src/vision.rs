// Mọi cần dùng chung bố cục; màu và hình thì khác nhau. Vì vậy: tìm bằng bố cục,
// rồi học màu vạch cá và hình thanh bằng cách xem phần nào trượt đi so với lúc đầu.
use crate::config;
use crate::rodname::alike;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

// Dải màn hình chứa giao diện kéo cá, toạ độ đã quy về cửa sổ rộng 1919 px; mỗi điểm là 0xRRGGBB
#[derive(Clone)]
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub p: Vec<u32>,
}

impl Frame {
    #[inline]
    fn px(&self, x: i32, y: i32) -> u32 {
        self.p.get((y * self.w + x) as usize).map_or(0, |c| *c) // cửa sổ game bị thu nhỏ giữa chừng thì hàng dưới không còn
    }
    fn diff(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
        gap(self.px(x1, y1), self.px(x2, y2))
    }
    // Ảnh dời sang trái dx điểm, mép thiếu thì lặp lại điểm ngoài cùng
    fn moved(&self, dx: i32) -> Frame {
        let p = self.p.chunks_exact(self.w as usize).flat_map(|r| (0..self.w).map(move |x| r[(x + dx).clamp(0, self.w - 1) as usize])).collect();
        Frame { w: self.w, h: self.h, p }
    }
}

#[inline]
fn gap(a: u32, b: u32) -> i32 {
    let c = |s: u32| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs();
    c(0).max(c(8)).max(c(16))
}

const CAP: i32 = 60;
const UNKNOWN: i32 = 9;
#[inline]
fn d1(a: u32, b: u32) -> i32 {
    (gap(a, b) - 5).clamp(0, CAP) // bỏ nhiễu nhỏ
}
#[inline]
fn d(a: &[u32], x: i32, b: &[u32], y: i32) -> i32 {
    let (a, b) = (&a[x as usize * K..][..K], &b[y as usize * K..][..K]);
    a.iter().zip(b).map(|(p, q)| d1(*p, *q)).sum::<i32>() / K as i32
}
fn mix(a: u32, b: u32, n: i32) -> u32 {
    let mut r = 0;
    for i in [0, 8, 16] {
        let p = (a >> i & 255) as i32;
        let e = (b >> i & 255) as i32 - p;
        r |= ((p + if e.abs() < n { e.signum() } else { e / n }) as u32) << i;
    }
    r
}

pub const CX: i32 = 420;
pub const HALF_TRACK: i32 = 389;
const HALF_PROG: i32 = 209;
pub const WIDTH: i32 = 840;
const L0: i32 = CX - HALF_TRACK;
const N: i32 = 2 * HALF_TRACK;
const ROWS: [i32; 6] = [14, 21, 27, 34, 41, 47]; // tính từ đỉnh vạch cá
const K: usize = ROWS.len();
const MARK: usize = 61;

// ---- tìm giao diện ----
fn edge(f: &Frame, x: i32, y: i32, min: i32) -> bool {
    (-2..=3).any(|k| f.diff(x - 5, y, x + k, y) >= min && f.diff(x + 6, y, x - 5, y) + f.diff(x + k, y, x + 6, y) >= min)
}

// Thanh tiến trình dưới thanh câu: ruột cao 9 px đồng màu theo chiều dọc, khác hẳn cảnh ở trên và dưới, dài đúng 418 px.
// Hầu hết cần giữ nguyên nó dù thanh câu có trang trí che kín hai mép
fn progress(f: &Frame, t: i32) -> bool {
    let a = t + 83; // hàng viền trên
    let column = |x: i32| {
        [2, 4, 6, 8].iter().all(|k| f.diff(x, a + 1, x, a + k) < 9 || f.diff(x, a + 9, x, a + k) < 9)
            && f.diff(x, a + 1, x, a + 9) < 14
            && f.diff(x, a - 1, x, a + 1) >= 10
            && f.diff(x, a + 11, x, a + 9) >= 10
    };
    let (mut hit, mut n) = (0, 0);
    for x in (CX - HALF_PROG + 4..CX + HALF_PROG - 3).step_by(6) {
        hit += column(x) as i32;
        n += 1;
        if n - hit > 14 {
            return false; // 70 cột, cho hỏng 1/5 vì hiệu ứng bay ngang
        }
    }
    let end = |x: i32, d: i32| [2, 5, 8].iter().filter(|k| f.diff(x - d * 5, a + **k, x + d * 5, a + **k) >= 10).count() >= 2;
    end(CX - HALF_PROG, 1) && end(CX + HALF_PROG, 1)
}

fn low(c: u32) -> i32 {
    (c & 255).min(c >> 8 & 255).min(c >> 16 & 255) as i32
}

// Duskwire trong chỗ tối: ruột thanh tiến trình đen như cảnh nên progress() không thấy. Chỉ còn viền sáng của nó
// và vạch cá trắng cao 61 px
fn dusk_outline(f: &Frame, t: i32) -> bool {
    let a = t + 83;
    let line = |x: i32| low(f.px(x, a)) - low(f.px(x, a - 2)) >= 25 && low(f.px(x, a + 10)) - low(f.px(x, a + 12)) >= 25;
    let (l, r) = (CX - HALF_PROG + 4, CX + HALF_PROG - 3);
    let n = (l..r).step_by(6).len();
    if (l..r).step_by(6).filter(|&x| line(x)).count() * 10 < n * 7 {
        return false; // lửa cháy trên thanh tiến trình che được tới 1/4
    }
    let white = |x: i32| (3..=57).step_by(3).filter(|k| low(f.px(x, t + k)) > 200).count() >= 16; // trên 19, vệt chém cắt ngang
    let mut run = 0;
    (L0..L0 + N).any(|x| {
        run = if white(x) { run + 1 } else { 0 };
        run >= 5
    })
}

// Bốn mép ngang của giao diện: đỉnh và đáy track, đỉnh và đáy thanh tiến trình. Lấy trung bình cả hàng nên nền lốm đốm
// (đất đỏ trong hang) tự triệt tiêu, chỉ còn mép thật. Trả về độ rõ của mép mờ nhất, 0 nếu không phải giao diện
fn lines(f: &Frame, t: i32) -> i32 {
    let row = |y: i32, x0: i32, x1: i32| {
        let (mut sum, mut n) = ([0; 3], 0);
        for x in (x0..x1).step_by(3) {
            let c = f.px(x, y);
            sum = [sum[0] + (c >> 16 & 255) as i32, sum[1] + (c >> 8 & 255) as i32, sum[2] + (c & 255) as i32];
            n += 1;
        }
        sum.map(|v| v * 10 / n)
    };
    let edge = |y: i32, x0: i32, x1: i32| {
        let r: Vec<[i32; 3]> = (y - 2..=y + 3).map(|y| row(y, x0, x1)).collect();
        (0..4).map(|i| (0..3).map(|c| (r[i][c] - r[i + 2][c]).abs()).max().unwrap()).max().unwrap() / 10
    };
    let mut least = i32::MAX;
    for y in [t + 16, t + 48] {
        least = least.min(edge(y, L0 + 4, L0 + N - 4));
        if least < 15 {
            return 0;
        }
    }
    for y in [t + 83, t + 94] {
        let (inside, beside) = (edge(y, CX - HALF_PROG + 4, CX + HALF_PROG - 4), edge(y, 100, 200).max(edge(y, 640, 740)));
        least = least.min(inside);
        if least < 15 || beside * 10 > inside * 6 {
            return 0; // mép chạy suốt cả bề ngang là của cảnh
        }
    }
    // giao diện đang rung ngang thì hai đầu thanh tiến trình lệch chỗ: để follow() kéo về. Lửa có thể che một đầu
    let col = |x: i32| (86..=92).fold([0; 3], |s: [i32; 3], y| std::array::from_fn(|i| s[i] + (f.px(x, t + y) >> (8 * i) & 255) as i32));
    let end = |x: i32| (x - 2..=x + 1).any(|x| (0..3).any(|i| (col(x - 1)[i] - col(x + 1)[i]).abs() >= 12 * 7));
    if end(CX - HALF_PROG) || end(CX + HALF_PROG) { least } else { 0 }
}

// None = không có giao diện; Some(true) = vạch cá đang ở chính giữa
pub fn layout(f: &Frame, t: i32) -> Option<bool> {
    if t < 2 || t + 95 >= f.h {
        return None;
    }
    if progress(f, t) || dusk_outline(f, t) || lines(f, t) > 0 {
        return Some(centred(f, t));
    }
    let (mut l, mut r, mut n) = (0, 0, 0);
    for y in (t + 18..=t + 44).step_by(2) {
        l += edge(f, CX - HALF_TRACK, y, 14) as i32;
        r += edge(f, CX + HALF_TRACK, y, 14) as i32;
        n += 1;
    }
    if (l as f64) < n as f64 * 0.8 || (r as f64) < n as f64 * 0.8 {
        return None;
    }
    let p: i32 = (t + 87..=t + 89).map(|y| edge(f, CX - HALF_PROG, y, 10) as i32 + edge(f, CX + HALF_PROG, y, 10) as i32).sum();
    if p < 4 {
        return None;
    }
    Some(centred(f, t))
}

// Cột x có phải vạch cá không: một màu suốt chiều cao và khác hẳn hai bên
fn upright(f: &Frame, t: i32, x: i32) -> bool {
    let differs = |x2: i32, y: i32| (0..f.w).contains(&x2) && f.diff(x, y, x2, y) > 14;
    let (mut same, mut stand, mut m) = (0, 0, 0);
    for y in (t + 8..=t + 56).step_by(3) {
        same += (f.diff(x, y, x, t + 54) < 30) as i32;
        stand += (differs(x - 9, y) || differs(x + 9, y)) as i32;
        m += 1;
    }
    if same as f64 >= m as f64 * 0.85 && stand as f64 >= m as f64 * 0.6 {
        return true;
    }
    // hình con cá: rộng hơn 20 px, có miệng và khe đuôi
    (same, stand, m) = (0, 0, 0);
    for y in (t + 6..=t + 48).step_by(3) {
        same += (f.diff(x, y, x, t + 32) < 30) as i32;
        stand += (differs(x - 14, y) && differs(x + 14, y)) as i32;
        m += 1;
    }
    same as f64 >= m as f64 * 0.8 && stand as f64 >= m as f64 * 0.8
}

fn centred(f: &Frame, t: i32) -> bool {
    upright(f, t, CX)
}

// Vạch cá khi vào giữa chừng, lúc nó không còn ở giữa track. Phải có đúng một chỗ giống vạch cá, nhô lên khỏi thanh, thì mới tin
fn fish_at(f: &Frame, t: i32) -> Option<i32> {
    let (mut found, mut from) = (None, -1);
    for x in 0..=N {
        let on = x < N
            && upright(f, t, L0 + x)
            && [6, 8].iter().all(|y| f.diff(L0 + x, t + 32, L0 + x, t + y) < 30)
            && [20, 26, 32, 38, 44].iter().all(|y| f.diff(L0 + x, t + y, L0 + x - 14, t + y).min(f.diff(L0 + x, t + y, L0 + x + 14, t + y)) > 14); // trang trí tối nằm sau track thì chìm vào track
        if on && from < 0 {
            from = x;
        }
        if !on && from >= 0 {
            if x - from >= 3 {
                if found.is_some() {
                    return None;
                }
                found = Some((from + x - 1) / 2);
            }
            from = -1;
        }
    }
    found
}

// Đang kéo cá: thấy cả bố cục lẫn vạch cá. Trả về đỉnh vạch cá
pub fn reeling(f: &Frame) -> Option<i32> {
    find(f, false).filter(|t| !hotbar(f) && (centred(f, *t) || fish_at(f, *t).is_some()))
}

pub fn find(f: &Frame, need_centre: bool) -> Option<i32> {
    if let Some(t) = (2..f.h - 95).rev().find(|&t| progress(f, t)) {
        return Some(t);
    }
    let clear: Vec<i32> = (2..f.h - 95).map(|t| lines(f, t)).collect();
    if let Some(&most) = clear.iter().max().filter(|m| **m > 0) {
        let from = clear.iter().position(|v| *v == most).unwrap();
        let run = clear[from..].iter().take_while(|v| **v * 10 >= most * 9).count();
        return Some(2 + (from + run / 2) as i32).filter(|t| !need_centre || centred(f, *t));
    }
    // cảnh nhiều sọc có thể tạo ra vài hàng giả: lấy đoạn khớp dài nhất
    let (mut best, mut n) = ((0, 0), 0);
    for t in 2..f.h - 92 {
        n = if layout(f, t).is_some_and(|c| c || !need_centre) { n + 1 } else { 0 };
        if n > best.0 {
            best = (n, t - n / 2);
        }
    }
    (best.0 > 0).then_some(best.1)
}

// Cần trang trí che cả mép track: so với cảnh trước đó, cả dải track đổi màu cùng lúc
pub fn appeared(before: &Frame, f: &Frame, t: i32) -> bool {
    let (mut n, mut m) = (0, 0);
    for x in (L0..L0 + N).step_by(6) {
        n += [24, 38].iter().all(|r| gap(before.px(x, t + r), f.px(x, t + r)) > 25) as i32;
        m += 1;
    }
    n as f64 > m as f64 * 0.7
}

// Thanh đồ đang hiện, kể cả khi không cầm gì: mép trên của 9 ô tối hẳn đi trên cùng một hàng. Lúc kéo cá thanh đồ luôn ẩn
pub fn hotbar(f: &Frame) -> bool {
    let sum = |x: i32, y: i32| [0, 8, 16].iter().map(|s| (f.px(x, y) >> s & 255) as i32).sum::<i32>();
    let line = |y: i32| (114..728).step_by(4).filter(|&x| sum(x, y - 1) - sum(x, y + 1) >= 15).count() >= 115; // trên 154 cột
    let pinion = || HELD_ROD.lock().unwrap().to_lowercase().contains("pinion"); // chỉ mới thử với cần này
    selected_slot(f).is_some() || (pinion() && f.h > 202 && (194..=200).any(line))
}

// Ô đồ đang cầm có viền trắng rộng 67 px quanh nền tối; trả về x của viền trái
pub fn selected_slot(f: &Frame) -> Option<i32> {
    // tên cần dài (Champions Rod) có chữ chạy sát viền: chỉ cần tối ở một trong ba cột cạnh viền
    let white = |x: i32, way: i32| {
        let rows = (204..252.min(f.h)).step_by(3);
        let m = rows.len();
        m > 0 && rows.filter(|&y| low(f.px(x, y)) > 200 && (2..=4).any(|k| low(f.px(x + k * way, y)) < 150)).count() as f64 >= m as f64 * 0.9
    };
    (4..f.w - 72).find(|&x| white(x, 1) && [66, 67, 65].iter().any(|k| white(x + k, -1)))
}

// Nút SHAKE trong ảnh cả cửa sổ game (quy về rộng 1919): chữ sáng nằm giữa đĩa tối, có vòng tròn sáng bao quanh.
// Không dựa vào màu vòng vì vòng đổi màu liên tục. Trả về tâm nút
pub fn shake_button(f: &Frame) -> Option<(i32, i32)> {
    let grey = |c: u32| ((c & 255) + (c >> 8 & 255) + (c >> 16 & 255)) as i32 / 3;
    let g: Vec<i32> = f.p.iter().map(|c| grey(*c)).collect();
    let at = |x: i32, y: i32| if (0..f.w).contains(&x) && (0..f.h).contains(&y) { g[(y * f.w + x) as usize] } else { 0 };
    // bảng cộng dồn số điểm sáng, để đếm nhanh trong một khung chữ nhật
    let w = f.w as usize + 1;
    let mut sum = vec![0i32; w * (f.h as usize + 1)];
    for y in 0..f.h as usize {
        let mut row = 0;
        for x in 0..f.w as usize {
            row += (g[y * f.w as usize + x] > 140) as i32;
            sum[(y + 1) * w + x + 1] = sum[y * w + x + 1] + row;
        }
    }
    let count = |x0: i32, y0: i32, x1: i32, y1: i32| {
        let i = |x: i32, y: i32| sum[y as usize * w + x as usize];
        i(x1, y1) - i(x0, y1) - i(x1, y0) + i(x0, y0)
    };
    let spin: Vec<(f32, f32)> = (0..32).map(|a| (a as f32 * std::f32::consts::TAU / 32.0).sin_cos()).collect();
    let far: Vec<[(i32, i32); 32]> = (0..68).map(|r| std::array::from_fn(|a| ((spin[a].1 * r as f32).round() as i32, (spin[a].0 * r as f32).round() as i32))).collect();
    let ring = |cx: i32, cy: i32| {
        (34..64usize).any(|r| {
            let p = |r: usize, a: usize| at(cx + far[r][a].0, cy + far[r][a].1);
            let mut miss = 0;
            // nhảy cóc quanh vòng để chữ thường bị loại sau vài điểm
            (0..32).map(|a| a * 13 % 32).all(|a| {
                miss += (p(r, a).max(p(r + 1, a)) <= p(r - 5, a) + 30) as i32;
                miss <= 5
            })
        })
    };
    for cy in (70..f.h - 70).step_by(2) {
        for cx in (70..f.w - 70).step_by(2) {
            let text = count(cx - 33, cy - 10, cx + 33, cy + 10);
            // hai nửa chữ đều nhau, trên và dưới chữ trống trơn
            if (90..700).contains(&text)
                && count(cx - 24, cy - 24, cx + 24, cy - 12) <= 12
                && count(cx - 24, cy + 12, cx + 24, cy + 24) <= 12
                && (count(cx - 33, cy - 10, cx, cy + 10) * 2 - text).abs() * 2 < text
                && ring(cx, cy)
            {
                return Some((cx, cy));
            }
        }
    }
    // nút nằm đè lên chữ khác thì không thấy chữ SHAKE: tìm vòng xanh của nó
    let blue: Vec<bool> = f.p.iter().map(|c| {
        let (r, g, b) = ((c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32);
        b > 150 && b - r > 45 && g > 90
    }).collect();
    let circle = |cx: i32, cy: i32| {
        let on = |r: usize, a: usize| blue[((cy + far[r][a].1) * f.w + cx + far[r][a].0) as usize];
        (44..67usize).step_by(2).any(|r| {
            let mut miss = 0;
            (0..32).map(|a| a * 8 % 32 + a / 4).all(|a| {
                miss += !on(r, a) as i32;
                miss <= 3
            }) && [16, 30].iter().all(|k| (0..32).filter(|a| on(r - k, *a)).count() <= 6) // ruột rỗng: thú cưng hình quả cầu xanh thì đặc
        })
    };
    // chỉ xét tâm có mép trái hoặc mép phải xanh mà phía trong không xanh (một bên có thể bị chữ che):
    // cảnh toàn nước xanh mà xét mọi điểm thì mất 10 giây, thanh câu hiện ra cũng không hay
    for cy in (70..f.h - 70).step_by(2) {
        let row = &blue[(cy * f.w) as usize..][..f.w as usize];
        for x in (0..f.w).filter(|x| row[*x as usize]) {
            let hollow = |x: i32| (0..f.w).contains(&x) && !row[x as usize];
            let mut near = (x + 44..x + 67).filter(|_| hollow(x + 1) && hollow(x + 16)).chain((x - 66..x - 43).filter(|_| hollow(x - 1) && hollow(x - 16)));
            if let Some(cx) = near.find(|&cx| cx >= 70 && cx < f.w - 70 && circle(cx, cy)) {
                return Some((cx, cy));
            }
        }
    }
    None
}

// ---- thư viện cần đã học: mỗi cần một file trong thư mục Skins ----
pub struct Skin {
    tmpl: Vec<u32>,
    marker: Vec<u32>,
    w: i32,
    fails: AtomicI32,
    file: Mutex<PathBuf>,
    rod: Mutex<String>, // tên cần đọc được trong game; rỗng nếu chưa biết
}

static SKINS: Mutex<Vec<Arc<Skin>>> = Mutex::new(Vec::new()); // cần vừa dùng đứng đầu
static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
pub static HELD_ROD: Mutex<String> = Mutex::new(String::new()); // tên cần đang cầm, rỗng nếu không đọc được

pub fn library() -> Vec<Arc<Skin>> {
    SKINS.lock().unwrap().clone()
}
pub fn has_saved() -> bool {
    !SKINS.lock().unwrap().is_empty()
}

pub fn forget(k: &Arc<Skin>) {
    SKINS.lock().unwrap().retain(|s| !Arc::ptr_eq(s, k));
    let _ = std::fs::remove_file(&*k.file.lock().unwrap());
}

pub fn load_skins(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut all = Vec::new();
    for e in std::fs::read_dir(dir)?.flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "skin") {
            all.extend(std::fs::read(&path).ok().and_then(|b| Skin::read(&b, path)).map(Arc::new)); // file hỏng: bỏ qua, macro sẽ học lại
        }
    }
    *SKINS.lock().unwrap() = all;
    *FOLDER.lock().unwrap() = Some(dir.to_path_buf());
    Ok(())
}

impl Skin {
    fn read(b: &[u8], file: PathBuf) -> Option<Skin> {
        let w = i32::from_le_bytes(b.get(..4)?.try_into().unwrap());
        let len = 4 * (1 + MARK + w.clamp(0, N) as usize * K);
        if !(16..=N).contains(&w) || b.len() < len {
            return None;
        }
        let (b, rod) = b.split_at(len); // sau mẫu là tên cần trong game, file cũ không có
        let rod = String::from_utf8(rod.to_vec()).ok()?;
        let v: Vec<u32> = b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        Some(Skin { w, marker: v[1..1 + MARK].to_vec(), tmpl: v[1 + MARK..].to_vec(), fails: AtomicI32::new(0), file: Mutex::new(file), rod: Mutex::new(rod) })
    }

    fn save(&self) {
        let head = [self.w as u32];
        let mut data: Vec<u8> = head.iter().chain(&self.marker).chain(&self.tmpl).flat_map(|v| v.to_le_bytes()).collect();
        data.extend(self.rod.lock().unwrap().as_bytes());
        let _ = std::fs::write(&*self.file.lock().unwrap(), data); // không ghi được thì vẫn nhớ tới lúc tắt app
    }

    fn is_rod(&self, held: &str) -> bool {
        let rod = self.rod.lock().unwrap().clone();
        alike(if rod.is_empty() { self.name() } else { rod }.as_str(), held)
    }

    // Tên do macro tự đặt, chưa phải tên cần
    fn unnamed(&self) -> bool {
        let n = self.name();
        ["Cần mới ", "New rod "].iter().any(|p| n.strip_prefix(p).is_some_and(|x| x.parse::<u32>().is_ok()))
    }

    pub fn name(&self) -> String {
        self.file.lock().unwrap().file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn rename(&self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || name.ends_with('.') || name.chars().any(|c| c < ' ' || "<>:\"/\\|?*".contains(c)) {
            return false;
        }
        let mut file = self.file.lock().unwrap();
        let to = file.with_file_name(format!("{name}.skin"));
        if to == *file {
            return true;
        }
        let case_only = to.to_string_lossy().to_lowercase() == file.to_string_lossy().to_lowercase();
        if (to.exists() && !case_only) || std::fs::rename(&*file, &to).is_err() {
            return false;
        }
        *file = to;
        true
    }

    // Học lúc giao diện đang trượt thì mẫu có thể lệch dọc một hàng: vẫn là cần cũ, không lưu thêm
    fn same(&self, o: &Skin) -> bool {
        if (self.w - o.w).abs() > 3 {
            return false;
        }
        let w = self.w.min(o.w) as usize;
        (-1i32..=1).any(|shift| {
            let (mut sum, mut n) = (0i64, 0i64);
            for x in 4..w - 4 {
                for r in 0..K as i32 {
                    if (0..K as i32).contains(&(r + shift)) {
                        sum += gap(self.tmpl[x * K + r as usize], o.tmpl[x * K + (r + shift) as usize]) as i64;
                        n += 1;
                    }
                }
            }
            sum < 16 * n
        })
    }
}

fn free_file(dir: &Path, name: &str) -> PathBuf {
    (1..).map(|i| dir.join(if i == 1 { format!("{name}.skin") } else { format!("{name} {i}.skin") })).find(|p| !p.exists()).unwrap()
}

// Nhiều cần dùng chung một kiểu thanh. k khớp hình thanh; trả về mục của đúng cần đang cầm, chưa có thì tạo
pub fn own(k: Arc<Skin>) -> Arc<Skin> {
    let held = HELD_ROD.lock().unwrap().clone();
    if held.is_empty() {
        return k;
    }
    // mục cũ chưa ghi tên cần trong game: nhận luôn nếu tên trùng, hoặc chưa ai đặt tên
    let adopt = |s: &Skin| {
        if s.unnamed() {
            s.rename(&held);
        }
        *s.rod.lock().unwrap() = held.clone();
        s.save();
    };
    let mine = if k.is_rod(&held) { Some(k.clone()) } else { library().into_iter().find(|s| s.is_rod(&held) && s.same(&k)) };
    if let Some(s) = mine {
        if s.rod.lock().unwrap().is_empty() {
            adopt(&s);
        }
        let mut all = SKINS.lock().unwrap();
        if let Some(i) = all.iter().position(|x| Arc::ptr_eq(x, &s)) {
            all[..=i].rotate_right(1);
        }
        return s;
    }
    let Some(dir) = FOLDER.lock().unwrap().clone() else { return k };
    if k.rod.lock().unwrap().is_empty() && k.unnamed() {
        adopt(&k);
        return k;
    }
    let new = Arc::new(Skin { tmpl: k.tmpl.clone(), marker: k.marker.clone(), w: k.w, fails: AtomicI32::new(0), file: Mutex::new(free_file(&dir, &held)), rod: Mutex::new(held) });
    new.save();
    SKINS.lock().unwrap().insert(0, new.clone());
    new
}

// Tên để hiện: mục đang dùng nếu đúng cần đang cầm (người dùng có thể đã đổi tên), không thì tên đọc trong game
pub fn title(k: Option<&Arc<Skin>>) -> Option<String> {
    let held = HELD_ROD.lock().unwrap().clone();
    if held.is_empty() {
        return k.map(|k| k.name());
    }
    let mine = library().into_iter().find(|s| s.is_rod(&held));
    Some(mine.map_or(held, |s| s.name()))
}

#[derive(Clone, Copy)]
struct Best {
    e: f64,
    l: i32,
    w: i32,
    scaled: bool,
}

pub struct Vision {
    pub fish: f64,
    pub bar: f64,
    pub bar_w: f64,
    pub cost: f64,
    pub fish_score: f64,
    pub learned: bool,
    pub mine: Option<Arc<Skin>>,
    owned: bool,
    noted: bool, // đã thấy nốt nhạc của Duskwire: từ đó bám nốt thay vì mép thanh
    note_seen: bool,
    note_lost: i32, // số khung liền không thấy nốt
    spot: (i32, i32, i32), // thanh thấy ở khung trước (trái, rộng) và số khung liền giống nhau
    waited: i32,
    dusk_w: i32, // bề rộng thanh Duskwire đo được; đổi theo enchant (78 px với Piercing, 116 với Herculean)
    dusk_guess: i32, // bề rộng đo ở khung trước, hai lần giống nhau mới tin
    top: i32, // y của đỉnh vạch cá
    marker: Vec<u32>,
    start: Vec<Rc<Vec<u32>>>,
    tmpl: Vec<u32>,
    bg: Vec<u32>,
    bg_known: Vec<bool>,
    full_w: i32,
    w: i32,
    left: i32,
    scaled: bool,
    base_cost: f64,
    pub centred: bool,
    good: i32,
    total: i32,
    bad: i32,
    tries: i32,
    tick: usize,
    skip: i32,
}

// Nốt nhạc trắng luôn nằm giữa thanh Duskwire, chép từ game: # trắng, . không trắng, + viền mờ. Hàng đầu ở top + 20
const NOTE: [&str; 24] = [
    "........+.........",
    "........+.........",
    "........+.........",
    "........++........",
    "........+#........",
    "........+##.......",
    "........+###......",
    "........+####+....",
    "........+#####+...",
    "........+#######..",
    "........+#++####+.",
    "........+#....###+",
    "........+#.....+##",
    "........+#......##",
    "........+#......#+",
    "........+#......++",
    "....+#++##.....++.",
    "..+#######.....+..",
    ".+########........",
    ".+########........",
    ".+########........",
    ".+#######+........",
    "..+#####+.........",
    "...+#++...........",
];
const NOTE_MID: i32 = 7; // cột của NOTE nằm đúng giữa thanh

fn is_dusk(name: &str) -> bool {
    name.split_whitespace().any(|w| alike("Duskwire", w)) // trước tên có thể lẫn enchant
}

impl Vision {
    pub fn begin(f: &Frame, top: i32, odd: bool) -> Vision {
        let c = HALF_TRACK as f64;
        let mut v = Vision {
            fish: c, bar: c, bar_w: 0.0, cost: 0.0, fish_score: 0.0, learned: false, mine: None, owned: false, noted: false, note_seen: false, note_lost: 0, spot: (0, 0, 0), waited: 0, dusk_w: 78, dusk_guess: 0, top,
            marker: (0..MARK as i32).map(|y| f.px(CX, top + y)).collect(),
            start: vec![], tmpl: vec![], bg: vec![], bg_known: vec![], full_w: 0, w: 0, left: 0, scaled: false, base_cost: 0.0,
            centred: odd || layout(f, top) == Some(true), good: 0, total: 0, bad: 0, tries: 0, tick: 0, skip: 0,
        };
        v.start.push(Rc::new(v.strip(f)));
        v.reuse(f);
        v
    }

    fn remember(&mut self) {
        let mut new = Skin { tmpl: self.tmpl.clone(), marker: self.marker.clone(), w: self.full_w, fails: AtomicI32::new(0), file: Mutex::default(), rod: Mutex::default() };
        if let Some(k) = library().into_iter().find(|k| k.same(&new)) {
            self.mine = Some(own(k));
            return;
        }
        let held = HELD_ROD.lock().unwrap().clone();
        if let Some(k) = library().into_iter().find(|k| k.is_rod(&held)) {
            self.mine = Some(k); // cần có hoạ tiết động: vẫn là cần đó, không thêm mục
            return;
        }
        if let Some(dir) = &*FOLDER.lock().unwrap() {
            let word = config::tr("Cần mới", "New rod");
            new.file = Mutex::new(if held.is_empty() { (1..).map(|i| dir.join(format!("{word} {i}.skin"))).find(|p| !p.exists()).unwrap() } else { free_file(dir, &held) });
            new.rod = Mutex::new(held);
            new.save();
        }
        let new = Arc::new(new);
        SKINS.lock().unwrap().insert(0, new.clone());
        self.mine = Some(new);
    }

    // Hết một con cá: mẫu khớp kém 3 lần liền là mẫu sai, xoá để lần sau học lại
    pub fn finish(&self) -> String {
        let s = format!("good {}/{}", self.good, self.total);
        let Some(m) = &self.mine else { return s };
        if self.total < 60 {
            return s;
        }
        let fails = if (self.good as f64) < self.total as f64 * 0.3 { m.fails.load(Relaxed) + 1 } else { 0 };
        m.fails.store(fails, Relaxed);
        if fails < 3 {
            return s;
        }
        forget(m);
        s + " forgot"
    }

    // Tìm cần đã biết khớp nhất với khung hình (kể cả khi cá đã chạy khỏi giữa)
    fn reuse(&mut self, f: &Frame) {
        let mut all = library();
        // Thanh Duskwire rất hẹp, lọt vào trong thanh của cần khác: biết chắc đang cầm cần khác thì bỏ nó ra
        let held = HELD_ROD.lock().unwrap().clone();
        if !held.is_empty() && !is_dusk(&held) {
            all.retain(|k| !is_dusk(&k.name()) && !is_dusk(&k.rod.lock().unwrap()));
        }
        if all.is_empty() {
            return;
        }
        self.tries += 1;
        if (self.tries - 1) % 4 != 0 {
            return;
        }
        let (own, full) = (self.marker.clone(), self.full_w);
        let (top, mut best, mut rank) = (self.top, 7.0, f64::MAX);
        // vào giữa chừng hoặc đang lạc thì thanh có thể đang bị bóp; lúc mới bắt đầu thì không, thử chỉ dễ nhầm cần
        let (squeezed, mut fill) = (self.learned || !self.centred, f64::MAX);
        let mut part: Option<(Arc<Skin>, i32, i32, f64, i32, Vec<u32>, f64)> = None;
        let mut hit: Option<(Arc<Skin>, i32, i32, f64, i32, Vec<u32>)> = None;
        if let Some(w) = middle(f, top).filter(|_| self.centred && !self.learned) {
            all.retain(|k| (k.w - w).abs() <= 12); // bề rộng đã thấy rõ: mục của cần khác, hoặc mục học sai, thì bỏ qua
        }
        for k in all {
            self.marker = k.marker.clone();
            for i in 0..7 {
                if best < 2.0 {
                    break;
                }
                // vị trí dọc có thể lệch vài pixel so với lúc học
                self.top = top + if i % 2 == 0 { i / 2 } else { -(i + 1) / 2 };
                self.fish = HALF_TRACK as f64;
                if self.top < 2 || self.top + 92 >= f.h || !self.track_fish(f) || self.fish_score < 0.8 {
                    continue;
                }
                let (q, fx) = (self.strip(f), self.fish as i32);
                let mut at = None;
                // thanh hẹp của cần khác lọt vừa trong thanh rộng: thấy rõ là rộng hơn thì chỉ còn so hoạ tiết
                let wider = seam(f, self.top, self.fish as i32).is_some_and(|b| b.2 > 0.9 && b.1 > k.w + 12);
                if let Some(l) = self.seen_bar(f, k.w).filter(|_| !wider) {
                    best = 1.0; // thấy chắc chắn, màu có thể khác lúc học
                    hit = Some((k.clone(), l, k.w, self.fish, self.top, q));
                    break;
                }
                for l in 0..=N - k.w {
                    let (mut e, mut n) = (0, 0);
                    for u in (0..k.w).step_by(2) {
                        if (l + u - fx).abs() > 8 {
                            e += d(&q, l + u, &k.tmpl, u);
                            n += 1;
                        }
                    }
                    let e = e as f64 / n as f64;
                    if e >= 7.0 {
                        continue;
                    }
                    // thanh gần trùng màu nền thì khớp ở nhiều chỗ: ưu tiên chỗ có hai mép rõ, và chính giữa nếu mới bắt đầu
                    let step = |a: i32, b: i32| if a < 0 || b >= N { 0 } else { d(&q, a, &q, b).min(20) };
                    let edges = step(l - 3, l + 2) + step(l + k.w - 3, l + k.w + 2);
                    let off = if self.centred && !self.learned { (l + k.w / 2 - HALF_TRACK).abs().min(20) } else { 0 };
                    let score = e - 0.1 * edges as f64 + 0.1 * off as f64;
                    if score < rank {
                        (best, rank) = (e, score);
                        at = Some(l);
                    }
                }
                if let Some(l) = at {
                    hit = Some((k.clone(), l, k.w, self.fish, self.top, q));
                } else if squeezed && hit.is_none() {
                    self.full_w = k.w;
                    if let Some((e, l, w, sum)) = self.squeezed(&q, &k).filter(|b| b.3 < fill) {
                        fill = sum;
                        part = Some((k.clone(), l, w, self.fish, self.top, q, e));
                    }
                }
            }
            if best < 2.0 {
                break; // khớp rõ ràng, khỏi thử cần khác
            }
        }
        if let (None, Some((k, l, w, fish, top, q, e))) = (&hit, part) {
            best = e;
            hit = Some((k, l, w, fish, top, q));
        }
        let Some((k, at, w, fish, top_hit, s)) = hit else {
            self.full_w = full;
            self.top = top;
            self.marker = own;
            self.fish = HALF_TRACK as f64;
            self.track_fish(f);
            return;
        };
        {
            let mut all = SKINS.lock().unwrap();
            if let Some(i) = all.iter().position(|x| Arc::ptr_eq(x, &k)) {
                all[..=i].rotate_right(1);
            }
        }
        self.top = top_hit;
        self.marker = k.marker.clone();
        self.fish = fish;
        self.tmpl = k.tmpl.clone();
        self.full_w = k.w;
        self.w = w;
        self.left = at;
        self.scaled = false;
        self.bg = s;
        self.bg_known = (0..N).map(|x| x < at - 6 || x >= at + w + 6).collect();
        self.bar = at as f64 + (w - 1) as f64 / 2.0;
        self.bar_w = w as f64;
        self.learned = true;
        self.base_cost = best * w as f64 / N as f64 + 0.5;
        self.mine = Some(k);
    }

    // Mép trái của thanh, biết trước nó rộng full: khung nào chứa nhiều cột "trong thanh" nhất mà ngoài khung ít nhất.
    // Vệt chém hay chữ đè lên một phần vẫn tìm ra
    fn seen_bar(&self, f: &Frame, full: i32) -> Option<i32> {
        let (steps, usual) = steps(f, self.top)?;
        let (mut inside, mut all) = (vec![0; N as usize + 1], vec![0; N as usize + 1]);
        for x in 0..N as usize {
            let ok = (x as i32 - self.fish as i32).abs() >= 8;
            all[x + 1] = all[x] + ok as i32;
            inside[x + 1] = inside[x] + (ok && 2 * steps[x] < usual) as i32;
        }
        let (mut best, mut from, mut to) = (0.0, 0, 0);
        for l in 0..=N - full {
            let (a, b, n) = (l as usize, (l + full) as usize, N as usize);
            let (hit, m) = (inside[b] - inside[a], all[b] - all[a]);
            let (stray, out) = (inside[n] - hit, all[n] - m);
            let (hit, clear) = (hit as f64 / m.max(1) as f64, 1.0 - stray as f64 / out.max(1) as f64);
            if hit < 0.75 || clear < 0.75 || hit + clear < best {
                continue;
            }
            if hit + clear > best {
                (best, from) = (hit + clear, l);
            }
            to = l;
        }
        (best > 0.0).then_some((from + to) / 2)
    }

    // Thanh đang bị bóp: (sai số mỗi cột, trái, rộng, điểm). Thanh đồng màu thì khúc nào cũng khớp,
    // nên cột bỏ ra ngoài cũng tính điểm để chọn khúc dài nhất
    fn squeezed(&self, q: &[u32], k: &Skin) -> Option<(f64, i32, i32, f64)> {
        let fx = self.fish as i32;
        let mut best: Option<(f64, i32, i32, f64)> = None;
        let mut try_at = |l: i32, w: i32, step: usize| {
            let (mut e, mut n) = (0, 0);
            for u in (0..w).step_by(step) {
                if (l + u - fx).abs() > 8 {
                    e += d(q, l + u, &k.tmpl, self.map(u, w, false)).min(25);
                    n += 1;
                }
            }
            let e = e as f64 / n.max(1) as f64;
            let sum = e * w as f64 + (20 * (N - w)) as f64; // xoáy nước che giữa thanh (tối đa 25) không được làm thanh cụt
            if e < 9.0 && best.is_none_or(|b| sum < b.3) {
                best = Some((e, l, w, sum));
            }
            best
        };
        let mut b = None;
        for w in (k.w / 3..k.w).step_by(8) {
            for l in (0..=N - w).step_by(4) {
                b = try_at(l, w, 11);
            }
        }
        let (_, l0, w0, _) = b?;
        for w in w0 - 6..=(w0 + 6).min(k.w) {
            for l in (l0 - 6).max(0)..=(l0 + 6).min(N - w) {
                b = try_at(l, w, 2);
            }
        }
        b
    }

    // Còn đang kéo cá không. Nền có thể trùng màu vạch cá, nên chỉ cần lạ không thấy được bố cục mới xét vạch cá,
    // và khi đã học thì hình thanh cũng phải khớp
    pub fn still_on(&self, layout: bool, odd: bool, seen: bool) -> bool {
        layout || (seen && self.note_seen) || (odd && seen && self.fish_score > 0.85 && (!self.learned || self.fits()))
    }

    // Cá ra khỏi thanh thì game rung cả giao diện: bám theo, giữ nguyên những gì đã học
    pub fn shift(&mut self, top: i32) {
        self.top = top;
    }

    // Game rung cả theo chiều ngang (đo được 8 px), bố cục lệch chừng đó là không nhận ra. Dò quanh chỗ đứng yên;
    // trả về ảnh đã kéo về đúng chỗ. Lệch ngang thì phải thấy cả vạch cá mới tin
    pub fn follow(&mut self, f: &Frame, home: i32) -> Option<(Frame, i32)> {
        let old = self.top;
        for dx in [0, 4, -4, 8, -8, 12, -12, 16, -16] {
            let g = f.moved(dx);
            let on: Vec<i32> = (home - 20..=home + 20).filter(|t| layout(&g, *t).is_some()).collect();
            let Some(&top) = on.get(on.len() / 2) else { continue };
            self.top = top;
            if dx == 0 || fish_at(&g, top).is_some() || (self.track_fish(&g) && self.fish_score > 0.8) {
                return Some((g, top));
            }
            self.top = old;
        }
        None
    }

    pub fn fits(&self) -> bool {
        self.cost < self.base_cost * 1.5 + 2.5
    }

    // ---- mỗi khung hình ----
    // layout = bố cục đang hiện rõ. Không rõ mà vạch cá cũng mờ là đang bị chớp che: đừng học gì từ khung hình đó
    pub fn update(&mut self, f: &Frame, layout: bool) -> bool {
        self.track_fish(f); // mờ mà bố cục còn rõ thì cứ dùng vị trí cá trước đó
        if layout && self.fish_score < 0.85 {
            // vạch cá đổi màu (Nates Blade: vàng sang cam lúc cá bị chém): tìm theo hình
            if let Some(x) = fish_at(f, self.top) {
                (self.fish, self.fish_score) = (x as f64, 0.85);
            }
        }
        let note = if self.dusky() { self.dusk_mid(f) } else { None };
        self.note_seen = note.is_some();
        if !layout && self.fish_score < 0.85 && !(self.note_seen && self.fish_score >= 0.7) {
            return false;
        }
        if self.follow_note(note) {
            self.total += 1;
            self.good += 1;
            return true;
        }
        if !self.learned {
            self.reuse(f);
        }
        if self.learned {
            let s = self.strip(f);
            // chưa lưu mà thanh thấy rõ lại rộng khác hẳn lúc học: lúc đó học nhầm, học lại
            let mut sure = walled(f, self.top, self.full_w, self.left);
            if sure.is_none() && self.mine.is_none() && !self.noted && self.w == self.full_w {
                if let Some((l, w)) = self.steady(f, self.fish as i32).filter(|b| (b.1 - self.full_w).abs() > 4) {
                    self.know(&s, l, w);
                    self.good = 0;
                }
            }
            sure = sure.or_else(|| self.seen_bar(f, self.full_w));
            match self.musical_bar(f) {
                // hứng hay trượt nốt nhạc làm thanh dài ngắn liên tục: đo thẳng độ rộng, đừng so với lúc học
                Some((l, w)) => {
                    (self.left, self.w, self.cost) = (l, w, 0.0);
                    (self.bar, self.bar_w) = (l as f64 + (w - 1) as f64 / 2.0, w as f64);
                }
                None => self.track_bar(&s, sure),
            }
            self.total += 1;
            let fits = self.fits();
            if fits {
                self.good += 1;
                if self.good >= 30 && self.mine.is_none() && !self.noted && self.w == self.full_w {
                    self.remember();
                    self.owned = true;
                }
                if self.good >= 30 && !self.owned {
                    self.owned = true;
                    self.mine = self.mine.take().map(own);
                }
            }
            self.bad = if fits { 0 } else { self.bad + 1 };
            if self.bad >= 20 {
                self.bad = 0; // lạc lâu: dò lại từ mẫu gốc
                self.tries = 0;
                self.reuse(f);
            }
        } else if let Some((l, w)) = self.musical_bar(f) {
            self.know(&self.strip(f), l, w);
        } else if !self.centred {
            // vào giữa chừng với cần lạ: tìm vạch cá ở bất cứ đâu, và chỉ tin khi thanh cũng lộ rõ
            if let Some(x) = fish_at(f, self.top) {
                if let Some((l, w)) = self.steady(f, x) {
                    self.marker = (0..MARK as i32).map(|y| f.px(L0 + x, self.top + y)).collect();
                    self.fish = x as f64;
                    self.track_fish(f);
                    self.know(&self.strip(f), l, w);
                }
            }
        } else {
            let s = self.strip(f);
            if let Some(w) = middle(f, self.top) {
                self.spot = (0, w, if (w - self.spot.1).abs() <= 2 { self.spot.2 + 1 } else { 1 });
                if self.spot.2 >= 5 {
                    self.know(&s, HALF_TRACK - w / 2, w);
                }
                return true;
            }
            // thanh trơn lộ rõ ngay giữa track: biết luôn độ rộng, khỏi chờ nó trượt
            if let Some((l, w, _)) = seam(f, self.top, self.fish as i32).filter(|b| b.2 > 0.92 && (2 * b.0 + b.1 - N).abs() <= 6) {
                self.know(&s, l, w);
                return true;
            }
            // vào giữa chừng mà cá tình cờ ở giữa track: thanh không ở giữa, học kiểu trượt sẽ ra sai độ rộng
            if let Some((l, w)) = self.steady(f, self.fish as i32) {
                self.know(&s, l, w);
            }
            // thanh rõ là lệch khỏi giữa (vệt chém che bớt nên chưa đủ tin): chờ thêm, học kiểu trượt lúc này là sai
            self.waited += 1;
            if self.learned || (self.waited < 60 && seam(f, self.top, self.fish as i32).is_some_and(|b| (2 * b.0 + b.1 - N).abs() > 12)) {
                return true;
            }
            self.learn(Rc::new(s)); // vào giữa chừng thì không biết thanh ở đâu, học sẽ sai
        }
        true
    }

    fn dusky(&self) -> bool {
        let held = HELD_ROD.lock().unwrap().clone();
        self.noted || is_dusk(&held) || [6, 54].iter().all(|i| gap(self.marker[*i], 0xFFFFFF) < 40) // tên có thể đọc sai
    }

    // Giữa thanh Duskwire theo nốt nhạc; None nếu không thấy hoặc bị vạch cá che gần hết
    fn note(&self, f: &Frame) -> Option<f64> {
        let white = |x: i32, y: i32| low(f.px(L0 + x, y)) > 150;
        let wide = NOTE[0].len() as i32;
        let (fx, mut best) = (self.fish.round() as i32, (0.7, None));
        for dy in -3..=3 {
            let y0 = self.top + 20 + dy;
            let lit: Vec<Vec<bool>> = (0..NOTE.len() as i32).map(|r| (0..N).map(|x| white(x, y0 + r)).collect()).collect();
            let tall: Vec<usize> = (0..N as usize).map(|x| lit.iter().filter(|r| r[x]).count()).collect();
            for l in 0..=N - wide {
                if tall[l as usize..(l + wide) as usize].iter().sum::<usize>() < 18 {
                    continue; // quá ít điểm trắng, khỏi so hình
                }
                let (mut on, mut all, mut stray, mut dark) = (0, 0, 0, 0);
                for (row, lit) in NOTE.iter().zip(&lit) {
                    for (i, c) in row.bytes().enumerate() {
                        let x = l + i as i32;
                        if (x - fx).abs() < 7 {
                            continue;
                        }
                        match c {
                            b'#' => (on, all) = (on + lit[x as usize] as i32, all + 1),
                            b'.' => (stray, dark) = (stray + lit[x as usize] as i32, dark + 1),
                            _ => {}
                        }
                    }
                }
                let score = on as f64 / all.max(1) as f64 - 2.0 * stray as f64 / dark.max(1) as f64;
                if all >= 25 && score > best.0 {
                    best = (score, Some((l + NOTE_MID) as f64));
                }
            }
        }
        best.1
    }

    // Cảnh sáng thì nốt cũng đen như thanh, không thấy được; bù lại thanh hiện rõ. Trả về mép trái và bề rộng
    fn dusk_bar(&self, f: &Frame) -> Option<(i32, i32)> {
        if !self.noted && !is_dusk(&HELD_ROD.lock().unwrap()) {
            return None;
        }
        seam(f, self.top, self.fish as i32).filter(|b| b.2 > 0.95 && (68..=125).contains(&b.1)).map(|b| (b.0, b.1))
    }

    // Mép trái thanh Duskwire là một vạch sáng mảnh. Phải sáng hơn cả hai bên: cảnh sáng thì mép phải cũng sáng lên y như
    // vậy, nhưng sáng luôn chứ không tối lại. Chỉ xét trong track, vì ngoài track cảnh có thể sáng hơn vạch
    fn dusk_edge(&self, f: &Frame) -> Option<i32> {
        let light = |x: i32, y: i32| { let c = f.px(L0 + x, self.top + y); (c & 255).max(c >> 8 & 255).max(c >> 16 & 255) as i32 };
        let score = |x: i32| {
            let mut all: Vec<i32> = (17..45).map(|y| light(x, y) - light(x - 2, y).max(light(x + 3, y))).collect();
            let hit = all.iter().filter(|d| **d >= 5).count();
            all.sort_unstable();
            if hit >= 24 { all[14].min(40) } else { 0 }
        };
        let (mut best, mut at) = (0, None);
        for x in (0..N - 58).filter(|x| (*x as f64 - self.fish).abs() > 8.0) {
            let s = score(x);
            if s * 9 > best * 10 {
                (best, at) = (s, Some(x));
            }
        }
        at
    }

    // Nốt nhạc nhấp nháy, chỉ thấy chừng 4 trên 10 khung hình; mép thanh thì gần như luôn thấy
    fn dusk_mid(&mut self, f: &Frame) -> Option<f64> {
        let (note, edge, bar) = (self.note(f), self.dusk_edge(f), self.dusk_bar(f));
        if let Some(l) = edge {
            let wide = bar.filter(|b| (b.0 - l).abs() <= 4).map(|b| b.1).or(note.map(|n| (2.0 * (n - l as f64)) as i32 + 1));
            if let Some(w) = wide.filter(|w| (68..=125).contains(w)) {
                if (w - self.dusk_guess).abs() <= 4 {
                    self.dusk_w = w;
                }
                self.dusk_guess = w;
            }
        }
        let mid = |l: i32, w: i32| l as f64 + (w - 1) as f64 / 2.0;
        let edge = edge.map(|l| mid(l, self.dusk_w));
        if let Some(n) = note {
            return Some(edge.filter(|e| (e - n).abs() < 6.0).unwrap_or(n));
        }
        // chưa thấy nốt lần nào thì chưa chắc là Duskwire; nhảy xa trong một khung hình là nhận nhầm dây câu
        edge.filter(|e| (self.noted || is_dusk(&HELD_ROD.lock().unwrap())) && (!self.noted || self.note_lost > 5 || (e - self.bar).abs() < 80.0)).or(bar.map(|b| mid(b.0, b.1)))
    }

    fn follow_note(&mut self, note: Option<f64>) -> bool {
        self.note_lost = if note.is_some() { 0 } else { self.note_lost + 1 };
        let bar = match note {
            Some(x) => x,
            None if !self.noted => return false,
            None if self.note_lost <= 20 => self.bar, // vạch cá hoặc hiệu ứng che trong chốc lát
            None => return false,
        };
        if !self.noted {
            self.noted = true;
            self.mine = library().into_iter().find(|k| is_dusk(&k.name()) || is_dusk(&k.rod.lock().unwrap()));
            let w = self.mine.as_ref().map_or(116, |k| k.w);
            (self.full_w, self.w) = (w, w.min(self.dusk_w));
            self.tmpl = self.mine.as_ref().map_or(vec![0; w as usize * K], |k| k.tmpl.clone());
            (self.bg, self.bg_known) = (vec![0; N as usize * K], vec![false; N as usize]); // mất nốt lâu thì quay về dò mép thanh
            self.owned = true;
        }
        // thanh không ra ngoài track, nên nốt sát mép cho biết thanh rộng tối đa bao nhiêu
        self.w = self.dusk_w.min(self.full_w).min((2.0 * bar.min(N as f64 - bar)) as i32 + 2).max(60);
        (self.bar, self.bar_w, self.cost) = (bar, self.w as f64, 0.0);
        self.left = ((bar - self.w as f64 / 2.0) as i32).clamp(0, N - self.w);
        self.learned = true;
        true
    }

    // Pinion's Aria: vạch cá chuyển từ xanh ngọc ở trên sang tím ở dưới; đổi skin thì nhận theo tên
    pub fn musical(&self) -> bool {
        let named = |n: &str| n.to_lowercase().contains("pinion");
        (gap(self.marker[6], 0x64e7fb) < 40 && gap(self.marker[54], 0xc996fc) < 40)
            || named(&HELD_ROD.lock().unwrap())
            || self.mine.as_ref().is_some_and(|k| named(&k.name()) || named(&k.rod.lock().unwrap()))
    }

    fn musical_bar(&self, f: &Frame) -> Option<(i32, i32)> {
        if !self.musical() {
            return None;
        }
        seam(f, self.top, self.fish as i32).filter(|b| b.2 > 0.9).map(|b| (b.0, b.1))
    }

    fn strip(&self, f: &Frame) -> Vec<u32> {
        (0..N).flat_map(|x| ROWS.iter().map(move |r| f.px(L0 + x, self.top + r))).collect()
    }

    fn track_fish(&mut self, f: &Frame) -> bool {
        let (mut best, mut bx, mut bn) = (0.0, -1, 0);
        for x in 0..N {
            let (mut hit, mut n) = (0.0, 0);
            for y in (5..=57).step_by(2) {
                let wgt = if !(9..=51).contains(&y) { 2 } else { 1 }; // hai đầu vạch nhô khỏi thanh nên đáng tin hơn
                n += wgt;
                hit += wgt as f64 * (1.0 - d1(f.px(L0 + x, self.top + y), self.marker[y as usize]).min(40) as f64 / 40.0);
            }
            let sc = hit / n as f64 - (x as f64 - self.fish).abs() * 0.0002;
            if sc > best + 0.02 {
                (best, bx, bn) = (sc, x, 1);
            } else if bx >= 0 && sc > best - 0.02 && x == bx + bn {
                bn += 1;
            }
        }
        self.fish_score = best;
        if best < 0.6 {
            return false;
        }
        self.fish = bx as f64 + (bn - 1) as f64 / 2.0;
        true
    }

    // Tìm độ trượt d và nửa độ rộng k sao cho: trong thanh ảnh trượt d, ngoài thanh ảnh đứng yên
    fn learn(&mut self, s: Rc<Vec<u32>>) {
        self.tick += 1;
        if self.tick % 8 == 0 {
            self.start.push(s.clone());
            if self.start.len() > 10 {
                self.start.remove(0);
            }
        }
        let a = self.start[self.tick % self.start.len()].clone();
        if Rc::ptr_eq(&a, &s) {
            return;
        }
        let (c, fx, n) = (HALF_TRACK, self.fish as i32, N as usize);
        let mut o = vec![0; n + 1];
        for x in 0..N {
            let v = if (x - c).abs() < 9 || (x - fx).abs() < 9 { 0 } else { d(&a, x, &s, x) };
            o[x as usize + 1] = o[x as usize] + v;
        }
        if o[n] < 120 {
            return;
        }
        let (mut best, mut bd, mut bk) = (o[n] as f64 * 0.55, 0, 0);
        let mut q = vec![0; n + 1];
        for sh in -160i32..=160 {
            if sh.abs() < 12 {
                continue;
            }
            for x in 0..N {
                let y = x + sh;
                let v = if !(0..N).contains(&y) { CAP } else if (x - c).abs() < 9 || (y - fx).abs() < 9 { 0 } else { d(&a, x, &s, y) };
                q[x as usize + 1] = q[x as usize] + v;
            }
            for k in 30..c - sh.abs() {
                let (l, r) = (c - k, c + k + 1);
                let (lo, hi) = (l.min(l + sh), r.max(r + sh));
                let e = (q[r as usize] - q[l as usize] + o[lo as usize] + o[n] - o[hi as usize] + UNKNOWN * sh.abs()) as f64 + 0.4 * k as f64;
                if e < best {
                    (best, bd, bk) = (e, sh, k);
                }
            }
        }
        if bd == 0 {
            return;
        }
        self.full_w = 2 * bk + 1;
        self.w = self.full_w;
        self.left = c - bk + bd;
        self.scaled = false;
        self.tmpl = a[(c - bk) as usize * K..][..self.full_w as usize * K].to_vec();
        for x in bk - 9..=bk + 9 {
            // chỗ vạch cá che: lấy từ khung hình mới nếu thấy
            let src = self.left + x;
            let ok = (0..N).contains(&src) && (src - fx).abs() > 9;
            for r in 0..K {
                self.tmpl[x as usize * K + r] = if ok { s[src as usize * K + r] } else { self.tmpl[(bk - 10) as usize * K + r] };
            }
        }
        self.bg = a.to_vec();
        self.bg_known = (0..N).map(|x| x < c - bk - 1 || x > c + bk + 1).collect();
        self.learned = true;
        self.base_cost = 0.0;
        self.track_bar(&s, None);
        self.base_cost = self.cost;
    }

    // Thanh lộ rõ ở bất cứ đâu, 5 khung hình liền giống nhau: (trái, rộng). Khung hình đang rung dễ cho ra thanh giả
    fn steady(&mut self, f: &Frame, fish: i32) -> Option<(i32, i32)> {
        let (l, w) = seam(f, self.top, fish).filter(|b| b.2 > 0.9).map_or((0, 0), |b| (b.0, b.1));
        let same = w > 0 && (w - self.spot.1).abs() <= 3 && (l - self.spot.0).abs() <= 40;
        self.spot = (l, w, if same { self.spot.2 + 1 } else { (w > 0) as i32 });
        (self.spot.2 >= 5).then_some((l, w))
    }

    fn know(&mut self, s: &[u32], l: i32, w: i32) {
        (self.full_w, self.w, self.left, self.scaled) = (w, w, l, false);
        self.tmpl = s[l as usize * K..][..w as usize * K].to_vec();
        let fx = self.fish as i32 - l;
        for x in (fx - 13).max(0)..(fx + 14).min(w) {
            let from = if x < fx && fx >= 14 { fx - 14 } else { (fx + 14).min(w - 1) } as usize * K; // vạch cá che: chép cột bên cạnh
            for r in 0..K {
                self.tmpl[x as usize * K + r] = self.tmpl[from + r];
            }
        }
        self.bg = s.to_vec();
        self.bg_known = (0..N).map(|x| x < l - 1 || x > l + w).collect();
        self.learned = true;
        self.base_cost = 0.5;
        self.track_bar(s, Some(l));
    }

    fn map(&self, u: i32, width: i32, sc: bool) -> i32 {
        if width == self.full_w {
            u
        } else if sc {
            u * (self.full_w - 1) / (width - 1).max(1)
        } else if u < width / 2 {
            u.min(self.full_w - 1)
        } else {
            (self.full_w - (width - u)).max(0)
        }
    }

    fn attempt(&self, s: &[u32], o: &[i32], l: i32, width: i32, sc: bool, step: i32, b: &mut Best) {
        let mut e = o[l as usize] + o[N as usize] - o[(l + width) as usize];
        let fx = self.fish as i32;
        for u in (step / 2..width).step_by(step as usize) {
            if (l + u - fx).abs() > 8 {
                e += step * d(s, l + u, &self.tmpl, self.map(u, width, sc));
            }
        }
        let e = e as f64 / N as f64 + (l as f64 + width as f64 / 2.0 - self.bar).abs() * 0.002 + if width == self.w { 0.0 } else { 0.15 + (width - self.w).abs() as f64 * 0.01 }; // thanh co giãn dần, không nhảy vọt
        if e < b.e {
            *b = Best { e, l, w: width, scaled: sc };
        }
    }

    // sure = vị trí thanh đã thấy chắc chắn bằng seam: khỏi dò, chỉ cập nhật hình đã học
    fn track_bar(&mut self, s: &[u32], sure: Option<i32>) {
        let (fx, w, full) = (self.fish as i32, self.w, self.full_w);
        let mut o = vec![0; N as usize + 1];
        for x in 0..N {
            let v = if (x - fx).abs() < 9 { 0 } else if self.bg_known[x as usize] { d(s, x, &self.bg, x) } else { UNKNOWN };
            o[x as usize + 1] = o[x as usize] + v;
        }
        let mut b = Best { e: 1e9, l: self.left, w, scaled: self.scaled };
        for l in (0..=N - w).step_by(2).filter(|_| sure.is_none()) {
            self.attempt(s, &o, l, w, self.scaled, 3, &mut b);
        }
        let limit = self.base_cost * 1.5 + 2.5;
        if b.e > limit && sure.is_none() {
            self.skip -= 1;
            if self.skip < 0 {
                // thanh bị bóp/nở: dò cả độ rộng
                for width in (full / 3..=N.min(full * 13 / 10)).step_by(8).filter(|x| (x - w).abs() <= 64) {
                    for l in (0..=N - width).step_by(6) {
                        self.attempt(s, &o, l, width, false, 9, &mut b);
                        self.attempt(s, &o, l, width, true, 9, &mut b);
                    }
                }
                for l in (0..=N - full).step_by(3) {
                    self.attempt(s, &o, l, full, false, 9, &mut b);
                }
                if b.w == w {
                    self.skip = 6; // chỉ là hiệu ứng che, đừng dò lại mỗi khung hình
                }
                let c = b;
                b.e = 1e9;
                for width in (c.w - 8..=c.w + 8).step_by(2) {
                    for l in c.l - 7..=c.l + 7 {
                        if width > 16 && l >= 0 && l + width <= N {
                            let sc = b.scaled;
                            self.attempt(s, &o, l, width, sc, 3, &mut b);
                        }
                    }
                }
            }
        }
        let c = b;
        b.e = 1e9;
        if let Some(l) = sure {
            b = Best { e: 0.0, l, w: full, scaled: false };
        } else {
            for l in (c.l - 2).max(0)..=(c.l + 2).min(N - c.w) {
                self.attempt(s, &o, l, c.w, c.scaled, 1, &mut b);
            }
        }
        (self.left, self.w, self.scaled, self.cost) = (b.l, b.w, b.scaled, b.e);
        self.bar = b.l as f64 + (b.w - 1) as f64 / 2.0;
        self.bar_w = b.w as f64;
        for x in 0..N {
            // học dần nền và hoạ tiết động
            if (x - fx).abs() < 12 {
                continue;
            }
            let i = x as usize * K;
            if x < b.l - 6 || x >= b.l + b.w + 6 {
                if self.cost > limit {
                    continue; // vị trí thanh có thể sai: học lúc này là biến một phần thanh thành nền, càng lúc càng lạc
                }
                for r in 0..K {
                    self.bg[i + r] = if self.bg_known[x as usize] { mix(self.bg[i + r], s[i + r], 3) } else { s[i + r] };
                }
                self.bg_known[x as usize] = true;
            } else if b.w == full && x >= b.l && x < b.l + b.w && self.cost < limit {
                let j = (x - b.l) as usize * K;
                for r in 0..K {
                    self.tmpl[j + r] = mix(self.tmpl[j + r], s[i + r], 8);
                }
            }
        }
    }
}

// Mép đứng rõ đến đâu ở từng cột, lấy trung bình theo chiều cao thanh. Thanh đổi màu lúc cá ra ngoài (Evil Pitchfork: trắng
// sang nâu tối) thì hai mép vẫn còn đó
fn walls(f: &Frame, top: i32) -> Vec<i32> {
    let col = |x: i32| {
        let mut sum = [0; 3];
        for y in (18..=45).step_by(3) {
            let c = f.px(L0 + x, top + y);
            sum = [sum[0] + (c >> 16 & 255) as i32, sum[1] + (c >> 8 & 255) as i32, sum[2] + (c & 255) as i32];
        }
        sum
    };
    let cols: Vec<[i32; 3]> = (-2..=N + 1).map(col).collect();
    (0..=N as usize).map(|x| (0..3).map(|c| (cols[x][c] - cols[x + 3][c]).abs()).max().unwrap() / 10).collect()
}

// Chỗ nổi bật hẳn trong dãy điểm (at, điểm): không có chỗ nào khác được quá 6 phần 10
fn peak(all: impl Iterator<Item = (i32, i32)> + Clone) -> Option<i32> {
    let (_, most) = all.clone().max_by_key(|a| a.1).filter(|a| a.1 >= 25)?;
    let near = all.clone().filter(|a| a.1 * 10 >= most * 6).map(|a| a.0);
    let (from, to) = (near.clone().min()?, near.max()?);
    (to - from <= 6).then_some((from + to) / 2)
}

// Thanh rộng w nằm đâu: hai mép đứng cách nhau đúng w. Mép thanh có khi tình cờ cách đầu track đúng w: thấy nhiều chỗ thì
// lấy chỗ gần nơi vừa thấy thanh (last = mép trái khi đó)
fn walled(f: &Frame, top: i32, w: i32, last: i32) -> Option<i32> {
    let e = walls(f, top);
    let e: Vec<i32> = (0..e.len()).map(|x| *e[x.saturating_sub(1)..(x + 2).min(e.len())].iter().max().unwrap()).collect(); // viền dày làm mép lệch 1 px
    let all = (0..=N - w).map(|l| (l, e[l as usize].min(e[(l + w) as usize])));
    peak(all.clone()).or_else(|| peak(all.filter(|a| (a.0 - last).abs() < 70)))
}

// Lúc mới bắt đầu thanh đứng chính giữa: hai mép đối xứng cho biết nó rộng bao nhiêu
fn middle(f: &Frame, top: i32) -> Option<i32> {
    let e = walls(f, top);
    let c = HALF_TRACK;
    peak((25..c - 8).map(|k| (k, (-1..=1).map(|d| e[(c - k + d) as usize].min(e[(c + k + d) as usize])).max().unwrap()))).map(|k| 2 * k)
}

// Mỗi cột đổi màu bao nhiêu khi đi qua hai mép track, và mức thường thấy ở cột ngoài thanh
fn steps(f: &Frame, top: i32) -> Option<(Vec<i32>, i32)> {
    let at = |top: i32| {
        let step = |x: i32| {
            let one = |a: i32, b: i32| f.diff(L0 + x, top + a, L0 + x, top + b);
            let (up, down) = (one(13, 17).min(one(14, 18)), one(48, 43).min(one(47, 42)));
            ((up + down).min(80), up.min(down))
        };
        let (all, both): (Vec<i32>, Vec<i32>) = (0..N).map(step).unzip();
        let usual = |v: &[i32]| {
            let mut sorted = v.to_vec();
            sorted.sort_unstable();
            sorted[N as usize * 8 / 10] // thanh dài nhất cũng chừa lại từng này cột ở ngoài
        };
        (usual(&both) >= 4, (usual(&all), all))
    };
    // giao diện hay rung vài pixel: lấy độ lệch dọc trúng mép track nhất
    // Lệch 3, 4 px thì một mép của thanh trắng trông như mép track và mọi thứ đảo ngược; mép track thật thì đổi màu cả trên lẫn dưới
    let better = |a: (bool, (i32, Vec<i32>)), b: (bool, (i32, Vec<i32>))| if b.0 as i32 * 1000 + b.1.0 > a.0 as i32 * 1000 + a.1.0 + 2 { b } else { a };
    let (_, (usual, all)) = [0, -1, 1, -2, 2, -3, 3, -4, 4].iter().map(|d| top + d).filter(|t| *t >= 0).map(at).reduce(better)?;
    (usual >= 8).then_some((all, usual))
}

// Thanh nhô khỏi track vài pixel trên và dưới. Đi dọc qua mép track thì cột ngoài thanh đổi màu (cảnh sang track),
// cột trong thanh thì không. Nhờ vậy thấy được thanh dù nó màu gì, đổi màu lúc nào, chưa học cũng được.
// Trả về trái, rộng, độ sạch 0..1; None nếu cảnh quá giống track hoặc thanh không rõ
pub fn seam(f: &Frame, top: i32, fish: i32) -> Option<(i32, i32, f64)> {
    let (steps, usual) = steps(f, top)?;
    let near = |x: i32| (x - fish).abs() < 8;
    let gain = |x: i32| if near(x) { 0 } else { (usual - 2 * steps[x as usize]).clamp(-usual, usual) };
    let (mut best, mut from, mut sum) = ((0, 0, 0), 0, 0);
    for x in 0..N {
        if sum <= 0 {
            (sum, from) = (0, x);
        }
        sum += gain(x);
        if sum > best.0 {
            best = (sum, from, x);
        }
    }
    let (_, l, r) = best;
    let share = |inside: bool| {
        let all: Vec<_> = (0..N).filter(|x| !near(*x) && ((l..=r).contains(x) == inside)).collect();
        all.iter().filter(|x| (gain(**x) > 0) == inside).count() as f64 / all.len().max(1) as f64
    };
    let clean = share(true).min(share(false));
    (r - l > 40 && clean > 0.8).then_some((l, r - l + 1, clean))
}

const SPEED_UP: f64 = 1400.0; // gia tốc thanh, px/s², đo trong game với Pinion's Aria
const LAG: f64 = 0.15; // từ lúc bấm tới lúc thấy thanh đổi hướng. Đo được cỡ 0,08 lúc máy rảnh, game giật thì dài hơn nhiều; đoán thiếu là thanh lắc qua lắc lại, đoán dư gần như không sao
const BRAKE: f64 = 1.6; // 2 = phanh sát nút
const CALM: f64 = 300.0; // px/s
const REACH: f64 = 0.15; // giữa thanh được lệch khỏi nốt mấy phần bề rộng thanh; 0,5 là nốt chạm mép

// Chạy tới aim: tăng tốc hết cỡ, phanh vừa kịp dừng đúng chỗ
fn rush(aim: f64, x: f64, v: f64, w: f64) -> bool {
    let wall = w / 2.0 + 40.0; // đâm vào đầu track là nảy ngược ra cả trăm pixel
    aim.min(2.0 * HALF_TRACK as f64 - wall).max(wall) - x - v * v.abs() / (BRAKE * SPEED_UP) > 0.0
}

// Chỗ gần cá nhất mà còn hứng được các nốt, nốt rơi trước được ưu tiên
fn between(fish: f64, notes: &[(f64, f64)], reach: f64) -> f64 {
    notes.iter().rev().fold(fish, |aim, n| aim.clamp(n.1 - reach, n.1 + reach))
}

// Giữ chuột = thanh sang phải, thả = sang trái
#[derive(Default)]
pub struct Pilot {
    last: Option<(f64, f64)>,
    vf: f64,
    vb: f64,
    t: f64,
    sent: Vec<(f64, bool)>, // các lệnh giữ (hoặc thả) gần đây
    calm: bool,             // lượt này có nốt nhạc: lúc chờ nốt đừng phóng theo cá, nốt mới hiện ra sẽ không kịp phanh
}

impl Pilot {
    // notes = nốt nhạc phải hứng (còn mấy giây nữa chạm thanh, vị trí), nốt tới trước đứng trước
    pub fn hold(&mut self, fish: f64, notes: &[(f64, f64)], bar: f64, w: f64, t: f64) -> bool {
        let dt = t - self.t;
        if let Some((pf, pb)) = self.last {
            if dt > 0.001 {
                self.vf += 0.5 * ((fish - pf) / dt - self.vf);
                self.vb += 0.5 * ((bar - pb) / dt - self.vb);
            }
        }
        self.last = Some((fish, bar));
        self.t = t;
        self.calm |= !notes.is_empty();
        let on = if notes.is_empty() { self.follow(fish, bar, w) } else { self.catch(fish, bar, w, notes) };
        self.sent.push((t, on));
        self.sent.retain(|s| t - s.0 < 0.4);
        on
    }

    // Các cú bấm gần đây chưa hiện lên màn hình: lát nữa thanh ở đâu, nhanh bao nhiêu
    fn ahead(&self, bar: f64) -> (f64, f64) {
        let (mut x, mut v) = (bar + self.vb * LAG, self.vb);
        for (i, &(from, on)) in self.sent.iter().enumerate() {
            let to = self.sent.get(i + 1).map_or(self.t, |n| n.0);
            let a = if on { SPEED_UP } else { -SPEED_UP };
            let from = from.max(self.t - LAG - 0.03); // vận tốc đo được cũng trễ thêm một khung rưỡi vì làm mượt
            if to > from {
                v += a * (to - from);
                x += a * (to - from) * (self.t - (from + to) / 2.0).min(LAG);
            }
        }
        (x, v)
    }

    // Có nốt là tới đứng dưới nốt ngay, chỉ nghiêng về phía cá trong tầm còn chắc hứng được. Đã thử bám cá tới lúc vừa kịp mới
    // ra: mô phỏng thì đẹp nhưng trong game thật thanh quay về trễ, trượt cả chục nốt trong hai phút
    fn catch(&self, fish: f64, bar: f64, w: f64, notes: &[(f64, f64)]) -> bool {
        let (x, v) = self.ahead(bar);
        rush(between(fish, notes, REACH * w), x, v, w)
    }

    fn follow(&self, fish: f64, bar: f64, w: f64) -> bool {
        let v = self.ahead(bar).1;
        if self.calm && v.abs() > CALM {
            return v < 0.0;
        }
        let target = (w / 2.0).max((2.0 * HALF_TRACK as f64 - w / 2.0).min(fish));
        target - bar + config::KD.get() as f64 / 100.0 * (if target == fish { self.vf } else { 0.0 } - self.vb) > 0.0
    }
}

#[cfg(test)]
pub mod sim;
