//! 빛을 거꾸로 따라가며 그린다. 빛과 그림자는 홈의 물방울과 같다: 왼쪽 위 창에서 들고 오른쪽 아래로 진다.
use super::dice::Dice;
use super::finish::finish;
use super::recipe::{Scene, Skin, LENS};
use super::shape::V;
use super::stage::{direct, hemi, sample, Hit, Stage, FLOOR};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Light {
    Day,
    Night,
}

/// 바탕이 빈 그림. 네 칸(빨강, 초록, 파랑, 비침)씩
pub struct Picture {
    pub size: usize,
    pub rgba: Vec<u8>,
}

const WHITE: V = V(1.0, 1.0, 1.0);
const UP: V = V(0.0, 0.0, 1.0);

/// 화소 하나에 모인 것
#[derive(Clone, Copy, Default)]
pub struct Dot {
    pub light: V,
    /// 물건에 닿은 빛살 수
    pub solid: f32,
    pub paint: V,
    pub face: V,
    pub away: f32,
    /// 바닥에 든 빛과, 물건이 없었다면 들었을 빛
    pub lit: f32,
    pub full: f32,
}

impl Dot {
    /// 처음 닿은 겉면. 뒤에 알갱이를 걷을 때 경계를 알아본다
    fn touch(&mut self, h: &Hit, paint: V) {
        self.face = self.face + h.face;
        self.paint = self.paint + paint;
        self.away += h.t;
    }
}

/// 튀어 다니는 빛살 하나
struct Ray<'a> {
    st: &'a Stage<'a>,
    o: V,
    d: V,
    power: V,
    light: V,
    /// 지나는 중인 유리
    inside: Option<usize>,
    /// 아직 유리만 지났다
    clear: bool,
    /// 튄 수
    deep: u32,
}

impl Ray<'_> {
    /// 끝까지 따라간다.
    fn follow(mut self, dice: &mut Dice, out: &mut Dot) {
        for step in 0..9 {
            let Some(h) = self.st.first(self.o, self.d, self.inside) else {
                if !self.clear {
                    self.light = self.light + self.power * if step > 0 && self.deep == 0 { self.st.lamp_seen(self.o, self.d) } else { self.st.sky }
                }
                break;
            };
            let p = self.o + self.d * h.t;
            if h.part == FLOOR && self.clear {
                return shadow(self.st, V(p.0, p.1, 0.0), dice, out);
            }
            let on = match h.part {
                FLOOR => self.floor(V(p.0, p.1, 0.0), dice),
                part => match self.st.skin(part) {
                    Skin::Glass => self.glass(&h, p, step == 0, dice, out),
                    Skin::Solid { color, rough } => self.solid(&h, p, color, rough, dice, out),
                },
            };
            if !on {
                break;
            }
        }
        if self.clear {
            return;
        }
        out.solid += 1.0;
        let top = self.light.top();
        // 드물게 튀는 밝은 점을 누른다
        out.light = out.light + if top > 6.0 { self.light * (6.0 / top) } else { self.light };
    }

    fn floor(&mut self, p: V, dice: &mut Dice) -> bool {
        if self.deep >= 2 {
            return false;
        }
        let k = V(0.8, 0.8, 0.8);
        self.light = self.light + self.power * k * direct(self.st, p, UP, dice);
        self.power = self.power * k;
        self.d = hemi(UP, dice.two());
        self.o = V(p.0, p.1, 1e-3);
        self.deep += 1;
        true
    }

    fn glass(&mut self, h: &Hit, p: V, first: bool, dice: &mut Dice, out: &mut Dot) -> bool {
        let within = self.inside == Some(h.part);
        let (m, bend) = if within { (-h.face, 1.33) } else { (h.face, 1.0 / 1.33) };
        let c = (-self.d.dot(m)).clamp(0.0, 1.0);
        // 홈의 물방울과 같은 먹빛 테
        if self.clear && first && dice.two().0 < (1.0 - c).powf(4.5) * 0.95 {
            self.light = V(0.16, 0.16, 0.17);
            self.clear = false;
            out.touch(h, WHITE);
            return false;
        }
        let k = 1.0 - bend * bend * (1.0 - c * c);
        let facing = if within { k.max(0.0).sqrt() } else { c };
        let back = if k <= 0.0 { 1.0 } else { 0.02 + 0.98 * (1.0 - facing).powi(5) };
        if dice.two().0 < back {
            self.d = (self.d + m * (2.0 * c)).unit();
            self.o = p + m * 2e-3;
            self.clear &= within;
        } else {
            self.d = (self.d * bend + m * (bend * c - k.sqrt())).unit();
            self.o = p - m * 2e-3;
            self.inside = (!within).then_some(h.part);
        }
        true
    }

    fn solid(&mut self, h: &Hit, p: V, color: V, rough: f32, dice: &mut Dice, out: &mut Dot) -> bool {
        let (n, v, all) = (h.face, -self.d, self.deep == 0);
        if all {
            out.touch(h, color);
        }
        self.clear = false;
        let q = p + n * 2e-3;
        // 얇은 유약. 먹색에서 조금 더 반짝인다
        let coat = if !all {
            0.0
        } else if color.0 < 0.1 {
            0.25
        } else {
            0.15
        };
        let (a, pick, lamps) = (rough * rough, dice.two(), self.st.lamps.len() as f32);
        for (i, l) in self.st.lamps.iter().enumerate() {
            if !all && (pick.0 * lamps) as usize != i {
                continue;
            }
            let (w, s) = sample(l, q, dice);
            let c = n.dot(w) * s.1;
            let open = if c > 0.0 { self.st.open(q, w, s.0) } else { 0.0 };
            if open <= 0.0 {
                continue;
            }
            let gloss = if all { shine(n, v, w, a) + coat * shine(n, v, w, 0.05) } else { 0.0 };
            self.light = self.light + self.power * (color * (0.96 / PI) + WHITE * gloss) * (c * open * if all { 1.0 } else { lamps });
        }
        self.o = q;
        self.inside = None;
        self.deep += 1;
        self.deep <= 2 && self.bounce(n, color, rough, coat, all, pick.1, dice)
    }

    /// 다음으로 튈 쪽: 겉면에 비치거나 고르게 흩어진다.
    #[allow(clippy::too_many_arguments)]
    fn bounce(&mut self, n: V, color: V, rough: f32, coat: f32, first: bool, pick: f32, dice: &mut Dice) -> bool {
        let nv = (-self.d.dot(n)).clamp(0.0, 1.0);
        let f = (0.04 + 0.96 * (1.0 - nv).powi(5)) * (1.0 - rough * 0.75) + coat * 0.05;
        let mirror = if first { (f / (f + color.top())).clamp(0.08, 0.6) } else { 0.0 };
        if pick >= mirror {
            self.power = self.power * color * (0.96 / (1.0 - mirror));
            self.d = hemi(n, dice.two());
            return true;
        }
        let (a, (x, y)) = (rough * rough, dice.two());
        let c = ((1.0 - x) / (1.0 + (a * a - 1.0) * x)).sqrt();
        let g = hemi(n, (1.0 - c * c, y));
        self.d = (self.d - g * (2.0 * self.d.dot(g))).unit();
        self.power = self.power * (f / mirror);
        self.d.dot(n) > 0.0
    }
}

/// 바닥은 그림자만 남긴다: 물건이 없을 때의 빛에 견줘 얼마나 어두운가.
fn shadow(st: &Stage, q: V, dice: &mut Dice, out: &mut Dot) {
    for l in &st.lamps {
        let (w, s) = sample(l, q, dice);
        let c = w.2.max(0.0) * s.1;
        if c > 0.0 {
            out.full += c;
            out.lit += c * st.open(q, w, s.0);
        }
    }
    let sky = st.sky.0 * PI;
    let through = match st.first(q, hemi(UP, dice.two()), None).map(|h| st.skin(h.part)) {
        None => 1.0,
        Some(Skin::Glass) => 0.85,
        Some(Skin::Solid { color, .. }) => color.1 * 0.55,
    };
    out.full += sky;
    out.lit += sky * through;
}

fn shine(n: V, v: V, l: V, a: f32) -> f32 {
    let h = (v + l).unit();
    let (nh, nv, nl, vh) = (n.dot(h).max(0.0), n.dot(v).max(1e-3), n.dot(l).max(0.0), v.dot(h).max(0.0));
    let a2 = a * a;
    let d = a2 / (PI * (nh * nh * (a2 - 1.0) + 1.0).powi(2));
    let g = 0.5 / (nl * (nv * nv * (1.0 - a2) + a2).sqrt() + nv * (nl * nl * (1.0 - a2) + a2).sqrt()).max(1e-6);
    d * g * (0.04 + 0.96 * (1.0 - vh).powi(5))
}

/// 한 장을 그린다. rays 는 화소마다의 빛살 수.
pub fn render(s: &Scene, light: Light, size: usize, rays: u32, threads: usize) -> Picture {
    let size = size.clamp(32, 1600);
    let m = (rays.clamp(1, 4096) as f32).sqrt().round().max(1.0) as u32;
    let (st, e) = (Stage::new(s, light), s.up.to_radians());
    let (back, high) = (V(0.0, -e.cos(), e.sin()), V(0.0, e.sin(), e.cos()));
    let eye = s.look + back * s.away;
    let dot = |x: usize, y: usize| {
        let mut dot = Dot::default();
        let seed = ((x as u32).wrapping_mul(0x1F12_3BB5) ^ (y as u32).wrapping_mul(0x5F35_6495)).wrapping_mul(0x2545_F491);
        for k in 0..m * m {
            let mut dice = Dice { s: k, m, seed, dim: 0 };
            let (a, b) = dice.two();
            let (u, w) = ((x as f32 + a) / size as f32 * 2.0 - 1.0, 1.0 - (y as f32 + b) / size as f32 * 2.0);
            let d = (-back + V(u * LENS, 0.0, 0.0) + high * (w * LENS)).unit();
            Ray { st: &st, o: eye, d, power: WHITE, light: V::default(), inside: None, clear: true, deep: 0 }.follow(&mut dice, &mut dot);
        }
        dot
    };
    let (next, mut dots) = (AtomicUsize::new(0), vec![Dot::default(); size * size]);
    // 줄마다 먼저 집는 손이 그린다
    let rows = || {
        crate::os::behind();
        let mut done = vec![];
        loop {
            let y = next.fetch_add(1, Ordering::Relaxed);
            if y >= size {
                return done;
            }
            done.push((y, (0..size).map(|x| dot(x, y)).collect::<Vec<Dot>>()));
        }
    };
    std::thread::scope(|sc| {
        let hands: Vec<_> = (0..threads.max(1)).map(|_| sc.spawn(rows)).collect();
        for (y, row) in hands.into_iter().flat_map(|h| h.join().unwrap_or_default()) {
            dots[y * size..(y + 1) * size].copy_from_slice(&row);
        }
    });
    finish(&dots, size, (m * m) as f32)
}
