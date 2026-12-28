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
        self.p[(y * self.w + x) as usize]
    }
    fn diff(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
        gap(self.px(x1, y1), self.px(x2, y2))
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

// None = không có giao diện; Some(true) = vạch cá đang ở chính giữa
pub fn layout(f: &Frame, t: i32) -> Option<bool> {
    if t < 2 || t + 92 >= f.h {
        return None;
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
    let (mut same, mut stand, mut m) = (0, 0, 0);
    for y in (t + 8..=t + 56).step_by(3) {
        same += (f.diff(CX, y, CX, t + 54) < 30) as i32;
        stand += (f.diff(CX, y, CX - 9, y) > 14 || f.diff(CX, y, CX + 9, y) > 14) as i32;
        m += 1;
    }
    Some(same as f64 >= m as f64 * 0.85 && stand as f64 >= m as f64 * 0.6)
}

pub fn find(f: &Frame, need_centre: bool) -> Option<i32> {
    let (mut first, mut last) = (-1, -1);
    for t in 2..f.h - 92 {
        if layout(f, t).is_some_and(|c| c || !need_centre) {
            if first < 0 {
                first = t;
            }
            last = t;
        } else if first >= 0 {
            break;
        }
    }
    (first >= 0).then(|| (first + last) / 2)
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

// Ô đồ đang cầm có viền trắng rộng 67 px quanh nền tối; trả về x của viền trái
pub fn selected_slot(f: &Frame) -> Option<i32> {
    let low = |c: u32| (c & 255).min(c >> 8 & 255).min(c >> 16 & 255);
    let white = |x: i32, inside: i32| {
        let rows = (204..252.min(f.h)).step_by(3);
        let m = rows.len();
        m > 0 && rows.filter(|&y| low(f.px(x, y)) > 200 && low(f.px(x + inside, y)) < 150).count() as f64 >= m as f64 * 0.9
    };
    (4..f.w - 72).find(|&x| white(x, 4) && [66, 67, 65].iter().any(|k| white(x + k, -4)))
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

    // Màu nổi nhất của thanh, để tô cái phao cạnh tên cần
    pub fn tint(&self) -> u32 {
        let (mut sum, mut all) = ([0u64; 3], 1u64);
        for c in &self.tmpl {
            let v = [c >> 16 & 255, c >> 8 & 255, c & 255];
            let sat = (v.iter().max().unwrap() - v.iter().min().unwrap()) as u64;
            let k = sat * sat + 20;
            for i in 0..3 {
                sum[i] += v[i] as u64 * k;
            }
            all += k;
        }
        ((sum[0] / all) << 16 | (sum[1] / all) << 8 | sum[2] / all) as u32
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

impl Vision {
    pub fn begin(f: &Frame, top: i32, odd: bool) -> Vision {
        let c = HALF_TRACK as f64;
        let mut v = Vision {
            fish: c, bar: c, bar_w: 0.0, cost: 0.0, fish_score: 0.0, learned: false, mine: None, owned: false, top,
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
        let all = library();
        if all.is_empty() {
            return;
        }
        self.tries += 1;
        if (self.tries - 1) % 4 != 0 {
            return;
        }
        let own = self.marker.clone();
        let (top, mut best) = (self.top, 7.0);
        let mut hit: Option<(Arc<Skin>, i32, f64, i32, Vec<u32>)> = None;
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
                for l in 0..=N - k.w {
                    let (mut e, mut n) = (0, 0);
                    for u in (0..k.w).step_by(2) {
                        if (l + u - fx).abs() > 8 {
                            e += d(&q, l + u, &k.tmpl, u);
                            n += 1;
                        }
                    }
                    let e = e as f64 / n as f64;
                    if e < best {
                        best = e;
                        at = Some(l);
                    }
                }
                if let Some(l) = at {
                    hit = Some((k.clone(), l, self.fish, self.top, q));
                }
            }
            if best < 2.0 {
                break; // khớp rõ ràng, khỏi thử cần khác
            }
        }
        let Some((k, at, fish, top_hit, s)) = hit else {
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
        self.w = k.w;
        self.left = at;
        self.scaled = false;
        self.bg = s;
        self.bg_known = (0..N).map(|x| x < at - 6 || x >= at + k.w + 6).collect();
        self.bar = at as f64 + (k.w - 1) as f64 / 2.0;
        self.bar_w = k.w as f64;
        self.learned = true;
        self.base_cost = best * k.w as f64 / N as f64 + 0.5;
        self.mine = Some(k);
    }

    // Còn đang kéo cá không. Nền có thể trùng màu vạch cá, nên chỉ cần lạ không thấy được bố cục mới xét vạch cá,
    // và khi đã học thì hình thanh cũng phải khớp
    pub fn still_on(&self, layout: bool, odd: bool, seen: bool) -> bool {
        layout || (odd && seen && self.fish_score > 0.85 && (!self.learned || self.fits()))
    }

    fn fits(&self) -> bool {
        self.cost < self.base_cost * 1.5 + 2.5
    }

    // ---- mỗi khung hình ----
    // layout = bố cục đang hiện rõ. Không rõ mà vạch cá cũng mờ là đang bị chớp che: đừng học gì từ khung hình đó
    pub fn update(&mut self, f: &Frame, layout: bool) -> bool {
        self.track_fish(f); // mờ mà bố cục còn rõ thì cứ dùng vị trí cá trước đó
        if !layout && self.fish_score < 0.85 {
            return false;
        }
        if !self.learned {
            self.reuse(f);
        }
        if self.learned {
            let s = self.strip(f);
            self.track_bar(&s);
            self.total += 1;
            let fits = self.fits();
            if fits {
                self.good += 1;
                if self.good >= 30 && self.mine.is_none() && self.w == self.full_w {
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
        } else if self.centred {
            let s = self.strip(f);
            self.learn(Rc::new(s)); // vào giữa chừng thì không biết thanh ở đâu, học sẽ sai
        }
        true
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
        self.track_bar(&s);
        self.base_cost = self.cost;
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
        let e = e as f64 / N as f64 + (l as f64 + width as f64 / 2.0 - self.bar).abs() * 0.002 + if width == self.w { 0.0 } else { 0.15 };
        if e < b.e {
            *b = Best { e, l, w: width, scaled: sc };
        }
    }

    fn track_bar(&mut self, s: &[u32]) {
        let (fx, w, full) = (self.fish as i32, self.w, self.full_w);
        let mut o = vec![0; N as usize + 1];
        for x in 0..N {
            let v = if (x - fx).abs() < 9 { 0 } else if self.bg_known[x as usize] { d(s, x, &self.bg, x) } else { UNKNOWN };
            o[x as usize + 1] = o[x as usize] + v;
        }
        let mut b = Best { e: 1e9, l: self.left, w, scaled: self.scaled };
        for l in (0..=N - w).step_by(2) {
            self.attempt(s, &o, l, w, self.scaled, 3, &mut b);
        }
        let limit = self.base_cost * 1.5 + 2.5;
        if b.e > limit {
            self.skip -= 1;
            if self.skip < 0 {
                // thanh bị bóp/nở: dò cả độ rộng
                for width in (full / 3..=N.min(full * 13 / 10)).step_by(8) {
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
        for l in c.l - 2..=c.l + 2 {
            if l >= 0 && l + c.w <= N {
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

// Giữ chuột = thanh sang phải, thả = sang trái
#[derive(Default)]
pub struct Pilot {
    last: Option<(f64, f64)>,
    vf: f64,
    vb: f64,
    t: f64,
}

impl Pilot {
    pub fn hold(&mut self, fish: f64, bar: f64, w: f64, t: f64) -> bool {
        let dt = t - self.t;
        if let Some((pf, pb)) = self.last {
            if dt > 0.001 {
                self.vf += 0.5 * ((fish - pf) / dt - self.vf);
                self.vb += 0.5 * ((bar - pb) / dt - self.vb);
            }
        }
        self.last = Some((fish, bar));
        self.t = t;
        let target = (w / 2.0).max((2.0 * HALF_TRACK as f64 - w / 2.0).min(fish));
        target - bar + config::KD.get() as f64 / 100.0 * (if target == fish { self.vf } else { 0.0 } - self.vb) > 0.0
    }
}

#[cfg(test)]
mod sim;
