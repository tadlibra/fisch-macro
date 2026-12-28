// Cảnh biển pixel: mọi con vật là ảnh chữ bên dưới, vẽ vào khung 220x190 rồi phóng to 4 lần.
pub const W: i32 = 220;
pub const H: i32 = 190;
const WATER: i32 = 43;
const FLOOR: i32 = 172;
const FAR: u32 = 0x1C80B8;

fn ink(c: u8) -> u32 {
    match c {
        b'k' => 0x14213D, b'w' => 0xFFFFFF, b'o' => 0xFF8A2B, b'O' => 0xD95B1A, b'y' => 0xFFD34D, b'Y' => 0xD9A32B,
        b'b' => 0x3D8BFF, b'B' => 0x1E48B8, b'r' => 0xF4513F, b'R' => 0xB42A35, b'p' => 0xFFA6C9, b'P' => 0xE0689A,
        b'g' => 0x63C95C, b'G' => 0x2E8050, b'n' => 0x8E5A36, b'N' => 0x4A2A1A, b's' => 0xF5C08F, b'c' => 0xFFEFC9,
        b'v' => 0xA06BE0, b'V' => 0x6C3DB0, b'd' => 0x8FA3B8, b'l' => 0xDCE7EF, _ => 0,
    }
}

pub type Sprite = &'static str;
pub fn size(s: Sprite) -> (i32, i32) {
    (s.lines().map(str::len).max().unwrap_or(0) as i32, s.lines().count() as i32)
}
// Gọi f(x, y, màu) cho từng ô có màu; ô 'x' lấy màu tint
pub fn each(s: Sprite, tint: u32, flip: bool, mut f: impl FnMut(i32, i32, u32)) {
    let w = size(s).0;
    for (y, row) in s.lines().enumerate() {
        for (x, c) in row.bytes().enumerate().filter(|(_, c)| *c != b'.' && *c != b' ') {
            let x = x as i32;
            f(if flip { w - 1 - x } else { x }, y as i32, if c == b'x' { tint } else { ink(c) });
        }
    }
}

pub const CLOWN: Sprite = "\
......kkkk.......
....kkooookk.....
k..kooowwoookk...
okkooowwooooook..
oowwoowwoooowkok.
oowwoowwoooowkook
okkooowwoooooook.
k..kooowwoookkk..
....kkooookk.....
......kkkk.......";
pub const TANG: Sprite = "\
.....kkkkk.....
k...kbbbbbkk...
yk.kbbBBbbbbk..
yykbbBBBbbwkbk.
.yybBBBBBbbbbbk
yykbbBBBbbbbbk.
yk.kbbBBbbbbk..
k...kbbbbbkk...
.....kkkkk.....";
pub const PUFFER: Sprite = "\
.....y...y.....
...y.kkkkk.y...
....kyyyyyk....
..ykyyOyyyykk..
k.kyyyyyOyyyyk.
ykyyOyyyyywkyyk
yyyyyyyOyyyyykk
ykccyyyyyyyyyyk
k.kccccccccccck
..ykcccccccck..
....kcccccck...
...y.kkkkk.y...
.....y...y.....";
pub const TUNA: Sprite = "\
.........kkkkk............
k......kkBBBBBkkkk........
dk...kkBBBBBBBBBBBkkk.....
ddkkkBBBBBBBBBBBBBBBBkk...
.dddBBddddddddddddddBwkBk.
.dddddlllllllllllllldkkddk
ddkkkllllllllllllllllllkk.
dk...kkllllllllllllkkk....
k......kkkllllkkkkk.......
..........kkkk............";
pub const MINNOW: Sprite = "\
l.lll.
.llllk
l.lll.";
pub const JELLY: Sprite = "\
....kkkkk....
..kkpppppkk..
.kpwwpppppPk.
.kpwpppppppk.
kppppppppppPk
kpPppPppPppPk
kPkPPkPPkPPkk
.k.kk.kk.kk..";
pub const SQUID: Sprite = "\
.....k.....
....kPk....
...kPpPk...
..kPpppPk..
.kPPpppPPk.
.kkkpppkkk.
...kpppk...
...kpppk...
..kwkpkwk..
..kppppPk..
..kPkPkPk..
..P.P.P.P..
..P.P.P.P..
.P..P..P.P.";
pub const OCTOPUS: Sprite = "\
....kkkkkkk....
...kvvvvvvvk...
..kvvwvvvvvvk..
..kvvvvvvvvvk..
..kvkwvvvkwvk..
..kvkkvvvkkvk..
..kvvvvkvvvvk..
...kvvvvvvvk...
.kkvvVvvvVvvkk.
kvvkvvkvkvvkvvk
kVk.kVk.kVk.kVk
.k...k...k...k.";
pub const SHRIMP: Sprite = "\
............k.k.
.........kkkk.k.
.......kkprrrkk.
.....kkrprprkwk.
....krprprprrrkk
...krprprrkkkk..
..krprrkk.P.P...
.krprk.P.P......
krrk............
rRkrk...........
.k.kk...........";
pub const CRAB: Sprite = "\
.kk.............kk.
krrk...........krrk
kr.rk.........kr.rk
krrrk..k...k..krrrk
.krrk..w...w..krrk.
..krk..k...k..krk..
...krkkrrrrrkkrk...
....krrrrrrrrrk....
...krprrrrrrrRrk...
.kkkrrrkkkkkrrrkkk.
k.kkkRrrrrrrrRkkk.k
k.k..kkkkkkkkk..k.k";
pub const STAR: Sprite = "\
....o....
...oyo...
oooyoyooo
.ooyoyoo.
..ooyoo..
..oyoyo..
.ooo.ooo.
.o.....o.";
pub const TURTLE: Sprite = "\
......kkkkkkk.......
....kkGgGgGgGkk.....
...kGgGgGgGgGgGk.kk.
..kgGgGgGgGgGgGkkggk
.kkkkkkkkkkkkkkkgwkk
kggkcccccccccckggggk
.kk.kkggkkkkkkkkkkk.
....kgggk...kggk....
...kgggk.....kggk...
...kkk........kk....";
pub const BOAT: Sprite = "\
NNNN................................NNNN
NnnnNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNnnnN
.NrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrN.
.NwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwN.
..NnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnN..
...NnnnnnNnnnnnnnnNnnnnnnnnNnnnnnnnnN...
....NNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNN....";
pub const ANGLER: Sprite = "\
....yyyyy....
...yyyyyyy...
...rrrrrrr...
.YYYYYYYYYYY.
...ssssssN...
...ksksssN...
...sssssN....
....ssss.....
...bbbbbbb...
.sbbbbbbbbb..
s.bbbbbbbbb..
...bbbbbbbb..
...BBBBBBBB..";
pub const BOBBER: Sprite = "\
..k..
.krk.
krrrk
kwwwk
.kwk.";
pub const CORAL_A: Sprite = "\
..P...P.....P.
.pP..pP..P..pP
.pPP.pP.pP.pP.
..pPPpP.pPPpP.
P..pPPPPpPPP..
pP..pPPPPP....
.pPP.pPPP..P..
..pPPPPP..pP..
...pPPPPPPP...
.....pPPP.....
.....pPPP.....";
pub const CORAL_B: Sprite = "\
...yy...oo..
..yOOy.oOOo.
..yOOy.oOOo.
oo.oOo.oOo..
OOo.oOoOo.oo
oOOo.OOOooOO
.oOOoOOOOOo.
...oOOOOo...
....OOOO....";
pub const ROCK: Sprite = "\
.....dddd......
...ddlldddd....
..dlldddddddd..
.dldddddddkddd.
dddddkdddddddkd
ddkddddddddkddd";
pub const TICK: Sprite = "\
......g
.....gg
g...gg.
gg.gg..
.ggg...
..g....";
pub const ROD: Sprite = "\
..........nn
.........nN.
........nN.d
.......nN..d
......nN...d
.....nN....d
....nN....kkk
...nN....kxxxk
.ddN.....kxxxk
dldk.....kwwwk
.dNk......kkk
NN...........";

pub fn blend(a: u32, b: u32, k: f64) -> u32 {
    [0, 8, 16].iter().map(|i| (((a >> i & 255) as f64 * (1.0 - k) + (b >> i & 255) as f64 * k) as u32) << i).sum()
}

struct Swimmer {
    s: Sprite,
    x: f64,
    y: f64,
    v: f64,
    far: f64, // con ở xa thì ngả màu nước
    wave: f64,
    phase: f64,
}

pub struct Sea {
    back: Vec<u32>,
    pub buf: Vec<u32>,
    all: Vec<Swimmer>,
    bubbles: Vec<[f64; 3]>,
    seed: u32,
    t: f64,
    jump: Option<f64>,
    pub hook: Option<(i32, i32)>, // đầu dây câu; None = phao nổi trên mặt nước
}

fn sand(x: i32) -> i32 {
    let x = x as f64;
    FLOOR + (1.5 * (x * 0.06).sin() + (x * 0.17).sin()).round() as i32
}

fn band(c: &[u32], k: f64, x: i32, y: i32) -> u32 {
    let f = k.clamp(0.0, 0.999) * c.len() as f64 - 0.5;
    let i = f.floor();
    let cut = [0.35, 0.6, 0.7, 0.45][((x & 1) + (y & 1) * 2) as usize]; // chấm xen kẽ giữa hai tầng màu
    c[((i + if f - i > cut { 1.0 } else { 0.0 }) as i32).clamp(0, c.len() as i32 - 1) as usize]
}

fn dot(d: &mut [u32], x: i32, y: i32, c: u32) {
    if (0..W).contains(&x) && (0..H).contains(&y) {
        d[(y * W + x) as usize] = c;
    }
}

fn draw(d: &mut [u32], s: Sprite, x: i32, y: i32, flip: bool, far: f64) {
    each(s, 0, flip, |i, j, c| dot(d, x + i, y + j, if far > 0.0 { blend(c, FAR, far) } else { c }));
}

fn line(d: &mut [u32], (x0, y0): (i32, i32), (x1, y1): (i32, i32), c: u32) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=n {
        dot(d, x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, c);
    }
}

impl Sea {
    pub fn new() -> Sea {
        let fish = |s, x, y, v, far, wave| Swimmer { s, x, y, v, far, wave, phase: x };
        let all = vec![
            fish(MINNOW, 60.0, 60.0, 9.0, 0.55, 5.0), fish(MINNOW, 69.0, 64.0, 9.0, 0.55, 5.0), fish(MINNOW, 52.0, 65.0, 9.0, 0.55, 5.0),
            fish(MINNOW, 61.0, 69.0, 9.0, 0.55, 5.0), fish(MINNOW, 76.0, 59.0, 9.0, 0.55, 5.0),
            fish(TUNA, 20.0, 84.0, -5.0, 0.45, 1.0), fish(TURTLE, 150.0, 86.0, 4.0, 0.3, 2.0),
            fish(JELLY, 196.0, 80.0, -1.2, 0.1, 5.0), fish(JELLY, 104.0, 100.0, 1.0, 0.3, 4.0),
            fish(CLOWN, 30.0, 76.0, 8.0, 0.0, 2.0), fish(TANG, 120.0, 82.0, -7.0, 0.0, 2.0), fish(PUFFER, 176.0, 77.0, -4.0, 0.0, 2.0),
            fish(SQUID, 101.0, 140.0, 0.8, 0.0, 6.0), fish(CLOWN, 140.0, 155.0, -6.0, 0.15, 2.0), fish(TANG, 60.0, 158.0, 7.0, 0.15, 2.0),
        ];
        let mut s = Sea { back: paint(), buf: vec![0; (W * H) as usize], all, bubbles: vec![], seed: 7, t: 0.0, jump: None, hook: None };
        for _ in 0..16 {
            let b = [s.rnd(W) as f64, (WATER + s.rnd(FLOOR - WATER)) as f64, 7.0 + s.rnd(10) as f64];
            s.bubbles.push(b);
        }
        s
    }

    fn rnd(&mut self, n: i32) -> i32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.seed >> 8) % n as u32) as i32
    }

    // Câu xong: cá nhảy lên thuyền
    pub fn catch(&mut self) {
        self.jump = Some(0.0);
    }

    fn glow(&mut self, x: i32, y: i32, k: f64) {
        if (0..W).contains(&x) && (0..H).contains(&y) {
            let i = (y * W + x) as usize;
            self.buf[i] = blend(self.buf[i], 0xFFFFFF, k.max(0.0));
        }
    }

    pub fn step(&mut self, dt: f64) {
        self.t += dt;
        let t = self.t;
        self.buf.copy_from_slice(&self.back);
        for (v, x, y, w) in [(1.5, 60.0, 13, 24), (1.0, 170.0, 20, 32), (2.2, 120.0, 27, 16)] {
            let cx = ((t * v + x) % (W + 40) as f64) as i32 - 36;
            for (r, (a, b)) in [(w / 3, w * 2 / 3), (w / 6, w * 9 / 10), (0, w), (0, w)].into_iter().enumerate() {
                for i in a..b {
                    dot(&mut self.buf, cx + i, y + r as i32, if r == 3 { 0xD8EEF5 } else { 0xFFFFFF });
                }
            }
        }
        for r in 0..4 {
            // tia nắng xuyên nước
            let f = r as f64;
            let (x0, k) = (18.0 + f * 56.0 + 5.0 * (t * 0.25 + f).sin(), 0.07 + 0.04 * (t * 0.5 + f * 2.0).sin());
            for y in 0..FLOOR - 20 - WATER {
                for i in 0..9 + y / 14 {
                    self.glow((x0 - y as f64 * 0.35) as i32 + i, WATER + y, k * (1.0 - y as f64 / 130.0));
                }
            }
        }
        for s in &mut self.all {
            let w = size(s.s).0 as f64;
            s.x += s.v * dt;
            if s.x > W as f64 + 6.0 {
                s.x = -w - 4.0;
            }
            if s.x < -w - 6.0 {
                s.x = W as f64 + 4.0;
            }
            let (x, y) = (s.x.floor() as i32, (s.y + s.wave * (t * 0.9 + s.phase).sin()).round() as i32);
            if s.s == JELLY {
                for k in 0..4 {
                    for j in 0..9 + k % 2 * 3 {
                        let sway = (t * 3.0 + j as f64 * 0.7 + k as f64).sin().round() as i32;
                        dot(&mut self.buf, x + 2 + k * 3 + sway, y + 8 + j, blend(ink(b'P'), FAR, s.far));
                    }
                }
            }
            draw(&mut self.buf, s.s, x, y, s.v < 0.0, s.far);
        }
        for i in 0..self.bubbles.len() {
            self.bubbles[i][1] -= self.bubbles[i][2] * dt;
            if self.bubbles[i][1] < (WATER + 3) as f64 {
                self.bubbles[i][1] = FLOOR as f64;
                self.bubbles[i][0] = self.rnd(W) as f64;
            }
            let (x, y) = ((self.bubbles[i][0] + 1.5 * (t * 2.0 + i as f64).sin()) as i32, self.bubbles[i][1] as i32);
            if i % 3 == 0 {
                for (dx, dy, k) in [(0, -1, 0.7), (-1, 0, 0.6), (1, 0, 0.6), (0, 1, 0.5)] {
                    self.glow(x + dx, y + dy, k);
                }
            } else {
                self.glow(x, y, 0.6);
            }
        }
        let b = &mut self.buf;
        for (g, gx) in [2, 6, 40, 44, 49, 106, 110, 134, 181, 199, 216].into_iter().enumerate() {
            for j in 0..12 + g as i32 * 7 % 13 {
                // rong
                let x = gx + ((t * 1.4 + j as f64 * 0.35 + g as f64).sin() * j as f64 * 0.14).round() as i32;
                let y = sand(gx) - j;
                dot(b, x, y, ink(b'G'));
                dot(b, x + 1, y, ink(if j % 4 < 2 { b'g' } else { b'G' }));
            }
        }
        let walk = t * 5.0 % 260.0; // cua đi ngang qua lại
        let cx = if walk > 130.0 { 180.0 - (walk - 130.0) } else { 50.0 + walk };
        draw(b, CRAB, cx as i32, 176 + (t * 6.0) as i32 % 2, false, 0.0);
        draw(b, SHRIMP, (t * 3.5 % (W + 40) as f64) as i32 - 18, 178 - ((t * 3.0).sin().abs() * 2.0) as i32, false, 0.0);
        draw(b, OCTOPUS, 8 + (4.0 * (t * 0.4).sin()) as i32, 174 + (t * 1.5) as i32 % 2, false, 0.0);

        let (bob, bx) = ((t * 1.6).sin().round() as i32, 163); // thuyền, người câu, cần, dây
        draw(b, ANGLER, bx + 12, WATER - 18 + bob, false, 0.0);
        draw(b, BOAT, bx, WATER - 7 + bob, false, 0.0);
        let tip = (bx - 14, WATER - 22 + bob);
        line(b, (bx + 12, WATER - 8 + bob), tip, ink(b'N'));
        line(b, (bx + 12, WATER - 7 + bob), (bx + 2, WATER - 12 + bob), ink(b'N'));
        if let Some(h) = self.hook {
            line(b, tip, h, 0xFFFFFF);
        } else {
            let fy = WATER - 3 + (t * 2.1).sin().round() as i32;
            line(b, tip, (tip.0 - 5, fy), 0xFFFFFF);
            draw(b, BOBBER, tip.0 - 7, fy, false, 0.0);
        }
        for x in 0..W {
            // sóng
            let y = WATER + ((x as f64 * 0.22 + t * 1.8).sin() * 0.9).round() as i32;
            dot(b, x, y, 0xFFFFFF);
            dot(b, x, y + 1, 0x9BE8EE);
            dot(b, x, y + 2, 0x4CC9E0);
            if y > WATER {
                dot(b, x, y - 1, self.back[((WATER - 1) * W + x) as usize]);
            }
        }
        if let Some(k) = self.jump {
            let k = (k + dt / 1.1).min(1.0);
            draw(b, CLOWN, (118.0 + 62.0 * k) as i32, (WATER as f64 + 2.0 - 100.0 * k * (1.0 - k) - 8.0 * k) as i32, false, 0.0);
            if k < 0.4 {
                for i in 0..7 {
                    dot(b, 120 + i * 3, (WATER as f64 - 14.0 * (k * 7.0).sin() * (1.0 - (i - 3).abs() as f64 / 4.0)) as i32, 0xFFFFFF);
                }
            }
            self.jump = (k < 1.0).then_some(k);
        }
    }
}

// Phần đứng yên: trời, mặt trời, nước loang theo tầng, cát, đá, san hô
fn paint() -> Vec<u32> {
    let sky = [0x8FD9F5, 0xA9E4F7, 0xC6EEF6, 0xE2F6F0, 0xFFF3D2];
    let deep = [0x4CC9E0, 0x35B2D6, 0x2699C9, 0x1C80B8, 0x1768A3, 0x14538C, 0x124377];
    let mut d = vec![0; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            let top = sand(x);
            let c = if y == top || (y > top && (x * 7 + y * 13) % 23 != 0 && (x * 5 + y * 11) % 31 == 0) {
                0xFFE9B0
            } else if y > top {
                if (x * 7 + y * 13) % 23 == 0 { 0xC99A5B } else if y > top + 9 { 0xDDB26E } else { 0xEBC684 }
            } else if y < WATER {
                band(&sky, y as f64 / WATER as f64, x, y)
            } else {
                band(&deep, (y - WATER) as f64 / (FLOOR - WATER) as f64, x, y)
            };
            dot(&mut d, x, y, c);
        }
    }
    for y in -9i32..=9 {
        for x in -9i32..=9 {
            let r = x * x + y * y;
            if r <= 60 {
                dot(&mut d, 121 + x, 24 + y, if r <= 42 { 0xFFE066 } else { 0xFFEFA3 });
            }
        }
    }
    for (s, x, up, flip) in [(ROCK, 4, 4, false), (CORAL_B, 92, 7, false), (CORAL_A, 20, 9, false), (CORAL_A, 203, 9, true), (ROCK, 186, 4, true)] {
        draw(&mut d, s, x, sand(x + 6) - up, flip, 0.0);
    }
    draw(&mut d, STAR, 60, 181, false, 0.0);
    draw(&mut d, STAR, 160, 179, false, 0.0);
    d
}
