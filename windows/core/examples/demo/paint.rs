//! 보기 그림을 그리는 붓. 그림 파일을 싣지 않고 코드로 그린다. 자리는 너비를 100 으로 본 값이라 어느 크기로도 같은 그림이 나온다.
//! 글자를 그리는 도구가 없어 화면 그림의 글은 막대로 그리고, 글이 필요한 그림은 charts.rs 가 SVG 로 만든다.
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder};
use image::{ExtendedColorType, ImageEncoder};

pub struct Canvas {
    w: usize,
    h: usize,
    /// 너비 100 이 몇 점인지
    k: f32,
    px: Vec<u8>,
}

fn rgb(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

impl Canvas {
    /// 위에서 아래로 물드는 바탕.
    pub fn new(w: usize, h: usize, top: u32, bottom: u32) -> Canvas {
        let (a, b) = (rgb(top), rgb(bottom));
        let mut px = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            let t = y as f32 / h as f32;
            let c: [u8; 3] = std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * t) as u8);
            px.extend(c.iter().cycle().take(w * 3));
        }
        Canvas { w, h, k: w as f32 / 100.0, px }
    }

    /// 높이(너비를 100 으로 본 값).
    pub fn tall(&self) -> f32 {
        self.h as f32 / self.k
    }

    /// far 가 음수인 곳을 칠한다. 가장자리는 한 점 안에서 부드럽게 섞는다.
    fn fill(&mut self, [x0, y0, x1, y1]: [f32; 4], color: u32, alpha: f32, far: impl Fn(f32, f32) -> f32) {
        let c = rgb(color);
        let cut = |v: f32, most: usize| ((v * self.k).max(0.0) as usize).min(most);
        let (left, right) = (cut(x0 - 1.0, self.w), cut(x1 + 1.0, self.w));
        for y in cut(y0 - 1.0, self.h)..cut(y1 + 1.0, self.h) {
            for x in left..right {
                let d = far((x as f32 + 0.5) / self.k, (y as f32 + 0.5) / self.k) * self.k;
                let a = (0.5 - d).clamp(0.0, 1.0) * alpha;
                if a > 0.0 {
                    let at = (y * self.w + x) * 3;
                    for (p, c) in self.px[at..at + 3].iter_mut().zip(c) {
                        *p = (*p as f32 + (c - *p as f32) * a) as u8;
                    }
                }
            }
        }
    }

    pub fn disc(&mut self, x: f32, y: f32, r: f32, color: u32, alpha: f32) {
        self.fill([x - r, y - r, x + r, y + r], color, alpha, |a, b| (a - x).hypot(b - y) - r);
    }

    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: u32, alpha: f32) {
        self.fill([x - rx, y - ry, x + rx, y + ry], color, alpha, |a, b| (((a - x) / rx).hypot((b - y) / ry) - 1.0) * rx.min(ry));
    }

    /// 모서리가 둥근 네모.
    pub fn card(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), r: f32, color: u32, alpha: f32) {
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        self.fill([x, y, x + w, y + h], color, alpha, |a, b| {
            let (dx, dy) = ((a - cx).abs() - w / 2.0 + r, (b - cy).abs() - h / 2.0 + r);
            dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
        });
    }

    /// 굵기가 있는 선. 끝은 둥글다.
    pub fn line(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), wide: f32, color: u32, alpha: f32) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).max(1e-6);
        let r = wide / 2.0;
        self.fill([x0.min(x1) - r, y0.min(y1) - r, x0.max(x1) + r, y0.max(y1) + r], color, alpha, |a, b| {
            let t = (((a - x0) * dx + (b - y0) * dy) / len).clamp(0.0, 1.0);
            (a - x0 - t * dx).hypot(b - y0 - t * dy) - r
        });
    }

    /// 물결선 아래를 다 칠한다(산, 바다, 언덕). 높이 y, 물결의 크기와 성김과 밀림.
    pub fn below(&mut self, y: f32, high: f32, wide: f32, shift: f32, color: u32, alpha: f32) {
        let tall = self.tall();
        self.fill([0.0, y - high * 1.5, 100.0, tall], color, alpha, |a, b| {
            let t = a / wide + shift;
            y - high * (t.sin() + 0.45 * (t * 2.3 + 1.0).sin()) - b
        });
    }

    pub fn png(&self) -> Vec<u8> {
        let mut out = vec![];
        let _ = PngEncoder::new(&mut out).write_image(&self.px, self.w as u32, self.h as u32, ExtendedColorType::Rgb8);
        out
    }

    pub fn jpeg(&self, quality: u8) -> Vec<u8> {
        let mut out = vec![];
        let _ = JpegEncoder::new_with_quality(&mut out, quality).write_image(&self.px, self.w as u32, self.h as u32, ExtendedColorType::Rgb8);
        out
    }
}

/// 등대가 있는 바다. t 가 0 에서 1 로 가면 해가 지고 물결이 흐른다.
pub fn sea(w: usize, h: usize, t: f32) -> Canvas {
    let mut c = Canvas::new(w, h, if t < 0.5 { 0x9cc9e8 } else { 0x7f8fc4 }, 0xfbd9b4);
    let tall = c.tall();
    let sun = tall * (0.3 + 0.32 * t);
    c.disc(64.0, sun, 12.0, 0xfff1cf, 0.35);
    c.disc(64.0, sun, 7.0, 0xffe2a0, 1.0);
    for (x, y, r) in [(18.0, 0.18, 5.0), (24.0, 0.16, 6.5), (31.0, 0.19, 4.5)] {
        c.oval(x + t * 6.0, tall * y, r * 1.6, r * 0.62, 0xffffff, 0.75);
    }
    c.below(tall * 0.62, 2.2, 15.0, 1.0, 0x6d86a8, 1.0);
    c.below(tall * 0.68, 0.5, 5.0, t * 14.0, 0x3f7fa6, 1.0);
    c.below(tall * 0.78, 0.7, 6.0, 2.0 + t * 20.0, 0x33708f, 1.0);
    c.below(tall * 0.9, 0.9, 8.0, 4.0 + t * 26.0, 0x285d7a, 1.0);
    c.oval(14.0, tall * 0.74, 15.0, 3.4, 0x4b5563, 1.0);
    c.card((11.4, tall * 0.44), (5.2, tall * 0.28), 1.2, 0xf8f5ef, 1.0);
    c.card((11.4, tall * 0.52), (5.2, 2.2), 0.0, 0xd8654f, 1.0);
    c.card((12.2, tall * 0.39), (3.6, 3.6), 1.0, 0x36404d, 1.0);
    c.disc(14.0, tall * 0.39 + 1.8, 1.1, 0xffe9a8, 1.0);
    c
}

/// 단풍 든 산.
pub fn hills(w: usize, h: usize) -> Canvas {
    let mut c = Canvas::new(w, h, 0xbfdcef, 0xfdf0dc);
    let tall = c.tall();
    c.disc(76.0, tall * 0.24, 6.0, 0xffe7ad, 0.9);
    for (y, high, wide, shift, color) in
        [(0.44, 6.0, 13.0, 0.4, 0xa9bccb), (0.54, 5.0, 11.0, 2.0, 0x8aa08f), (0.68, 3.5, 14.0, 4.1, 0xc98a4b), (0.84, 2.0, 18.0, 1.3, 0x9c5b34)]
    {
        c.below(tall * y, high, wide, shift, color, 1.0);
    }
    for (i, color) in [0xd9743a, 0xe5a13c, 0xb5452c, 0xe08a35, 0xc9552f, 0xe7b14d].into_iter().enumerate() {
        let (x, y) = (9.0 + i as f32 * 16.0, tall * (0.8 + 0.04 * (i % 3) as f32));
        c.line((x, y), (x, y + 7.0), 0.9, 0x5a3a26, 1.0);
        c.disc(x, y - 1.5, 4.6, color, 1.0);
        c.disc(x - 2.0, y + 0.6, 3.0, color, 1.0);
    }
    c
}

/// 가게 앞. 줄무늬 차양과 진열창.
pub fn shop(w: usize, h: usize) -> Canvas {
    let mut c = Canvas::new(w, h, 0xe9e3d6, 0xd8cfbf);
    let tall = c.tall();
    c.card((14.0, tall * 0.16), (72.0, tall * 0.74), 2.0, 0xf7f1e6, 1.0);
    c.card((14.0, tall * 0.9), (72.0, tall * 0.1), 0.0, 0xb9ad99, 1.0);
    for i in 0..9 {
        let x = 14.0 + i as f32 * 8.0;
        let color = if i % 2 == 0 { 0xc75b45 } else { 0xfffaf1 };
        c.card((x, tall * 0.3), (8.0, 7.0), 0.0, color, 1.0);
        c.disc(x + 4.0, tall * 0.3 + 7.0, 4.0, color, 1.0);
    }
    c.card((20.0, tall * 0.55), (34.0, tall * 0.27), 1.0, 0x5d4a3c, 1.0);
    c.card((21.4, tall * 0.55 + 1.4), (31.2, tall * 0.27 - 2.8), 0.6, 0xffe9bd, 1.0);
    c.card((61.0, tall * 0.52), (17.0, tall * 0.38), 1.0, 0x5d4a3c, 1.0);
    c.card((63.0, tall * 0.52 + 2.0), (13.0, tall * 0.2), 0.6, 0xcfe3e6, 1.0);
    c.disc(75.4, tall * 0.76, 0.9, 0xe8c36a, 1.0);
    for (x, color) in [(27.0, 0xb9743a), (34.5, 0xd29a57), (42.0, 0xa8622e), (48.0, 0xd9a866)] {
        c.oval(x, tall * 0.77, 3.4, 2.1, color, 1.0);
    }
    c
}

/// 접시 위의 빵. kind 0 식빵, 1 밤 모양 빵, 2 스콘 셋.
pub fn bread(w: usize, h: usize, kind: u32) -> Canvas {
    let (top, bottom, plate) = [(0xf3e7d3, 0xe6d3b7, 0xffffff), (0xdfe8df, 0xc9d8cb, 0xfdfbf6), (0xf1dfdc, 0xe4c9c3, 0xffffff)][kind as usize % 3];
    let mut c = Canvas::new(w, h, top, bottom);
    let y = c.tall() * 0.56;
    c.oval(50.0, y + 13.0, 40.0, 11.0, 0x7a6248, 0.18);
    c.oval(50.0, y + 11.0, 38.0, 10.5, plate, 1.0);
    c.oval(50.0, y + 10.5, 30.0, 7.4, 0xefe8dc, 1.0);
    match kind % 3 {
        0 => {
            c.card((26.0, y - 14.0), (48.0, 25.0), 6.0, 0xa7662f, 1.0);
            c.oval(38.0, y - 13.0, 13.5, 9.0, 0xb97638, 1.0);
            c.oval(62.0, y - 13.0, 13.5, 9.0, 0xb97638, 1.0);
            c.oval(36.0, y - 17.0, 6.0, 2.4, 0xe0ab6c, 0.8);
            c.oval(60.0, y - 17.0, 6.0, 2.4, 0xe0ab6c, 0.8);
        }
        1 => {
            c.oval(50.0, y - 1.0, 24.0, 15.0, 0xb06d33, 1.0);
            c.oval(50.0, y - 6.0, 19.0, 8.5, 0xc98a48, 1.0);
            for i in 0..4 {
                let x = 36.0 + i as f32 * 8.0;
                c.line((x, y - 9.0), (x + 5.0, y - 1.0), 1.4, 0xf4d9a9, 0.95);
            }
        }
        _ => {
            for (x, dy, r) in [(35.0, 4.0, 11.0), (64.0, 4.0, 11.5), (50.0, -5.0, 12.0)] {
                c.oval(x, y + dy, r, r * 0.72, 0xc88f4f, 1.0);
                c.oval(x, y + dy - 2.6, r * 0.86, r * 0.46, 0xe9c58c, 1.0);
                c.disc(x - 3.0, y + dy - 3.0, 1.1, 0x7d2f3a, 1.0);
                c.disc(x + 3.4, y + dy - 1.6, 1.2, 0x7d2f3a, 1.0);
            }
        }
    }
    c
}

/// 소식지 표지 시안 셋. 책 더미와 달, 겹친 동그라미, 창가의 불빛.
pub fn cover(kind: u32, w: usize, h: usize) -> Canvas {
    let mut c = match kind % 3 {
        0 => Canvas::new(w, h, 0x24344f, 0x41587c),
        1 => Canvas::new(w, h, 0xf6efe2, 0xefe0c8),
        _ => Canvas::new(w, h, 0x3b2f3f, 0x5b4350),
    };
    let tall = c.tall();
    let ink = if kind % 3 == 1 { 0x2f3b45 } else { 0xf8efdd };
    c.card((10.0, 9.0), (46.0, 5.4), 1.0, ink, 0.95);
    c.card((10.0, 17.4), (30.0, 2.4), 1.0, ink, 0.6);
    match kind % 3 {
        0 => {
            c.disc(70.0, tall * 0.36, 13.0, 0xf5dfa6, 1.0);
            c.disc(64.5, tall * 0.34, 11.5, 0x33476a, 1.0);
            for (i, (x, wide, color)) in
                [(20.0, 60.0, 0xd8654f), (26.0, 52.0, 0xe9b45c), (22.0, 56.0, 0x7fb0a5), (30.0, 44.0, 0xf4e3c8)].into_iter().enumerate()
            {
                let y = tall * 0.86 - i as f32 * 8.6;
                c.card((x, y), (wide, 7.8), 1.2, color, 1.0);
                c.card((x + 5.0, y + 3.0), (wide * 0.4, 1.6), 0.8, 0xffffff, 0.55);
            }
        }
        1 => {
            for (x, y, r, color) in [(38.0, 0.5, 24.0, 0xd9743a), (62.0, 0.52, 22.0, 0x4f8a86), (50.0, 0.66, 22.0, 0xe9b45c)] {
                c.disc(x, tall * y, r, color, 0.82);
            }
            c.line((50.0, tall * 0.36), (50.0, tall * 0.9), 0.8, 0x2f3b45, 0.8);
        }
        _ => {
            c.card((24.0, tall * 0.28), (52.0, tall * 0.44), 2.0, 0x241c28, 1.0);
            for (x, y) in [(27.0, 0.3), (51.0, 0.3), (27.0, 0.51), (51.0, 0.51)] {
                c.card((x, tall * y), (22.0, tall * 0.19), 1.0, 0xf5c86f, 1.0);
            }
            c.card((18.0, tall * 0.72), (64.0, 3.4), 1.0, 0xd9b48f, 1.0);
            c.card((58.0, tall * 0.72 - 11.0), (5.0, 11.0), 0.6, 0x7fb0a5, 1.0);
            c.card((64.0, tall * 0.72 - 9.0), (4.0, 9.0), 0.6, 0xd8654f, 1.0);
        }
    }
    c
}

/// 폰에서 본 메뉴 화면. 고치기 앞은 사진이 작고 글이 몰려 있고, 뒤는 사진이 크고 단추가 또렷하다.
pub fn phone(after: bool, page: u32) -> Canvas {
    let mut c = Canvas::new(390, 760, 0xffffff, 0xffffff);
    c.card((0.0, 0.0), (100.0, 16.0), 0.0, if page == 0 { 0xc75b45 } else { 0x4f6f64 }, 1.0);
    c.card((6.0, 7.4), (34.0, 4.0), 1.0, 0xffffff, 0.95);
    let (high, rows) = if after { (54.0, 3) } else { (21.0, 8) };
    for i in 0..rows {
        let y = 21.0 + i as f32 * (high + 4.0);
        let tone = [0xb9743a, 0xd29a57, 0x8fae8b, 0xd8a08f][(i + page as usize) % 4];
        if after {
            c.card((5.0, y), (90.0, high), 3.0, 0xf6f3ee, 1.0);
            c.card((5.0, y), (90.0, 33.0), 3.0, tone, 1.0);
            c.oval(50.0, y + 18.0, 21.0, 10.0, 0xf3dcb4, 1.0);
            c.card((9.0, y + 37.5), (40.0, 4.4), 1.2, 0x33302c, 0.92);
            c.card((9.0, y + 44.6), (26.0, 3.2), 1.0, 0x8b857c, 0.9);
            c.card((68.0, y + 38.4), (22.0, 10.4), 3.0, 0xc75b45, 1.0);
            c.card((73.6, y + 42.4), (11.0, 2.6), 1.0, 0xffffff, 1.0);
        } else {
            c.card((4.0, y + high + 1.8), (92.0, 0.4), 0.0, 0xd9d5ce, 1.0);
            c.card((5.0, y + 2.0), (15.0, 15.0), 0.6, tone, 1.0);
            for (n, wide) in [62.0, 48.0, 57.0].into_iter().enumerate() {
                c.card((24.0, y + 3.0 + n as f32 * 5.0), (wide, 2.2), 0.8, 0x4a463f, 0.8);
            }
        }
    }
    c
}

/// 가짜 AI 가 그림을 맡았을 때 내는 것. 씨가 다르면 다른 그림이다.
pub fn poster(seed: u64) -> Vec<u8> {
    match seed % 5 {
        0 => shop(960, 640),
        1 => sea(960, 640, 0.35),
        2 => bread(960, 640, (seed / 5) as u32),
        3 => hills(960, 640),
        _ => cover((seed / 5) as u32, 720, 960),
    }
    .png()
}
