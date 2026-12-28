//! 무대: 물건, 창빛, 바닥, 그리고 빛살 하나가 어디에 닿는지.
use super::dice::Dice;
use super::recipe::{Scene, Skin};
use super::shape::V;
use super::trace::Light;
use std::f32::consts::PI;

pub struct Lamp {
    at: V,
    u: V,
    v: V,
    n: V,
    area: f32,
    glow: V,
}
fn lamp(at: V, size: f32, watt: f32) -> Lamp {
    let n = (V(0.0, 0.0, 0.8) - at).unit();
    let u = n.cross(V(0.0, 0.0, 1.0)).unit();
    let area = size * size;
    let g = watt / (PI * area);
    Lamp { at, u: u * size, v: u.cross(n) * size, n, area, glow: V(g, g, g) }
}

pub struct Stage<'a> {
    s: &'a Scene,
    bounds: Vec<(V, V)>,
    pub lamps: Vec<Lamp>,
    pub sky: V,
    floor: bool,
}
#[derive(Clone, Copy)]
pub struct Hit {
    pub t: f32,
    pub part: usize,
    pub face: V,
}
pub const FLOOR: usize = usize::MAX;

impl<'a> Stage<'a> {
    pub fn new(s: &'a Scene, light: Light) -> Stage<'a> {
        let day = light == Light::Day;
        let lamps = if day {
            vec![lamp(V(-4.4, -3.0, 5.6), 2.0, 300.0), lamp(V(5.0, -5.0, 3.5), 4.0, 26.0)]
        } else {
            vec![
                lamp(V(-4.2, -2.2, 6.4), 2.0, 330.0),
                lamp(V(3.6, 4.2, 3.4), 1.6, 210.0),
                lamp(V(-3.8, 4.4, 2.2), 1.4, 90.0),
                lamp(V(-1.5, -7.0, 3.2), 3.5, 70.0),
            ]
        };
        let sky = if day { V(0.56, 0.56, 0.56) } else { V(0.0175, 0.0182, 0.0196) };
        Stage { s, bounds: s.parts.iter().map(|p| p.bounds()).collect(), lamps, sky, floor: day }
    }

    /// 부품을 싼 상자부터 비껴가나. 거의 다 여기서 걸러져 빨라진다
    fn misses(&self, i: usize, o: V, k: V, far: f32) -> bool {
        let b = &self.bounds[i];
        let (x, y) = ((b.0 - o) * k, (b.1 - o) * k);
        let (near, out) = (x.min(y).top(), x.max(y));
        let end = out.0.min(out.1).min(out.2);
        near > end + 1e-3 || end < 0.0 || near > far
    }

    /// 빛살이 처음 닿는 곳
    pub fn first(&self, o: V, d: V, inside: Option<usize>) -> Option<Hit> {
        let mut best = Hit { t: 60.0, part: FLOOR, face: V(0.0, 0.0, 1.0) };
        let mut any = false;
        if self.floor && d.2 < -1e-5 && inside.is_none() {
            let t = -o.2 / d.2;
            if t > 1e-4 {
                best.t = t;
                any = true
            }
        }
        let k = V(1.0 / d.0, 1.0 / d.1, 1.0 / d.2);
        for (i, p) in self.s.parts.iter().enumerate() {
            if self.misses(i, o, k, best.t) {
                continue;
            }
            if let Some(t) = p.hit(o, d, 1e-3, best.t, inside == Some(i)) {
                best = Hit { t, part: i, face: p.face(o + d * t) };
                any = true
            }
        }
        any.then_some(best)
    }
    /// 그쪽이 얼마나 트였나(유리는 조금 가린다)
    pub fn open(&self, o: V, d: V, far: f32) -> f32 {
        let k = V(1.0 / d.0, 1.0 / d.1, 1.0 / d.2);
        let mut pass = 1.0;
        for (i, p) in self.s.parts.iter().enumerate() {
            if self.misses(i, o, k, far) {
                continue;
            }
            if p.hit(o, d, 1e-3, far, false).is_some() {
                if self.s.skins[p.skin] == Skin::Glass {
                    pass *= 0.76
                } else {
                    return 0.0;
                }
            }
        }
        pass
    }
    pub fn skin(&self, part: usize) -> Skin {
        self.s.skins[self.s.parts[part].skin]
    }
    pub fn lamp_seen(&self, o: V, d: V) -> V {
        for l in &self.lamps {
            let c = d.dot(l.n);
            if c <= 0.0 {
                continue;
            }
            let t = (l.at - o).dot(l.n) / c;
            if t <= 0.0 {
                continue;
            }
            let q = o + d * t - l.at;
            if (q.dot(l.u) / l.u.dot(l.u)).abs() < 0.5 && (q.dot(l.v) / l.v.dot(l.v)).abs() < 0.5 {
                return l.glow;
            }
        }
        self.sky
    }
}

/// 겉면 위쪽으로 고르게 흩어지는 방향
pub fn hemi(n: V, (a, b): (f32, f32)) -> V {
    let s = if n.2 >= 0.0 { 1.0 } else { -1.0 };
    let (k, m) = (-1.0 / (s + n.2), n.0 * n.1 * (-1.0 / (s + n.2)));
    let (t, u) = (V(1.0 + s * n.0 * n.0 * k, s * m, -s * n.0), V(m, s + n.1 * n.1 * k, -n.1));
    let (r, f) = (a.sqrt(), 2.0 * PI * b);
    (t * (r * f.cos()) + u * (r * f.sin()) + n * (1.0 - a).max(0.0).sqrt()).unit()
}
/// 창의 한 곳을 골라 본다 → (그쪽, (거리, 들어오는 빛))
pub fn sample(l: &Lamp, p: V, dice: &mut Dice) -> (V, (f32, f32)) {
    let (a, b) = dice.two();
    let w = l.at + l.u * (a - 0.5) + l.v * (b - 0.5) - p;
    let r = w.len();
    let w = w * (1.0 / r);
    (w, (r, (-w.dot(l.n)).max(0.0) * l.area / (r * r) * l.glow.0))
}
pub fn direct(st: &Stage, p: V, n: V, dice: &mut Dice) -> V {
    let i = ((dice.two().0 * st.lamps.len() as f32) as usize).min(st.lamps.len() - 1);
    let (w, s) = sample(&st.lamps[i], p, dice);
    let c = n.dot(w) * s.1;
    if c <= 0.0 {
        return V::default();
    }
    let g = c * st.open(p + n * 2e-3, w, s.0) * st.lamps.len() as f32 / PI;
    V(g, g, g)
}
