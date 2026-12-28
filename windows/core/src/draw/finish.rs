//! 알갱이를 걷고(모양과 색의 경계는 남긴다) 그림자를 얹어 그림으로 만든다.
use super::shape::V;
use super::trace::{Dot, Picture};

/// 두 칸 옆까지 고르게 섞는 무게
const NEAR: [f32; 3] = [0.375, 0.25, 0.0625];

/// 화소마다 고르게 나눈 것
struct Plate {
    size: usize,
    solid: Vec<f32>,
    face: Vec<V>,
    paint: Vec<V>,
    away: Vec<f32>,
    light: Vec<V>,
    shade: Vec<f32>,
}

impl Plate {
    fn new(dots: &[Dot], size: usize, rays: f32) -> Plate {
        let part = |d: &Dot| if d.solid > 0.0 { 1.0 / d.solid } else { 0.0 };
        let paint: Vec<V> = dots.iter().map(|d| if d.solid > 0.0 { (d.paint * part(d)).max(V(0.02, 0.02, 0.02)) } else { V(1.0, 1.0, 1.0) }).collect();
        let bare = |(d, p): (&Dot, &V)| {
            let c = d.light * part(d);
            V(c.0 / p.0, c.1 / p.1, c.2 / p.2)
        };
        Plate {
            size,
            solid: dots.iter().map(|d| d.solid / rays).collect(),
            face: dots.iter().map(|d| d.face * part(d)).collect(),
            away: dots.iter().map(|d| d.away * part(d)).collect(),
            light: dots.iter().zip(&paint).map(bare).collect(),
            shade: dots.iter().map(|d| if d.full > 0.0 { (1.0 - d.lit / d.full).max(0.0) } else { 0.0 }).collect(),
            paint,
        }
    }

    /// 화소 i 둘레 스물다섯 칸(hop 칸씩 건너)과 그 무게
    fn around(&self, i: usize, hop: isize) -> impl Iterator<Item = (usize, f32)> {
        let size = self.size as isize;
        let (x, y) = (i as isize % size, i as isize / size);
        (0..25).filter_map(move |k: isize| {
            let (a, b) = (k % 5 - 2, k / 5 - 2);
            let (x, y) = (x + a * hop, y + b * hop);
            let inside = (0..size).contains(&x) && (0..size).contains(&y);
            inside.then(|| ((y * size + x) as usize, NEAR[a.unsigned_abs()] * NEAR[b.unsigned_abs()]))
        })
    }

    fn calm_light(&mut self, hop: isize, tight: f32) {
        let was = self.light.clone();
        for i in (0..was.len()).filter(|i| self.solid[*i] > 0.0) {
            let (mut sum, mut all, bright) = (V::default(), 0.0, was[i].top().max(0.2));
            for (j, near) in self.around(i, hop).filter(|(j, _)| self.solid[*j] > 0.0) {
                let light = (was[i] - was[j]).abs().top() / bright / tight;
                let face = (self.face[i] - self.face[j]).len() / 0.16;
                let paint = (self.paint[i] - self.paint[j]).abs().top() / 0.05;
                let away = (self.away[i] - self.away[j]).abs() / (0.05 * hop as f32);
                let w = near * self.solid[j] * (-light * light - face * face - paint * paint - away * away).exp();
                sum = sum + was[j] * w;
                all += w;
            }
            if all > 0.0 {
                self.light[i] = sum * (1.0 / all);
            }
        }
    }

    fn calm_shade(&mut self, hop: isize, dots: &[Dot]) {
        let was = self.shade.clone();
        for i in (0..was.len()).filter(|i| dots[*i].full > 0.0) {
            let (mut sum, mut all) = (0.0, 0.0);
            for (j, near) in self.around(i, hop).filter(|(j, _)| dots[*j].full > 0.0) {
                let w = near * (-((was[i] - was[j]) / 0.05).powi(2)).exp();
                sum += was[j] * w;
                all += w;
            }
            if all > 0.0 {
                self.shade[i] = sum / all;
            }
        }
    }

    fn picture(&self) -> Picture {
        let size = self.size;
        let mut rgba = vec![0u8; size * size * 4];
        for (i, out) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % size, i / size);
            // 그림자가 그림 끝에서 잘려 보이지 않게 가장자리로 갈수록 옅게
            let rim = (x.min(size - 1 - x).min(y).min(size - 1 - y) as f32 / size as f32 / 0.13).min(1.0);
            let a = self.solid[i].min(1.0);
            let shade = (self.shade[i] - 0.012).max(0.0) * rim * rim * (3.0 - 2.0 * rim) * (1.0 - a);
            let whole = a + shade;
            if whole <= 0.002 {
                continue;
            }
            let c = self.light[i] * self.paint[i];
            for (to, v) in out.iter_mut().zip([c.0, c.1, c.2]) {
                *to = (tone(v) * a / whole * 255.0 + 0.5) as u8;
            }
            out[3] = (whole.min(1.0) * 255.0 + 0.5) as u8;
        }
        Picture { size, rgba }
    }
}

/// 빛의 세기를 화면의 밝기로
fn tone(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

pub fn finish(dots: &[Dot], size: usize, rays: f32) -> Picture {
    let mut plate = Plate::new(dots, size, rays);
    for (hop, tight) in [(1, 0.22), (2, 0.12), (4, 0.07)] {
        plate.calm_light(hop, tight);
        plate.calm_shade(hop, dots);
    }
    plate.picture()
}
