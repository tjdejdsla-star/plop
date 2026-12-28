//! 부품의 모양. 모서리가 모두 둥글어야 도자기로 보여서, 겉면까지의 거리로 모양을 적는다.
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        V(-self.0, -self.1, -self.2)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl Mul for V {
    type Output = V;
    fn mul(self, o: V) -> V {
        V(self.0 * o.0, self.1 * o.1, self.2 * o.2)
    }
}
impl V {
    pub fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    pub fn cross(self, o: V) -> V {
        V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> V {
        self * (1.0 / self.len().max(1e-12))
    }
    pub fn abs(self) -> V {
        V(self.0.abs(), self.1.abs(), self.2.abs())
    }
    pub fn max(self, o: V) -> V {
        V(self.0.max(o.0), self.1.max(o.1), self.2.max(o.2))
    }
    pub fn min(self, o: V) -> V {
        V(self.0.min(o.0), self.1.min(o.1), self.2.min(o.2))
    }
    pub fn top(self) -> f32 {
        self.0.max(self.1).max(self.2)
    }
}

/// 돌림. 세 줄은 부품이 보는 x, y, z 축이다
#[derive(Clone, Copy, Debug)]
pub struct Rot(pub V, pub V, pub V);
impl Rot {
    pub const NONE: Rot = Rot(V(1.0, 0.0, 0.0), V(0.0, 1.0, 0.0), V(0.0, 0.0, 1.0));
    /// x, y, z 차례로 돌린다(도)
    pub fn deg(a: V) -> Rot {
        let (x, y, z) = (a.0.to_radians(), a.1.to_radians(), a.2.to_radians());
        let turn = |p: V| {
            let p = V(p.0, p.1 * x.cos() - p.2 * x.sin(), p.1 * x.sin() + p.2 * x.cos());
            let p = V(p.0 * y.cos() + p.2 * y.sin(), p.1, -p.0 * y.sin() + p.2 * y.cos());
            V(p.0 * z.cos() - p.1 * z.sin(), p.0 * z.sin() + p.1 * z.cos(), p.2)
        };
        Rot(turn(Rot::NONE.0), turn(Rot::NONE.1), turn(Rot::NONE.2))
    }
    pub fn out(&self, p: V) -> V {
        self.0 * p.0 + self.1 * p.1 + self.2 * p.2
    }
    pub fn home(&self, p: V) -> V {
        V(self.0.dot(p), self.1.dot(p), self.2.dot(p))
    }
    pub fn then(&self, o: &Rot) -> Rot {
        Rot(o.out(self.0), o.out(self.1), o.out(self.2))
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    Box(V),
    /// 아래 반지름, 위 반지름, 높이의 반
    Cone(f32, f32, f32),
    Ball(V),
    Ring(f32, f32),
    /// 이어진 점들을 두께로 두른 줄
    Tube(Vec<V>, f32),
    /// 옆에서 본 모양(x, z)을 y 로 민 것
    Slab(Vec<(f32, f32)>, f32),
    /// 옆모습(반지름, 높이)을 돌려 만든 것. 두께가 있으면 속이 빈 그릇
    Turn(Vec<(f32, f32)>, Option<f32>),
}

#[derive(Clone, Debug)]
pub struct Part {
    pub kind: Kind,
    pub round: f32,
    pub at: V,
    pub rot: Rot,
    pub skin: usize,
    lo: V,
    hi: V,
}

fn near_line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (e, w) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-12)).clamp(0.0, 1.0);
    (w.0 - e.0 * t).hypot(w.1 - e.1 * t)
}
fn in_shape(poly: &[(f32, f32)], p: (f32, f32)) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        d = d.min(near_line(p, a, b));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside
        }
        j = i;
    }
    if inside {
        -d
    } else {
        d
    }
}
fn pushed(flat: f32, z: f32, half: f32) -> f32 {
    let w = (flat, z.abs() - half);
    w.0.max(w.1).min(0.0) + w.0.max(0.0).hypot(w.1.max(0.0))
}

impl Part {
    pub fn new(kind: Kind, round: f32, at: V, rot: Rot, skin: usize) -> Part {
        let edge = |p: &[(f32, f32)]| p.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, q| (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1)));
        let (kind, round, lo, hi) = match kind {
            Kind::Box(h) => {
                let r = round.min(h.0.min(h.1).min(h.2) * 0.98);
                (Kind::Box(h), r, -h, h)
            }
            Kind::Cone(a, b, h) => {
                let r = round.min(h * 0.9).min(a.max(b) * 0.9);
                let m = a.max(b);
                (Kind::Cone(a, b, h), r, V(-m, -m, -h), V(m, m, h))
            }
            Kind::Ball(r) => (Kind::Ball(r), 0.0, -r, r),
            Kind::Ring(r, w) => (Kind::Ring(r, w), 0.0, V(-r - w, -r - w, -w), V(r + w, r + w, w)),
            Kind::Tube(p, w) => {
                let (a, b) = p.iter().fold((p[0], p[0]), |(a, b), q| (a.min(*q), b.max(*q)));
                let k = V(w, w, w);
                (Kind::Tube(p, w), 0.0, a - k, b + k)
            }
            Kind::Slab(p, h) => {
                let e = edge(&p);
                let r = round.min(h * 0.9).min(0.05);
                (Kind::Slab(p, h), r, V(e.0, -h, e.1), V(e.2, h, e.3))
            }
            Kind::Turn(p, w) => {
                let e = edge(&p);
                let g = w.unwrap_or(0.0);
                let m = e.2 + g;
                (Kind::Turn(p, w), if w.is_some() { 0.0 } else { round.min(0.05) }, V(-m, -m, e.1 - g), V(m, m, e.3 + g))
            }
        };
        let kind = match kind {
            // 돌린 모양은 가운데 축을 사이에 두고 맞붙여, 축이 겉면으로 읽히지 않게 한다
            Kind::Turn(mut p, None) => {
                let back: Vec<_> = p.iter().rev().map(|q| (-q.0, q.1)).collect();
                p.extend(back);
                Kind::Turn(p, None)
            }
            k => k,
        };
        Part { kind, round, at, rot, skin, lo, hi }
    }

    /// 부품 자리에서 본 점에서 겉면까지의 거리
    pub fn far(&self, p: V) -> f32 {
        let r = self.round;
        match &self.kind {
            Kind::Box(h) => {
                let q = p.abs() - (*h - V(r, r, r));
                q.max(V::default()).len() + q.top().min(0.0) - r
            }
            Kind::Cone(a, b, h) => {
                let (a, b, h) = ((a - r).max(0.0), (b - r).max(0.0), h - r);
                let q = (p.0.hypot(p.1), p.2);
                let (k1, k2) = ((b, h), (b - a, 2.0 * h));
                let ca = (q.0 - q.0.min(if q.1 < 0.0 { a } else { b }), q.1.abs() - h);
                let t = (((k1.0 - q.0) * k2.0 + (k1.1 - q.1) * k2.1) / (k2.0 * k2.0 + k2.1 * k2.1)).clamp(0.0, 1.0);
                let cb = (q.0 - k1.0 + k2.0 * t, q.1 - k1.1 + k2.1 * t);
                let s = if cb.0 < 0.0 && ca.1 < 0.0 { -1.0 } else { 1.0 };
                s * (ca.0 * ca.0 + ca.1 * ca.1).min(cb.0 * cb.0 + cb.1 * cb.1).sqrt() - r
            }
            Kind::Ball(s) => {
                let k = V(p.0 / s.0, p.1 / s.1, p.2 / s.2);
                let (a, b) = (k.len(), V(k.0 / s.0, k.1 / s.1, k.2 / s.2).len());
                if b < 1e-6 {
                    -s.0.min(s.1).min(s.2)
                } else {
                    a * (a - 1.0) / b
                }
            }
            Kind::Ring(a, w) => (p.0.hypot(p.1) - a).hypot(p.2) - w,
            Kind::Tube(q, w) => {
                q.windows(2).fold(f32::MAX, |d, s| {
                    let (e, k) = (s[1] - s[0], p - s[0]);
                    d.min((k - e * (k.dot(e) / e.dot(e).max(1e-12)).clamp(0.0, 1.0)).len())
                }) - w
            }
            Kind::Slab(q, h) => pushed(in_shape(q, (p.0, p.2)) + r, p.1, h - r) - r,
            Kind::Turn(q, None) => in_shape(q, (p.0.hypot(p.1), p.2)),
            Kind::Turn(q, Some(w)) => {
                let k = (p.0.hypot(p.1), p.2);
                q.windows(2).fold(f32::MAX, |d, s| d.min(near_line(k, s[0], s[1]))) - w
            }
        }
    }

    /// 선이 부품에 닿는 곳. 속에서 나가는 선이면 안쪽 면에 닿는다
    pub fn hit(&self, o: V, d: V, near: f32, best: f32, inside: bool) -> Option<f32> {
        let (o, d) = (self.rot.home(o - self.at), self.rot.home(d));
        let k = V(1.0 / d.0, 1.0 / d.1, 1.0 / d.2);
        let (a, b) = ((self.lo - o) * k, (self.hi - o) * k);
        let (s, e) = (a.min(b), a.max(b));
        let (mut t, end) = (s.top().max(near), e.0.min(e.1).min(e.2).min(best) + 1e-3);
        if t.is_nan() || end.is_nan() || t >= end {
            return None;
        }
        let (sign, keep) = (if inside { -1.0 } else { 1.0 }, if matches!(self.kind, Kind::Ball(_)) { 0.8 } else { 1.0 });
        for _ in 0..110 {
            let r = self.far(o + d * t) * sign;
            if r < 2.5e-4 {
                return (t < best).then_some(t);
            }
            t += r * keep;
            if t > end {
                return None;
            }
        }
        None
    }

    pub fn face(&self, p: V) -> V {
        let q = self.rot.home(p - self.at);
        let e = 6e-4;
        let f = |x, y, z| V(x, y, z) * self.far(q + V(x, y, z) * e);
        self.rot.out((f(1.0, -1.0, -1.0) + f(-1.0, -1.0, 1.0) + f(-1.0, 1.0, -1.0) + f(1.0, 1.0, 1.0)).unit())
    }

    /// 무대에서 차지하는 여덟 귀퉁이
    pub fn corners(&self) -> impl Iterator<Item = V> + '_ {
        (0..8).map(|i| {
            self.at
                + self.rot.out(V(
                    if i & 1 == 0 { self.lo.0 } else { self.hi.0 },
                    if i & 2 == 0 { self.lo.1 } else { self.hi.1 },
                    if i & 4 == 0 { self.lo.2 } else { self.hi.2 },
                ))
        })
    }
    pub fn bounds(&self) -> (V, V) {
        self.corners().fold((V(f32::MAX, f32::MAX, f32::MAX), V(f32::MIN, f32::MIN, f32::MIN)), |(a, b), c| (a.min(c), b.max(c)))
    }
}
