// Pinion's Aria: nốt nhạc rơi xuống thanh câu. Trượt một nốt mất nhiều tiến độ hơn để cá ra ngoài một lát, nên nốt được ưu tiên.
use crate::vision::{Frame, CX, HALF_TRACK};

struct Note {
    x: f64, // theo track, như vị trí cá
    y: f64, // đáy nốt
    t: f64,
    y0: f64,
    t0: f64,
    speed_from: [(f64, f64); 2], // (lúc, y) cách đây 0,15-0,3 giây
    v: f64,
}

#[derive(Default)]
pub struct Notes {
    all: Vec<Note>,
}

// Nốt có màu tím nhạt ở trên, xanh nhạt ở dưới, nốt đơn cỡ 37x66, nốt đôi 68x60. Trả về giữa nốt theo track và đáy nốt
fn find(sky: &Frame) -> Vec<(f64, f64)> {
    let mut boxes: Vec<[i32; 5]> = vec![]; // trái, phải, trên, dưới, số điểm
    for y in (0..sky.h).step_by(2) {
        for x in (CX - HALF_TRACK..CX + HALF_TRACK).step_by(2) {
            let c = sky.p[(y * sky.w + x) as usize];
            let (r, g, b) = ((c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32);
            if b < 235 || r < 165 || g < 180 || !(25..=95).contains(&(b - r)) || !(30..=75).contains(&(b - g)) {
                continue;
            }
            if let Some(k) = boxes.iter_mut().find(|k| x >= k[0] - 26 && x <= k[1] + 26 && y <= k[3] + 8) {
                *k = [k[0].min(x), k[1].max(x), k[2], y, k[4] + 1];
            } else if boxes.len() < 64 {
                boxes.push([x, x, y, y, 1]);
            } else {
                return vec![]; // cả màn hình loá màu này
            }
        }
    }
    boxes.retain(|k| (20..=80).contains(&(k[1] - k[0])) && (40..=90).contains(&(k[3] - k[2])) && k[4] > 60 && k[3] < sky.h - 4);
    boxes.iter().map(|k| ((k[0] + k[1]) as f64 / 2.0 - (CX - HALF_TRACK) as f64, k[3] as f64)).collect()
}

impl Notes {
    // line = y của đỉnh thanh câu, cùng gốc toạ độ với sky
    pub fn look(&mut self, sky: &Frame, line: f64, t: f64) {
        self.track(find(sky), line, t);
    }

    fn track(&mut self, found: Vec<(f64, f64)>, line: f64, t: f64) {
        for (x, y) in found {
            let old = self.all.iter_mut().find(|n| (n.x - x).abs() < 25.0 && y > n.y - 6.0 && (y - n.at(t)).abs() < 90.0);
            let Some(n) = old else {
                self.all.push(Note { x, y, t, y0: y, t0: t, speed_from: [(t, y); 2], v: 0.0 });
                continue;
            };
            (n.x, n.y, n.t) = (x, y, t);
            let (t1, y1) = n.speed_from[0];
            if t - t1 > 0.03 {
                n.v = (y - y1) / (t - t1);
            }
            if t - n.speed_from[1].0 > 0.15 {
                n.speed_from = [n.speed_from[1], (t, y)];
            }
        }
        // gần thanh câu nốt bị che: đoán tiếp theo tốc độ cho tới khi rơi qua thanh
        self.all.retain(|n| if n.falling() { n.at(t) < line + 35.0 && t - n.t < 1.5 } else { t - n.t < 0.2 });
    }

    // Nốt đang rơi: (còn mấy giây, vị trí), nốt tới trước đứng trước. Giữ thêm một chút sau lúc chạm: giờ đoán có thể sớm hơn thật
    pub fn due(&self, line: f64, t: f64) -> Vec<(f64, f64)> {
        let mut due: Vec<(f64, f64)> = self.all.iter().filter(|n| n.falling()).map(|n| (n.left(line, t), n.x)).filter(|n| n.0 > -0.05).collect();
        due.sort_by(|a, b| a.0.total_cmp(&b.0));
        due
    }

    pub fn describe(&self, t: f64) -> String {
        self.all.iter().map(|n| format!(" x{:.0} y{:.0} v{:.0} seen{:.2}", n.x, n.at(t), n.v, t - n.t)).collect()
    }
}

// Nốt rơi nhanh dần: đi được z phần đường thì hết bao nhiêu phần thời gian. Đo trên 45 nốt thật, z = 0,3u + 0,7u², lệch 20 ms
fn spent(z: f64) -> f64 {
    ((0.09 + 2.8 * z.clamp(0.0, 1.0)).sqrt() - 0.3) / 1.4
}

impl Note {
    fn left(&self, line: f64, t: f64) -> f64 {
        let now = spent(self.y / line);
        let whole = (self.t - self.t0) / (now - spent(self.y0 / line)).max(0.01);
        (1.0 - now) * whole - (t - self.t)
    }
    fn at(&self, t: f64) -> f64 {
        self.y + self.v * (t - self.t)
    }
    // vật đứng yên cùng màu không phải nốt
    fn falling(&self) -> bool {
        self.y - self.y0 >= 10.0 && self.v > 20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::Pilot;

    fn draw(f: &mut Frame, x: i32, bottom: i32) {
        let mut fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: u32| {
            for y in y0.max(0)..y1.min(f.h) {
                for x in x0.max(0)..x1.min(f.w) {
                    f.p[(y * f.w + x) as usize] = c;
                }
            }
        };
        let (l, t) = (CX - HALF_TRACK + x - 19, bottom - 66); // hình và màu đo từ ảnh chụp game
        fill(l + 18, l + 38, t, t + 13, 0xd5c5fd);
        fill(l + 18, l + 24, t + 13, t + 48, 0xcacaff);
        fill(l, l + 24, t + 48, t + 66, 0xb4ccfd);
    }

    fn draw_double(f: &mut Frame, x: i32, bottom: i32) {
        draw(f, x - 15, bottom);
        draw(f, x + 29, bottom);
    }

    // Đo trong game: nốt rơi 1,3-1,75 giây, thanh tăng tốc 1400 px/s², trễ 90 ms, 20 ms mỗi khung hình. Dồn từ 2 giây tới 1 giây một nốt; có một vật đứng yên cùng màu
    fn play(accel: f64, reach: f64, fall: f64, late: usize) -> (usize, usize, i32) {
        let (line, step) = (840.0, 1.0 / 50.0);
        let (mut notes, mut p) = (Notes::default(), Pilot::default());
        let (mut bar, mut vb, mut fish, mut goal, w) = (389.0f64, 0.0, 389.0f64, 389.0f64, 233.0);
        let mut seed = 7u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f64 / (1 << 24) as f64
        };
        let mut sent: Vec<(f64, f64)> = vec![];
        let (mut next, mut gap, mut hit, mut total, mut inside) = (1.0, 2.0, 0, 0, 0);
        let mut lag = std::collections::VecDeque::from(vec![false; late]); // số khung hình từ lúc bấm tới lúc thanh đổi hướng
        for i in 0..60 * 50 {
            let t = i as f64 * step;
            if t >= next {
                let from = sent.last().map_or(389.0, |n| n.0);
                sent.push(((from + (rnd() * 2.0 - 1.0) * reach).clamp(60.0, 720.0), t));
                next = t + gap;
                gap = f64::max(1.0, gap - 0.1);
            }
            let y = |born: f64| {
                let u = (t - born) / fall;
                line * (0.3 * u + 0.7 * u * u) // game cho nốt rơi nhanh dần
            };
            while total < sent.len() && y(sent[total].1) >= line {
                let x = sent[total].0;
                if (x - bar).abs() < w / 2.0 {
                    hit += 1;
                } else {
                    let from = total.checked_sub(1).map_or(389.0, |i| sent[i].0);
                    // không kịp dù lái hoàn hảo: từ mép xa của nốt trước, tăng tốc rồi phanh
                    let far = (x - from).abs() - w;
                    println!("  miss {total} t {t:.2} {from:.0}->{x:.0} bar {bar:.0} vb {vb:.0} need {:.2}s", 2.0 * (far.max(0.0) / accel).sqrt());
                }
                total += 1;
            }
            let mut sky = Frame { w: 840, h: 757, p: vec![0x504a55; 840 * 757] };
            draw(&mut sky, 600, 300);
            for (i, n) in sent.iter().enumerate() {
                if y(n.1) < line {
                    [draw, draw_double][i % 2](&mut sky, n.0 as i32, y(n.1) as i32);
                }
            }
            notes.look(&sky, line, t);
            if rnd() < 0.02 {
                goal = 20.0 + rnd() * 738.0;
            }
            fish += ((goal - fish) * 0.05).clamp(-4.0, 4.0);
            lag.push_back(p.hold(fish, &notes.due(line, t), bar, w, t));
            vb += if lag.pop_front().unwrap() { accel } else { -accel } * step;
            bar += vb * step;
            if !(w / 2.0..=778.0 - w / 2.0).contains(&bar) {
                (bar, vb) = (bar.clamp(w / 2.0, 778.0 - w / 2.0), -0.8 * vb); // đâm vào đầu track thì nảy ra, như trong game
            }
            inside += ((fish - bar).abs() < w / 2.0) as i32;
        }
        (hit, total, inside * 100 / 3000)
    }

    #[test]
    fn catches_every_note() {
        let mut bad = false;
        for (accel, reach, fall) in [(1400.0, 400.0, 1.6), (1400.0, 450.0, 1.4), (1300.0, 400.0, 1.5), (1600.0, 500.0, 1.4)] {
            for late in [4, 8] {
                let (hit, total, inside) = play(accel, reach, fall, late); // 8 = game giật
                println!("accel {accel} reach {reach} fall {fall} late {late}: {hit}/{total} fish inside {inside}%");
                bad |= total <= 50 || hit + 1 < total || inside < 25; // nốt hiện ở đầu bên kia lúc thanh đang bám cá có thể xa quá, hết ga cũng không kịp
            }
        }
        assert!(!bad);
    }

    #[test]
    fn still_things_are_not_notes() {
        let mut f = Frame { w: 840, h: 757, p: vec![0x504a55; 840 * 757] };
        draw(&mut f, 600, 300);
        assert_eq!(find(&f).len(), 1);
        let mut n = Notes::default();
        for i in 0..200 {
            n.look(&f, 840.0, i as f64 / 60.0);
        }
        assert!(n.due(840.0, 3.4).is_empty());
    }

    #[test]
    fn knows_when_a_note_lands() {
        let mut n = Notes::default();
        let y = |t: f64| 840.0 * (0.3 * t / 1.6 + 0.7 * (t / 1.6).powi(2));
        for i in 5..25 {
            n.track(vec![(400.0, y(i as f64 * 0.04))], 840.0, i as f64 * 0.04);
        }
        let due = n.due(840.0, 1.0);
        assert!(due.len() == 1 && (due[0].0 - 0.6).abs() < 0.03, "{due:?}");
    }
}
