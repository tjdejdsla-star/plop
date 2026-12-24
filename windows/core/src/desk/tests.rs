//! 폰 노릇을 하는 작은 손님으로 끝까지 해 본다: 문을 지나고, 그림을 받아 풀고, 누르고, 떠난다.
use super::*;
#[cfg(not(windows))]
use crate::os::screen::{self, Act, Button};
use aws_lc_rs::cipher::{EncryptingKey, UnboundCipherKey, AES_128};
use flate2::{Decompress, FlushDecompress};
use md5::{Digest, Md5};

const WAIT: Duration = Duration::from_secs(5);

pub struct Phone {
    pub line: End,
    pub size: (usize, usize),
    pub dots: Vec<u32>,
    streams: [Decompress; 4],
    pub cursor: Option<(usize, usize)>,
}

impl Phone {
    fn get<const N: usize>(&self) -> [u8; N] {
        let mut buf = [0; N];
        self.line.fill(&mut buf, WAIT).unwrap();
        buf
    }

    fn many(&self, n: usize) -> Vec<u8> {
        let mut buf = vec![0; n];
        self.line.fill(&mut buf, WAIT).unwrap();
        buf
    }

    fn two(&self) -> usize {
        u16::from_be_bytes(self.get()).into()
    }

    fn four(&self) -> i32 {
        i32::from_be_bytes(self.get())
    }

    pub fn picture(line: End, size: (usize, usize), dots: Vec<u32>) -> Phone {
        Phone { line, size, dots, streams: std::array::from_fn(|_| Decompress::new(true)), cursor: None }
    }

    /// 문 앞까지. 잠겨 있으면 까닭.
    fn knock(desk: &Arc<Desk>, password: &str) -> Result<Phone, String> {
        let line = desk.open("시험 PC".into());
        let p = Phone::picture(line, (0, 0), vec![]);
        assert_eq!(&p.get::<12>(), b"RFB 003.008\n");
        p.line.put(b"RFB 003.008\n").unwrap();
        let ways = p.get::<1>()[0];
        if ways == 0 {
            return Err(p.why());
        }
        assert_eq!(p.many(ways.into()), [30], "암호 없이 여는 길은 없다");
        p.line.put(&[30]).unwrap();
        let (generator, size) = (p.get::<2>(), p.two());
        let (_, theirs) = (p.many(size), p.many(size));
        let mine = [7; 40];
        let key = Md5::digest(prime::power(&theirs, &mine));
        let mut letter = [0x55; 128];
        for (at, word) in [(0, "사람"), (64, password)] {
            letter[at..at + word.len()].copy_from_slice(word.as_bytes());
            letter[at + word.len()] = 0;
        }
        EncryptingKey::ecb(UnboundCipherKey::new(&AES_128, &key).unwrap()).unwrap().encrypt(&mut letter).unwrap();
        p.line.put(&[&letter[..], &prime::power(&generator, &mine)].concat()).unwrap();
        if p.four() != 0 {
            return Err(p.why());
        }
        Ok(p)
    }

    fn why(&self) -> String {
        String::from_utf8(self.many(self.four() as usize)).unwrap()
    }

    pub fn enter(desk: &Arc<Desk>, ways: &[i32]) -> Phone {
        let mut p = Phone::knock(desk, &password().unwrap()).unwrap();
        p.line.put(&[1]).unwrap();
        p.resize(p.two(), p.two());
        p.many(16);
        assert_eq!(p.many(p.four() as usize), "시험 PC".as_bytes());
        p.line.put(&[0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0]).unwrap();
        p.line.put(&[&[2, 0][..], &(ways.len() as u16).to_be_bytes(), &ways.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<_>>()].concat()).unwrap();
        p
    }

    fn resize(&mut self, width: usize, height: usize) {
        (self.size, self.dots) = ((width, height), vec![0xdead; width * height]);
    }

    pub fn ask(&self, again: bool) {
        let [wh, wl] = (self.size.0 as u16).to_be_bytes();
        let [hh, hl] = (self.size.1 as u16).to_be_bytes();
        self.line.put(&[3, again.into(), 0, 0, 0, 0, wh, wl, hh, hl]).unwrap();
    }

    /// 소식 하나를 끝까지 받아 그린다. 온 네모의 넓이 합을 준다.
    pub fn draw(&mut self) -> usize {
        assert_eq!(self.get::<2>()[0], 0);
        let mut sum = 0;
        for _ in 0..self.two() {
            let (x, y, w, h) = (self.two(), self.two(), self.two(), self.two());
            match self.four() {
                -224 => break,
                -223 => self.resize(w, h),
                -239 => {
                    self.many(w * h * 4 + w.div_ceil(8) * h);
                    self.cursor = Some((w, h));
                }
                way => {
                    let dots = self.body(way, w, h);
                    dots.chunks(w).enumerate().for_each(|(i, row)| self.dots[(y + i) * self.size.0 + x..][..w].copy_from_slice(row));
                    sum += w * h;
                }
            }
        }
        sum
    }

    fn body(&mut self, way: i32, w: usize, h: usize) -> Vec<u32> {
        let bgr = |b: &[u8]| b.chunks(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], 0])).collect();
        match way {
            0 => bgr(&self.many(w * h * 4)),
            6 => {
                let packed = self.many(self.four() as usize);
                bgr(&self.puff(0, &packed, w * h * 4))
            }
            7 => self.tight(w, h),
            n => panic!("모르는 방식 {n}"),
        }
    }

    fn puff(&mut self, stream: usize, packed: &[u8], size: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(size + 64);
        self.streams[stream].decompress_vec(packed, &mut out, FlushDecompress::Sync).unwrap();
        assert_eq!(out.len(), size);
        out
    }

    fn length(&self) -> usize {
        let mut sum = 0;
        for shift in [0, 7, 14] {
            let b = usize::from(self.get::<1>()[0]);
            sum |= (if shift == 14 { b } else { b & 127 }) << shift;
            if b & 128 == 0 {
                break;
            }
        }
        sum
    }

    fn flat(&mut self, stream: usize, size: usize) -> Vec<u8> {
        if size < 12 {
            return self.many(size);
        }
        let packed = self.many(self.length());
        self.puff(stream, &packed, size)
    }

    fn tight(&mut self, w: usize, h: usize) -> Vec<u32> {
        let rgb = |b: &[u8]| b.chunks(3).map(|b| u32::from_be_bytes([0, b[0], b[1], b[2]])).collect::<Vec<_>>();
        let head = self.get::<1>()[0];
        match head >> 4 {
            8 => vec![rgb(&self.many(3))[0]; w * h],
            9 => {
                let jpeg = self.many(self.length());
                let image = image::load_from_memory(&jpeg).unwrap().to_rgb8();
                assert_eq!(image.dimensions(), (w as u32, h as u32));
                rgb(image.as_raw())
            }
            n if n & 4 == 0 => rgb(&self.flat((n & 3).into(), w * h * 3)),
            n => {
                assert_eq!(self.get::<1>(), [1], "색 표");
                let count = usize::from(self.get::<1>()[0]) + 1;
                let colors = rgb(&self.many(count * 3));
                let line = if count == 2 { w.div_ceil(8) } else { w };
                let body = self.flat((n & 3).into(), line * h);
                let number = |x: usize, y: usize| if count == 2 { body[y * line + x / 8] >> (7 - x % 8) & 1 } else { body[y * line + x] };
                (0..w * h).map(|i| colors[usize::from(number(i % w, i / w))]).collect()
            }
        }
    }

    /// 글자가 있는 왼쪽 모니터는 그대로여야 하고, 사진 같은 오른쪽은 평균해 조금만 달라야 한다.
    #[cfg(not(windows))]
    fn is_like(&self, want: &[u32]) -> bool {
        let photo = |i: &usize| i % self.size.0 >= 1280;
        let (right, left): (Vec<usize>, Vec<usize>) = (0..want.len()).partition(photo);
        let off = |i: &usize| self.dots[*i].to_be_bytes().iter().zip(want[*i].to_be_bytes()).map(|(a, b)| usize::from(a.abs_diff(b))).sum::<usize>();
        left.iter().all(|i| off(i) == 0) && right.iter().map(off).sum::<usize>() / right.len() < 12
    }
}

#[cfg(not(windows))]
fn real() -> Vec<u32> {
    let mut eye = screen::Eye::open(false).unwrap();
    let _ = eye.wait(Duration::ZERO);
    let mut c = Canvas::default();
    c.resize(eye.size().0, eye.size().1);
    c.draw(|put| eye.show(put));
    c.cut(&canvas::Area { x: 0, y: 0, width: eye.size().0, height: eye.size().1 })
}

pub fn desk(name: &str) -> Arc<Desk> {
    crate::temp::data(name);
    turn(true).unwrap();
    Arc::default()
}

/// 가짜 화면에 한 일은 한곳에 쌓이므로, 누르는 시험은 이것 하나다. 진짜 화면은 real 이 한다.
#[cfg(not(windows))]
#[test]
fn a_phone_sees_the_whole_screen_then_only_what_moved_and_its_touches_arrive() {
    let desk = desk("desk-see");
    let mut p = Phone::enter(&desk, &[7, 16, 6, 0, -223, -224, -239, -25, -254]);
    p.ask(false);
    assert_eq!((p.draw(), p.cursor), (1920 * 800, Some((9, 2))));
    assert!(p.is_like(&real()));
    p.ask(true);
    p.line.put(&[5, 1, 1, 0, 0, 200, 5, 0, 1, 0, 0, 200]).unwrap();
    p.line.put(&[4, 1, 0, 0, 0xff, 0xe3, 0, 0]).unwrap();
    p.line.put(&[[4, 1, 0, 0], (0x0100_0000 | '글' as u32).to_be_bytes()].concat()).unwrap();
    let moved = p.draw();
    assert!(moved < 64 * 64 * 12, "바뀐 네모만: {moved}");
    assert!(p.is_like(&real()));
    let acts = screen::done();
    assert_eq!(acts[..3], [Act::To(256, 200), Act::Button(Button::Left, true), Act::To(256, 200)]);
    drop(p);
    let end = Instant::now() + WAIT;
    while desk.stage.lock().running && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    let stage = desk.stage.lock();
    assert_eq!((stage.running, stage.canvas.size()), (false, (0, 0)), "떠나면 잡기를 멈추고 자리도 비운다");
}

#[cfg(not(windows))]
#[test]
fn phones_that_know_less_get_the_same_picture_without_loss() {
    let desk = desk("desk-plain");
    for ways in [&[6, 0][..], &[0], &[7, -224]] {
        let mut p = Phone::enter(&desk, ways);
        p.ask(false);
        assert_eq!(p.draw(), 1920 * 800);
        let red = p.dots.iter().filter(|d| **d == 0xe0_3030).count();
        assert!((1..=47 * 47).contains(&red) && p.dots[1919] == 0 && p.dots[0] != 0xdead, "{ways:?}: {red}");
        assert_eq!(p.cursor, None, "모른다고 한 것은 보내지 않는다");
    }
}

#[cfg(not(windows))]
#[test]
fn a_new_monitor_changes_the_size_and_then_everything_comes_again() {
    let desk = desk("desk-size");
    let mut p = Phone::enter(&desk, &[7, -223, -224]);
    p.ask(false);
    p.draw();
    desk.stage.lock().canvas.resize(100, 70);
    p.ask(true);
    p.draw();
    assert_ne!(p.dots[0], 0, "크기만 먼저 온다");
    p.ask(false);
    assert_eq!(p.draw(), p.size.0 * p.size.1);
}

#[test]
fn a_wrong_password_is_told_and_too_many_shut_the_door() {
    let desk = desk("desk-door");
    let right = password().unwrap();
    assert_eq!(Phone::knock(&desk, "0").err().unwrap(), "wrong name or password");
    assert!(Phone::knock(&desk, &format!("{} {}", &right[..4], &right[4..])).is_ok(), "띄어 적어도 된다");
    for _ in 0..WRONGS {
        assert!(Phone::knock(&desk, "nope").is_err());
    }
    assert!(Phone::knock(&desk, &right).err().unwrap().contains("too many"), "맞는 암호도 잠시 받지 않는다");
    renew().unwrap();
    assert_ne!(password().unwrap(), right);
    turn(false).unwrap();
    assert!(!is_on() && password().is_some());
}
