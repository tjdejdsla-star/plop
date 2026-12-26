//! 창이 먼저 그리는 물방울의 그림과 움직임. 홈의 물방울을 찍은 그림(server/web/desktop/drop.css)을 그대로 쓰므로, 화면이 이어받아도 같은 물방울이다.
use serde_json::{json, Value};

const PICTURES: [&[u8]; 2] = [include_bytes!(concat!(env!("OUT_DIR"), "/drop-light.webp")), include_bytes!(concat!(env!("OUT_DIR"), "/drop-dark.webp"))];
/// 그림 속 물방울의 반지름(px)
const DRAWN: f32 = 208.0;
/// 그림이 담는 데까지. 반지름의 몇 배인가. 그림자가 여기서 끝난다
pub const REACH: f32 = 384.0 / DRAWN;

/// 물방울의 가운데와 반지름(px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

impl Seat {
    /// 화면이 알려 준 홈의 물방울 자리. 홈이 아니면 None.
    pub fn read(v: &Value) -> Option<Seat> {
        let n = |k: &str| v[k].as_f64().map(|n| n as f32);
        Some(Seat { x: n("x")?, y: n("y")?, r: n("r").filter(|r| *r >= 1.0)? })
    }

    /// 다음에 켤 때 쓰도록, 창의 크기와 배율이 달라져도 맞는 꼴로 적는다.
    pub fn keep(self, (w, h): (f32, f32), scale: f32) -> Value {
        json!({"aside": (self.x - w / 2.0) / scale, "down": self.y / h.max(1.0), "r": self.r / scale})
    }

    /// 지난번 자리. 처음이면 처음 크기의 창에서 홈의 물방울이 놓이는 자리.
    pub fn kept(v: &Value, (w, h): (f32, f32), scale: f32) -> Seat {
        let n = |k: &str, or: f64| v[k].as_f64().unwrap_or(or) as f32;
        Seat { x: w / 2.0 + n("aside", -126.0) * scale, y: h * n("down", 0.226), r: n("r", 84.0).clamp(20.0, 200.0) * scale }
    }

    pub fn toward(self, to: Seat, k: f32) -> Seat {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Seat { x: mix(self.x, to.x), y: mix(self.y, to.y), r: mix(self.r, to.r) }
    }

    pub fn far(self, to: Seat) -> f32 {
        (self.x - to.x).abs().max((self.y - to.y).abs()).max((self.r - to.r).abs())
    }
}

/// 가로와 세로로 얼마나 늘어나 있나.
pub type Shape = (f32, f32);
pub const ROUND: Shape = (1.0, 1.0);

/// 맺힌 지 t 초 된 모양. 차오른 뒤 말랑하게 가라앉고, 오래 걸리면 이따금 다시 출렁인다.
pub fn shape(t: f32) -> Shape {
    const GROWN: f32 = 0.42;
    const AGAIN: f32 = 2.8;
    if t < GROWN {
        let s = 0.03 + 0.97 * (1.0 - (1.0 - t / GROWN).powi(3));
        return (s, s);
    }
    let (round, since) = (((t - GROWN) / AGAIN) as i32, (t - GROWN) % AGAIN);
    let a = if round == 0 { 0.045 } else { 0.03 } * (-4.2 * since).exp() * (since * 16.0).sin();
    (1.0 - a / 2.0, 1.0 + a)
}

/// 그림 한 장. 점마다 바탕이 비치는 몫과 더해지는 빛.
pub struct Picture {
    dots: Vec<[f32; 2]>,
    side: usize,
    r: f32,
}

impl Picture {
    /// 그 반지름으로 그릴 그림. 크게 줄여 그리면 가는 빛이 깨지므로, 그 앞까지 반씩 줄여 둔다.
    pub fn open(dark: bool, r: f32) -> Option<Picture> {
        let img = image::load_from_memory(PICTURES[dark as usize]).ok()?.into_luma_alpha8();
        let side = img.width() as usize;
        let dots = img.pixels().map(|p| [1.0 - p[1] as f32 / 255.0, p[0] as f32 * p[1] as f32 / 255.0]).collect();
        let mut p = Picture { dots, side, r: DRAWN };
        while p.r >= r * 2.0 {
            p = p.half();
        }
        Some(p)
    }

    fn half(self) -> Picture {
        let side = self.side / 2;
        let mean = |x: usize, y: usize| {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| self.dots[(y * 2 + j) * self.side + x * 2 + i]);
            [0, 1].map(|k| four.iter().map(|d| d[k]).sum::<f32>() / 4.0)
        };
        Picture { dots: (0..side * side).map(|i| mean(i % side, i / side)).collect(), side, r: self.r / 2.0 }
    }

    /// 왼쪽 위가 (left, top) 이고 w x h 인 네모를 바탕 위에 그린다.
    pub fn draw(&self, (left, top, w, h): (i32, i32, usize, usize), at: Seat, (sx, sy): Shape, back: (u8, u8, u8)) -> Vec<u32> {
        let flat = (back.0 as u32) << 16 | (back.1 as u32) << 8 | back.2 as u32;
        let mut out = vec![flat; w * h];
        let find = |n: usize, from: i32, mid: f32, stretch: f32| -> Vec<Option<(usize, f32)>> {
            let place = |i: usize| (i as f32 + 0.5 + from as f32 - mid) / (at.r * stretch).max(0.5) * self.r + self.side as f32 / 2.0 - 0.5;
            (0..n).map(|i| Some(place(i)).filter(|p| *p >= 0.0 && *p < self.side as f32 - 1.0).map(|p| (p as usize, p.fract()))).collect()
        };
        let (cols, rows) = (find(w, left, at.x, sx), find(h, top, at.y, sy));
        for (line, row) in out.chunks_exact_mut(w.max(1)).zip(rows) {
            let Some((j, v)) = row else { continue };
            for (dot, col) in line.iter_mut().zip(&cols) {
                let Some((i, u)) = *col else { continue };
                let k = j * self.side + i;
                let four = [self.dots[k], self.dots[k + 1], self.dots[k + self.side], self.dots[k + self.side + 1]];
                let [keep, light] = [0, 1].map(|n| (four[0][n] * (1.0 - u) + four[1][n] * u) * (1.0 - v) + (four[2][n] * (1.0 - u) + four[3][n] * u) * v);
                let over = |c: u8| (c as f32 * keep + light + 0.5) as u32;
                *dot = over(back.0) << 16 | over(back.1) << 8 | over(back.2);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 네모의 가장자리가 바탕과 같아야 창에 네모난 자국이 남지 않는다.
    #[test]
    fn the_square_around_it_never_shows() {
        for (dark, back) in [(false, 0xF7u8), (true, 0x10)] {
            for r in [69.0f32, 104.0, 208.0] {
                let side = (r * REACH).ceil() as usize * 2;
                let mid = side as f32 / 2.0;
                let dots = Picture::open(dark, r).unwrap().draw((0, 0, side, side), Seat { x: mid, y: mid, r }, ROUND, (back, back, back));
                let flat = back as u32 * 0x10101;
                let edge = |i: usize| [i, side * (side - 1) + i, side * i, side * i + side - 1];
                assert!((0..side).flat_map(edge).all(|i| dots[i] == flat), "{dark} {r}");
                assert!(dots.iter().filter(|d| **d != flat).count() > side * side / 4);
            }
        }
    }

    #[test]
    fn it_grows_and_then_settles_round() {
        assert!(shape(0.0).0 < 0.05);
        assert!((1..200).map(|t| shape(0.42 + t as f32 / 20.0)).all(|(x, y)| (x - 1.0).abs() < 0.03 && (y - 1.0).abs() < 0.05));
        assert!((shape(2.4).1 - 1.0).abs() < 0.002);
    }

    #[test]
    fn the_seat_follows_the_size_and_the_scale() {
        let was = Seat { x: 464.0, y: 176.0, r: 84.0 };
        let kept = was.keep((1180.0, 780.0), 1.0);
        assert!(Seat::kept(&kept, (1180.0, 780.0), 1.0).far(was) < 0.01);
        assert!(Seat::kept(&kept, (2360.0, 1560.0), 2.0).far(Seat { x: 928.0, y: 352.0, r: 168.0 }) < 0.01);
        assert!(Seat::kept(&Value::Null, (1180.0, 780.0), 1.0).far(was) < 1.0);
        assert!(Seat::read(&json!({"x": 1, "y": 2, "r": 0})).is_none() && Seat::read(&Value::Null).is_none());
    }
}
