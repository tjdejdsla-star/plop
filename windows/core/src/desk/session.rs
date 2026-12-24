//! 폰 하나와의 이야기(RFB 3.8). 듣는 스레드는 손가락과 글쇠를 바로 옮기고, 말하는 스레드는 폰이 청할 때마다 바뀐 것만 보낸다.
use super::canvas::Area;
use super::hand::Hand;
use super::paint::{self, Dots, Painter, Way, Wish};
use super::pipe::End;
use super::{door, Desk};
use crate::os::screen;
use parking_lot::{Condvar, Mutex};
use std::io::{ErrorKind, Result};
use std::sync::Arc;
use std::time::Duration;

/// 첫 그림을 이만큼 기다린다
const FIRST: Duration = Duration::from_secs(10);
/// 말이 없는 폰은 보고만 있는 것이다. 끊긴 것은 줄이 닫혀서 안다
const LONG: Duration = Duration::from_secs(86400);
/// 한 묶음에 넣는 네모의 수. 넓을수록 잘 눌리고, 좁을수록 고르게 나뉜다
const STRIP: usize = 8;
/// 폰이 한꺼번에 적어 보낼 수 있는 방식의 수. 규약에는 끝이 없어 여기서 정한다
const WAYS: usize = 256;

const RESIZE: i32 = -223;
const LAST: i32 = -224;
const CURSOR: i32 = -239;

/// 폰이 바라는 것. 듣는 쪽이 적고 말하는 쪽이 읽는다.
struct Asks {
    wish: Wish,
    /// 뜻을 아는 특별한 네모: 크기, 마지막, 마우스 모양
    signs: [bool; 3],
    /// 보내 달라는 자리와, 처음부터 다시인지
    ask: Option<(Area, bool)>,
}

struct Session<'a> {
    desk: &'a Desk,
    line: &'a End,
    asks: Mutex<Asks>,
    asked: Condvar,
}

/// 문을 지나 끝날 때까지.
pub fn run(desk: &Arc<Desk>, line: End, name: &str, keeper: &impl door::Keeper) -> Result<()> {
    door::pass(&line, keeper)?;
    let _watcher = desk.watch();
    let mut shared = [0];
    line.fill(&mut shared, door::SOON)?;
    let dots = Dots { big_endian: false, short: true, shifts: [16, 8, 0] };
    let (width, height) = desk.size(FIRST).ok_or(ErrorKind::TimedOut)?;
    let mut hello = vec![];
    hello.extend((width as u16).to_be_bytes());
    hello.extend((height as u16).to_be_bytes());
    hello.extend([32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0]);
    hello.extend((name.len() as u32).to_be_bytes());
    hello.extend(name.as_bytes());
    line.put(&hello)?;
    let asks = Mutex::new(Asks { wish: Wish { dots, way: Way::Raw, photo: None }, signs: [false; 3], ask: None });
    let session = Session { desk, line: &line, asks, asked: Condvar::new() };
    std::thread::scope(|s| {
        let teller = std::thread::Builder::new().name("plop 화면 보내기".into()).spawn_scoped(s, || {
            let _ = session.tell((width, height)); // 줄이 끊긴 것이라 알릴 곳이 없다
            line.shut();
        });
        let heard = teller.and_then(|_| session.listen());
        line.shut();
        session.asked.notify_all();
        heard
    })
}

impl Session<'_> {
    // ---------------------------------------------------------------- 듣기
    fn listen(&self) -> Result<()> {
        let mut hand = Hand::default();
        let heard = loop {
            if let Err(e) = self.hear(&mut hand) {
                break e;
            }
        };
        screen::act(&hand.release());
        Err(heard)
    }

    fn read<const N: usize>(&self) -> Result<[u8; N]> {
        let mut buf = [0; N];
        self.line.fill(&mut buf, LONG).map(|()| buf)
    }

    fn skip(&self, n: usize) -> Result<()> {
        let mut buf = [0; 1024];
        let mut left = n;
        while left > 0 {
            let now = left.min(buf.len());
            self.line.fill(&mut buf[..now], LONG)?;
            left -= now;
        }
        Ok(())
    }

    fn hear(&self, hand: &mut Hand) -> Result<()> {
        match self.read::<1>()?[0] {
            0 => self.shape(self.read::<19>()?),
            2 => self.ways(),
            3 => {
                let [full, at @ ..] = self.read::<9>()?;
                let two = |i: usize| usize::from(u16::from_be_bytes([at[i], at[i + 1]]));
                let area = Area { x: two(0), y: two(2), width: two(4), height: two(6) };
                let mut asks = self.asks.lock();
                let again = asks.ask.is_some_and(|(_, full)| full);
                asks.ask = Some((area, full == 0 || again));
                self.asked.notify_all();
                Ok(())
            }
            4 => {
                let [down, _, _, sym @ ..] = self.read::<7>()?;
                screen::act(&hand.press(u32::from_be_bytes(sym), down != 0));
                Ok(())
            }
            5 => {
                let [buttons, xh, xl, yh, yl] = self.read::<5>()?;
                screen::act(&hand.point(u16::from_be_bytes([xh, xl]).into(), u16::from_be_bytes([yh, yl]).into(), buttons));
                Ok(())
            }
            // 복사한 글은 글자가 깨지는 옛 꼴이라 쓰지 않는다. 클립보드는 따로 주고받는다(/macview/copy)
            6 => {
                let [_, _, _, size @ ..] = self.read::<7>()?;
                self.skip(i32::from_be_bytes(size).unsigned_abs() as usize)
            }
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }

    fn shape(&self, said: [u8; 19]) -> Result<()> {
        let [_, _, _, bits, depth, big, color, rmh, rm, gmh, gm, bmh, bm, r, g, b, ..] = said;
        let bytes = [rmh, rm, gmh, gm, bmh, bm] == [0, 255, 0, 255, 0, 255] && [r, g, b].iter().all(|s| *s <= 24);
        if bits != 32 || color == 0 || !bytes {
            return Err(ErrorKind::Unsupported.into());
        }
        self.asks.lock().wish.dots = Dots { big_endian: big != 0, short: depth == 24, shifts: [r, g, b] };
        Ok(())
    }

    fn ways(&self) -> Result<()> {
        let [_, high, low] = self.read::<3>()?;
        let count = usize::from(u16::from_be_bytes([high, low]));
        if count > WAYS {
            return Err(ErrorKind::InvalidData.into());
        }
        let all = (0..count).map(|_| self.read::<4>().map(i32::from_be_bytes)).collect::<Result<Vec<_>>>()?;
        let mut asks = self.asks.lock();
        let known = |n: &i32| match n {
            7 if asks.wish.dots.short => Some(Way::Tight),
            6 => Some(Way::Zlib),
            0 => Some(Way::Raw),
            _ => None,
        };
        asks.wish.way = all.iter().find_map(known).unwrap_or(Way::Raw);
        asks.wish.photo = all.iter().find(|n| (-32..=-23).contains(*n)).map(|n| (n + 32) as usize);
        asks.signs = [RESIZE, LAST, CURSOR].map(|s| all.contains(&s));
        Ok(())
    }

    // ---------------------------------------------------------------- 말하기
    /// 폰이 청한 것 하나. 줄이 끊겼으면 오류.
    fn next(&self) -> Result<(Area, bool, Wish, [bool; 3])> {
        let mut asks = self.asks.lock();
        self.asked.wait_while(&mut asks, |a| a.ask.is_none() && !self.line.is_shut());
        let (area, full) = asks.ask.take().ok_or(ErrorKind::BrokenPipe)?;
        Ok((area, full, asks.wish, asks.signs))
    }

    fn tell(&self, mut size: (usize, usize)) -> Result<()> {
        let mut painter = Painter::new();
        let (mut seen, mut pointed) = (0, 0);
        loop {
            let (area, full, wish, [resizes, lasts, points]) = self.next()?;
            if full {
                seen = 0;
            }
            let mut out = vec![];
            let mut count = 0;
            let (turn, cursor, areas) = loop {
                let stage = self.desk.fresh(seen, self.line)?;
                let canvas = &stage.canvas;
                if canvas.size() != size {
                    size = canvas.size();
                    if !resizes {
                        return Err(ErrorKind::Unsupported.into()); // 폰이 새 크기로 다시 잇는다
                    }
                    count = 1;
                    paint::head(&mut out, &Area { x: 0, y: 0, width: size.0, height: size.1 }, RESIZE);
                    break (0, None, vec![]);
                }
                let (cursor, areas) = (canvas.cursor(pointed).filter(|_| points), canvas.changed(seen, &area, STRIP));
                if cursor.is_some() || !areas.is_empty() {
                    break (canvas.turn(), cursor, areas);
                }
                seen = canvas.turn(); // 보지 않는 자리만 바뀌었다
            };
            if let Some(c) = cursor {
                shape(&c, &wish.dots, &mut out);
                (count, pointed) = (1, turn);
            }
            self.send(&mut painter, &wish, &areas, lasts, count, out)?;
            seen = turn;
        }
    }

    /// 묶음마다 떼어 와 담고 바로 내보낸다. 폰은 뒤의 것이 담기는 동안 앞의 것을 그린다.
    fn send(&self, painter: &mut Painter, wish: &Wish, areas: &[Area], lasts: bool, mut count: usize, mut out: Vec<u8>) -> Result<()> {
        let flows = lasts && areas.len() > painter.batch();
        let whole = |count: usize| [&[0, 0][..], &(count as u16).to_be_bytes()].concat();
        if flows {
            self.line.put(&whole(usize::from(u16::MAX)))?;
        }
        for some in areas.chunks(painter.batch()) {
            let strips: Vec<_> = {
                let stage = self.desk.stage.lock();
                some.iter().map(|a| (*a, stage.canvas.cut(a))).collect()
            };
            count += painter.paint(wish, &strips, &mut out);
            if flows {
                self.line.put(&std::mem::take(&mut out))?;
            }
        }
        if flows {
            paint::head(&mut out, &Area { x: 0, y: 0, width: 0, height: 0 }, LAST);
            return self.line.put(&out);
        }
        self.line.put(&[whole(count), out].concat())
    }
}

/// 마우스 모양: 점들과, 보이는 점을 한 비트씩 적은 가리개.
fn shape(c: &screen::Cursor, dots: &Dots, out: &mut Vec<u8>) {
    paint::head(out, &Area { x: c.x, y: c.y, width: c.width, height: c.height }, CURSOR);
    c.dots.iter().for_each(|d| dots.put(d & 0xff_ffff, out));
    for row in c.dots.chunks_exact(c.width.max(1)) {
        out.extend(row.chunks(8).map(|b| b.iter().enumerate().fold(0u8, |sum, (i, d)| sum | u8::from(d >> 24 >= 128) << (7 - i))));
    }
}
