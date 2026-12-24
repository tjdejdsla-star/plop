//! 바뀐 네모를 폰이 아는 꼴로 눌러 담는다.
//!
//! 글자가 있는 자리는 색이 몇 안 되니 색 표로 그대로 담고(흐려지지 않는다), 사진처럼 색이 많은 자리만 JPEG 로 줄인다.
//! JPEG 는 서로 기대지 않아 여러 스레드로 나누고, 이어지는 zlib 줄기는 차례를 지켜 하나씩 담는다.
use super::canvas::{Area, TILE};
use flate2::{Compress, Compression, FlushCompress};
use image::codecs::jpeg::JpegEncoder;
use image::ExtendedColorType::Rgb8;

/// 폰이 바라는 점의 꼴. 네 바이트에 한 색씩 여덟 비트인 것만 받는다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dots {
    pub big_endian: bool,
    /// 세 바이트로 줄여 보내기로 한 꼴(깊이 24)
    pub short: bool,
    /// 빨강, 초록, 파랑의 자리
    pub shifts: [u8; 3],
}

impl Dots {
    pub fn put(&self, dot: u32, out: &mut Vec<u8>) {
        let [_, r, g, b] = dot.to_be_bytes();
        let [rs, gs, bs] = self.shifts;
        let dot = u32::from(r) << rs | u32::from(g) << gs | u32::from(b) << bs;
        out.extend(if self.big_endian { dot.to_be_bytes() } else { dot.to_le_bytes() });
    }
}

/// 담는 방식. 폰이 먼저 적은 것을 쓴다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Raw = 0,
    Zlib = 6,
    Tight = 7,
}

/// 폰의 바람. 보는 중에도 바뀐다.
#[derive(Clone, Copy, Debug)]
pub struct Wish {
    pub dots: Dots,
    pub way: Way,
    /// 사진의 질(0…9). 없으면 사진으로 줄이지 않는다
    pub photo: Option<usize>,
}

const QUALITY: [u8; 10] = [20, 30, 38, 46, 55, 65, 75, 86, 92, 96];
/// 네모 하나의 색이 이보다 많으면 사진으로 본다
const FEW: usize = 128;
/// 색 표에 담을 수 있는 색의 수
const TABLE: usize = 256;
/// 이보다 짧은 것은 누르지 않고 보내기로 정해져 있다
const TINY: usize = 12;
/// 줄기 번호: 색을 다 적은 것, 색 둘, 색 표
const FULL: usize = 0;
const TWO: usize = 1;
const MANY: usize = 2;

/// 담은 것 하나. 이어지는 줄기에 넣어야 하는 것은 아직 누르지 않았다.
enum Part {
    Done(Area, Vec<u8>),
    Squeeze(Area, Vec<u8>, usize, Vec<u8>),
}

pub struct Painter {
    streams: [Compress; 4],
    hands: usize,
}

impl Painter {
    pub fn new() -> Painter {
        let hands = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4));
        Painter { streams: std::array::from_fn(|_| Compress::new(Compression::new(3), true)), hands }
    }

    /// 한 번에 떼어 와 담으면 좋은 묶음 수
    pub fn batch(&self) -> usize {
        self.hands * 4
    }

    /// 네모들을 담아 out 에 잇는다. 담긴 네모의 수를 준다.
    pub fn paint(&mut self, wish: &Wish, strips: &[(Area, Vec<u32>)], out: &mut Vec<u8>) -> usize {
        let parts = match strips.len() {
            0 | 1 => strips.iter().flat_map(|(a, dots)| parts(wish, a, dots)).collect::<Vec<_>>(),
            n => std::thread::scope(|s| {
                let share = |some: &'_ [(Area, Vec<u32>)]| some.iter().flat_map(|(a, dots)| parts(wish, a, dots)).collect::<Vec<_>>();
                let hands: Vec<_> = strips.chunks(n.div_ceil(self.hands)).map(|some| s.spawn(move || share(some))).collect();
                hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
            }),
        };
        for part in &parts {
            match part {
                Part::Done(area, body) => {
                    head(out, area, wish.way as i32);
                    out.extend(body);
                }
                Part::Squeeze(area, before, stream, body) => {
                    head(out, area, wish.way as i32);
                    out.extend(before);
                    self.squeeze(wish.way, *stream, body, out);
                }
            }
        }
        parts.len()
    }

    fn squeeze(&mut self, way: Way, stream: usize, body: &[u8], out: &mut Vec<u8>) {
        if way == Way::Tight && body.len() < TINY {
            out.extend(body);
            return;
        }
        let packed = deflate(&mut self.streams[stream], body);
        match way {
            Way::Tight => length(packed.len(), out),
            _ => out.extend((packed.len() as u32).to_be_bytes()),
        }
        out.extend(packed);
    }
}

/// 줄기를 끊지 않고, 지금까지 넣은 것을 저쪽이 다 풀 수 있게 내보낸다.
fn deflate(stream: &mut Compress, body: &[u8]) -> Vec<u8> {
    let mut packed = Vec::with_capacity(body.len() / 4 + 64);
    let start = stream.total_in();
    loop {
        let done = (stream.total_in() - start) as usize;
        let said = stream.compress_vec(&body[done..], &mut packed, FlushCompress::Sync);
        let all = (stream.total_in() - start) as usize == body.len();
        // 자리가 남았는데 더 나오지 않으면 다 나온 것이다
        if said.is_err() || all && packed.len() < packed.capacity() {
            return packed;
        }
        packed.reserve(packed.capacity().max(1024));
    }
}

/// 네모 앞에 붙는 자리와 방식.
pub fn head(out: &mut Vec<u8>, a: &Area, way: i32) {
    for n in [a.x, a.y, a.width, a.height] {
        out.extend((n as u16).to_be_bytes());
    }
    out.extend(way.to_be_bytes());
}

/// 일곱 비트씩 세 바이트까지 이어지는 길이.
fn length(n: usize, out: &mut Vec<u8>) {
    match n {
        0..0x80 => out.push(n as u8),
        0x80..0x4000 => out.extend([n as u8 | 0x80, (n >> 7) as u8]),
        _ => out.extend([n as u8 | 0x80, (n >> 7) as u8 | 0x80, (n >> 14) as u8]),
    }
}

fn parts(wish: &Wish, area: &Area, dots: &[u32]) -> Vec<Part> {
    if wish.way != Way::Tight {
        let mut body = Vec::with_capacity(dots.len() * 4);
        dots.iter().for_each(|d| wish.dots.put(*d, &mut body));
        return vec![if wish.way == Way::Raw { Part::Done(*area, body) } else { Part::Squeeze(*area, vec![], FULL, body) }];
    }
    let mut out = vec![];
    let mut from = 0;
    let kinds: Vec<Kind> = (0..area.width).step_by(TILE).map(|x| kind(area, dots, x)).collect();
    for run in kinds.chunk_by(|a, b| a == b) {
        let width = (run.len() * TILE).min(area.width - from);
        tight(wish, run[0], &Area { x: area.x + from, width, ..*area }, &column(area.width, dots, from, width), &mut out);
        from += width;
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Flat(u32),
    Few,
    Photo,
}

fn kind(area: &Area, dots: &[u32], x: usize) -> Kind {
    match table(&column(area.width, dots, x, TILE.min(area.width - x)), FEW) {
        Some((colors, _)) if colors.len() == 1 => Kind::Flat(colors[0]),
        Some(_) => Kind::Few,
        None => Kind::Photo,
    }
}

/// 묶음에서 세로로 한 토막.
fn column(across: usize, dots: &[u32], x: usize, width: usize) -> Vec<u32> {
    match width == across {
        true => dots.to_vec(),
        false => dots.chunks_exact(across).flat_map(|row| &row[x..x + width]).copied().collect(),
    }
}

/// 쓰인 색들과, 점마다 그 색의 번호. 색이 most 보다 많으면 None.
fn table(dots: &[u32], most: usize) -> Option<(Vec<u32>, Vec<u8>)> {
    const SLOTS: usize = 1024;
    let (mut slots, mut colors, mut out) = ([u16::MAX; SLOTS], vec![], Vec::with_capacity(dots.len()));
    let mut last = (u32::MAX, 0);
    for &dot in dots {
        if dot != last.0 {
            let mut at = (dot.wrapping_mul(0x9e37_79b1) >> 22) as usize;
            let number = loop {
                match slots[at] {
                    u16::MAX if colors.len() == most => return None,
                    u16::MAX => {
                        slots[at] = colors.len() as u16;
                        colors.push(dot);
                        break slots[at];
                    }
                    n if colors[n as usize] == dot => break n,
                    _ => at = (at + 1) % SLOTS,
                }
            };
            last = (dot, number as u8);
        }
        out.push(last.1);
    }
    Some((colors, out))
}

fn tight(wish: &Wish, kind: Kind, area: &Area, dots: &[u32], out: &mut Vec<Part>) {
    let rgb = |d: &u32| {
        let [_, r, g, b] = d.to_be_bytes();
        [r, g, b]
    };
    match kind {
        Kind::Flat(color) => out.push(Part::Done(*area, [&[0x80][..], &rgb(&color)].concat())),
        Kind::Few => match table(dots, TABLE) {
            Some((colors, numbers)) => out.push(picked(area, &colors, numbers, rgb)),
            // 이어 붙이니 색이 너무 많다. 네모 하나는 늘 표에 들어가므로 반씩 나누면 끝이 난다
            None => {
                let half = (area.width / TILE).div_ceil(2) * TILE;
                for (x, width) in [(0, half), (half, area.width - half)] {
                    tight(wish, kind, &Area { x: area.x + x, width, ..*area }, &column(area.width, dots, x, width), out);
                }
            }
        },
        Kind::Photo => {
            let body: Vec<u8> = dots.iter().flat_map(rgb).collect();
            match wish.photo.and_then(|q| photo(area, &body, QUALITY[q.min(9)])) {
                Some(jpeg) => {
                    let mut all = vec![0x90];
                    length(jpeg.len(), &mut all);
                    all.extend(jpeg);
                    out.push(Part::Done(*area, all));
                }
                None => out.push(Part::Squeeze(*area, vec![(FULL << 4) as u8], FULL, body)),
            }
        }
    }
}

fn photo(area: &Area, rgb: &[u8], quality: u8) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(rgb.len() / 8);
    JpegEncoder::new_with_quality(&mut out, quality).encode(rgb, area.width as u32, area.height as u32, Rgb8).ok()?;
    Some(out)
}

/// 색 표와 번호들. 색이 둘이면 번호는 한 비트씩이고 줄마다 바이트를 새로 시작한다.
fn picked(area: &Area, colors: &[u32], numbers: Vec<u8>, rgb: impl Fn(&u32) -> [u8; 3]) -> Part {
    let stream = if colors.len() == 2 { TWO } else { MANY };
    // 번호 뒤의 0x40 은 거르개를 따로 적는다는 표시이고, 1 은 색 표다
    let mut before = vec![(stream << 4) as u8 | 0x40, 1, (colors.len() - 1) as u8];
    before.extend(colors.iter().flat_map(&rgb));
    let body = match stream {
        TWO => numbers.chunks_exact(area.width).flat_map(|row| row.chunks(8).map(|b| b.iter().enumerate().fold(0, |sum, (i, n)| sum | n << (7 - i)))).collect(),
        _ => numbers,
    };
    Part::Squeeze(*area, before, stream, body)
}
