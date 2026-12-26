//! 조립법 읽기. AI 가 적은 것이라 틀린 데가 있어도 멈추지 않는다: 모르는 부품은 빼고, 넘치는 값은 줄이고,
//! 크기와 자리는 물건 전체를 보고 다시 맞추고, 색은 그림체에 맞게 가라앉힌다.
use super::shape::{Kind, Part, Rot, V};
use serde_json::Value;

pub const MOST: usize = 220;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skin {
    Solid { color: V, rough: f32 },
    Glass,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub parts: Vec<Part>,
    pub skins: Vec<Skin>,
    pub up: f32,
    pub look: V,
    pub away: f32,
}

fn lin(c: u8) -> f32 {
    let x = c as f32 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn paint(h: u32) -> V {
    V(lin((h >> 16) as u8), lin((h >> 8) as u8), lin(h as u8))
}

/// 이름난 색과 직접 적은 색. 직접 적은 색은 채도와 밝기를 눌러 흙과 나무, 벽돌 같은 빛깔 안에 둔다
fn color(s: &str) -> (Skin, bool) {
    let solid = |h, rough| Skin::Solid { color: paint(h), rough };
    match s {
        "white" => (solid(0xF2F1EF, 0.46), false),
        "gray" => (solid(0xC9C8C5, 0.5), false),
        "ink" | "black" => (solid(0x1B1B1C, 0.38), false),
        "glass" => (Skin::Glass, false),
        "brick" => (solid(0xB9654A, 0.5), true),
        "wood" => (solid(0xC6A27C, 0.55), true),
        "sage" => (solid(0x7F8F87, 0.5), true),
        "blue" => (solid(0x5F7E96, 0.5), true),
        "sand" => (solid(0xD0AC62, 0.5), true),
        _ => {
            let Some(h) = s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()) else {
                return (solid(0xF2F1EF, 0.46), false);
            };
            let c = [(h >> 16 & 255) as f32, (h >> 8 & 255) as f32, (h & 255) as f32];
            let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
            let sat = (hi - lo) / hi.max(1.0);
            if sat < 0.08 {
                return (
                    solid(
                        if hi < 90.0 {
                            0x1B1B1C
                        } else if hi < 222.0 {
                            0xC9C8C5
                        } else {
                            0xF2F1EF
                        },
                        0.46,
                    ),
                    false,
                );
            }
            let (top, keep) = (hi.clamp(120.0, 205.0), (0.56 / sat).min(1.0));
            let f = |x: f32| ((1.0 - (1.0 - x / hi) * keep) * top) as u32;
            (solid(f(c[0]) << 16 | f(c[1]) << 8 | f(c[2]), 0.5), true)
        }
    }
}

fn num(v: Option<&Value>) -> Option<f32> {
    v.and_then(|x| x.as_f64().or_else(|| x.as_str()?.trim().parse().ok())).map(|x| x as f32).filter(|x| x.is_finite()).map(|x| x.clamp(-1000.0, 1000.0))
}
fn list(v: Option<&Value>) -> Vec<f32> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| num(Some(x))).collect()).unwrap_or_default()
}
fn trio(v: Option<&Value>, d: V) -> V {
    let a = list(v);
    if a.len() >= 3 {
        V(a[0], a[1], a[2])
    } else {
        num(v).map(|k| V(k, k, k)).unwrap_or(d)
    }
}
fn pairs(v: Option<&Value>) -> Vec<(f32, f32)> {
    v.and_then(Value::as_array).map(|a| a.iter().map(|p| list(Some(p))).filter(|p| p.len() >= 2).map(|p| (p[0], p[1])).take(64).collect()).unwrap_or_default()
}

fn kind(p: &Value) -> Option<(Kind, f32)> {
    let pos = |k: &str| num(p.get(k)).filter(|x| *x > 0.0).map(|x| x.max(0.004));
    let round = num(p.get("round")).map(|x| x.max(0.0));
    Some(match p.get("shape")?.as_str()? {
        "box" => {
            let s = trio(p.get("size"), V::default()).abs() * 0.5;
            if s.0 * s.1 * s.2 <= 0.0 {
                return None;
            }
            let m = s.0.min(s.1).min(s.2);
            (Kind::Box(s.max(V(0.004, 0.004, 0.004))), round.unwrap_or((m * 0.35).min(0.07)))
        }
        "cylinder" | "cone" => {
            let r = pos("r")?;
            let top = num(p.get("top")).map(|x| x.max(0.0));
            let b = top.unwrap_or(if p["shape"] == "cone" { 0.0 } else { r });
            let h = pos("h")? * 0.5;
            (Kind::Cone(r, b, h), round.unwrap_or((h * 0.4).min(r * 0.3).min(0.04)))
        }
        "ball" => {
            let s = if p.get("size").is_some() {
                trio(p.get("size"), V::default()).abs() * 0.5
            } else {
                let r = pos("r")?;
                V(r, r, r)
            };
            if s.0 * s.1 * s.2 <= 0.0 {
                return None;
            }
            (Kind::Ball(s.max(V(0.01, 0.01, 0.01))), 0.0)
        }
        "ring" => (Kind::Ring(pos("r")?, pos("w").unwrap_or(0.05)), 0.0),
        "tube" => {
            let q: Vec<V> = p.get("points")?.as_array()?.iter().map(|q| list(Some(q))).filter(|q| q.len() >= 3).map(|q| V(q[0], q[1], q[2])).take(48).collect();
            if q.len() < 2 {
                return None;
            }
            (Kind::Tube(if p.get("smooth") == Some(&Value::Bool(false)) { q } else { curve(&q) }, pos("w").unwrap_or(0.05)), 0.0)
        }
        "slab" => {
            let q = pairs(p.get("points"));
            if q.len() < 3 {
                return None;
            }
            (Kind::Slab(q, pos("h")? * 0.5), round.unwrap_or(0.03))
        }
        "turned" => {
            let q: Vec<_> = pairs(p.get("points")).into_iter().map(|q| (q.0.max(0.0), q.1)).collect();
            if q.len() < 2 {
                return None;
            }
            let w = pos("wall").map(|w| w * 0.5);
            if w.is_none() && q.len() < 3 {
                return None;
            }
            (Kind::Turn(q, w), 0.0)
        }
        _ => return None,
    })
}

/// 꺾인 점들을 부드러운 곡선으로
fn curve(p: &[V]) -> Vec<V> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let shut = (p[0] - p[p.len() - 1]).len() < 1e-3;
    let n = p.len() as isize;
    let at = |i: isize| if shut { p[i.rem_euclid(n - 1) as usize] } else { p[i.clamp(0, n - 1) as usize] };
    let mut out = vec![p[0]];
    let cut = (64 / (p.len() - 1)).clamp(3, 10);
    for i in 0..n - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 1..=cut {
            let t = k as f32 / cut as f32;
            out.push((b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t) + (b * 3.0 - a - c * 3.0 + d) * (t * t * t)) * 0.5)
        }
    }
    out
}

/// 못 쓸 조립법이면 까닭을 돌려준다. 그때는 미리 만들어 둔 모형을 쓴다
pub fn read(v: &Value) -> Result<Scene, &'static str> {
    let Some(list_) = v.get("parts").and_then(Value::as_array) else { return Err("부품이 없음") };
    let (mut parts, mut skins, mut loud): (Vec<Part>, Vec<Skin>, Vec<Skin>) = Default::default();
    for p in list_.iter().take(MOST) {
        let Some((k, round)) = kind(p) else { continue };
        let (mut skin, bright) = color(p.get("color").and_then(Value::as_str).unwrap_or("white"));
        // 색은 두 가지까지만. 넘으면 회색으로 물러난다
        if bright && !loud.contains(&skin) {
            if loud.len() < 2 {
                loud.push(skin)
            } else {
                skin = color("gray").0
            }
        }
        let s = skins.iter().position(|x| *x == skin).unwrap_or_else(|| {
            skins.push(skin);
            skins.len() - 1
        });
        let (at, rot) = (trio(p.get("at"), V::default()), Rot::deg(trio(p.get("turn"), V::default())));
        let mut spots = vec![(at, rot)];
        let again: Vec<&Value> = match p.get("repeat") {
            Some(Value::Array(a)) => a.iter().take(3).collect(),
            Some(o @ Value::Object(_)) => vec![o],
            _ => vec![],
        };
        for r in again {
            let n = num(r.get("n")).unwrap_or(1.0).clamp(1.0, 48.0) as usize;
            let (step, spin) = (trio(r.get("step"), V::default()), num(r.get("around")).unwrap_or(0.0));
            spots = (0..n)
                .flat_map(|i| {
                    spots
                        .iter()
                        .map(move |(a, t)| {
                            let z = Rot::deg(V(0.0, 0.0, spin * i as f32));
                            (z.out(*a) + step * i as f32, t.then(&z))
                        })
                        .collect::<Vec<_>>()
                })
                .take(MOST)
                .collect();
        }
        for (a, t) in spots {
            if parts.len() < MOST {
                parts.push(Part::new(k.clone(), round, a, t, s))
            }
        }
    }
    if parts.len() < 2 {
        return Err("쓸 수 있는 부품이 너무 적음");
    }
    // 보는 방향으로 돌리고, 바닥에 놓고, 화면에 알맞게 키운다
    let spin = Rot::deg(V(0.0, 0.0, num(v.get("face")).unwrap_or(22.0)));
    for p in &mut parts {
        p.at = spin.out(p.at);
        p.rot = p.rot.then(&spin)
    }
    let all = |parts: &[Part]| {
        parts.iter().map(Part::bounds).fold((V(f32::MAX, f32::MAX, f32::MAX), V(f32::MIN, f32::MIN, f32::MIN)), |a, b| (a.0.min(b.0), a.1.max(b.1)))
    };
    let (a, b) = all(&parts);
    let size = (b - a).top();
    if size.is_nan() || size <= 0.02 {
        return Err("크기가 없음");
    }
    let up = num(v.get("above")).unwrap_or(22.0).clamp(8.0, 55.0);
    let k = 2.6 / size;
    let mid = V((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, a.2);
    let parts: Vec<Part> = parts.into_iter().map(|p| p.grown(k, mid)).collect();
    // 카메라는 물건이 그림의 7할쯤 차게 선다
    let (look, away) = frame(&parts, up);
    Ok(Scene { parts, skins, up, look, away })
}

pub const LENS: f32 = 0.2571; // 70mm 의 화각(반), 탄젠트

fn frame(parts: &[Part], up: f32) -> (V, f32) {
    let pts: Vec<V> = parts.iter().flat_map(Part::corners).collect();
    let e = up.to_radians();
    let (back, high) = (V(0.0, -e.cos(), e.sin()), V(0.0, e.sin(), e.cos()));
    let (mut look, mut away) = (V(0.0, 0.0, 0.9), 9.0f32);
    for _ in 0..12 {
        let eye = look + back * away;
        let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in &pts {
            let q = *p - eye;
            let z = -q.dot(back);
            let s = (q.0 / z, q.dot(high) / z);
            a = (a.0.min(s.0), a.1.min(s.1));
            b = (b.0.max(s.0), b.1.max(s.1))
        }
        look = look + V((a.0 + b.0) * 0.5 * away, 0.0, 0.0) + high * ((a.1 + b.1) * 0.5 * away);
        away *= ((b.0 - a.0).max(b.1 - a.1) / (2.0 * LENS) / 0.74).clamp(0.5, 2.0);
    }
    (look, away)
}

impl Part {
    fn grown(self, k: f32, mid: V) -> Part {
        let two = |p: Vec<(f32, f32)>| p.into_iter().map(|q| (q.0 * k, q.1 * k)).collect::<Vec<_>>();
        let kind = match self.kind {
            Kind::Box(h) => Kind::Box(h * k),
            Kind::Cone(a, b, h) => Kind::Cone(a * k, b * k, h * k),
            Kind::Ball(r) => Kind::Ball(r * k),
            Kind::Ring(r, w) => Kind::Ring(r * k, w * k),
            Kind::Tube(p, w) => Kind::Tube(p.into_iter().map(|q| q * k).collect(), w * k),
            Kind::Slab(p, h) => Kind::Slab(two(p), h * k),
            Kind::Turn(p, None) => {
                let n = p.len() / 2;
                Kind::Turn(two(p).into_iter().take(n).collect(), None)
            }
            Kind::Turn(p, Some(w)) => Kind::Turn(two(p), Some(w * k)),
        };
        Part::new(kind, self.round * k, (self.at - mid) * k, self.rot, self.skin)
    }
}
