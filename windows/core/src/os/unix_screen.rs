//! 리눅스에서 시험할 때 쓰는 가짜 화면: 모니터 둘을 이은 그림에, 누른 것이 보이게 마우스 자리를 네모로 그린다.
use super::{Act, Cover, Cursor, Gone, Place};
use parking_lot::Mutex;
use std::time::Duration;

const PLACES: [Place; 2] = [Place { x: 0, y: 0, width: 1280, height: 800 }, Place { x: 1280, y: 100, width: 640, height: 480 }];
const DOT: usize = 24;

/// 지금까지 시킨 일. 시험이 읽는다
static DONE: Mutex<Vec<Act>> = Mutex::new(vec![]);

pub fn done() -> Vec<Act> {
    DONE.lock().clone()
}

pub fn act(acts: &[Act]) {
    DONE.lock().extend(acts);
}

pub fn displays() -> Vec<Place> {
    PLACES.to_vec()
}

pub fn size() -> (usize, usize) {
    (1920, 800)
}

pub fn cover() -> Option<Cover> {
    None
}

pub fn cursor() -> Option<Cursor> {
    Some(Cursor { width: 9, height: 2, x: 1, y: 0, dots: (0..18).map(|n| if n % 2 == 0 { 0xffff_ffff } else { 0 }).collect() })
}

pub fn note(size: (usize, usize), _title: &str, _more: &str) -> Vec<u32> {
    vec![0x20_2020; size.0 * size.1]
}

pub struct StayOn;

impl StayOn {
    pub fn new() -> StayOn {
        StayOn
    }
}

/// 마지막으로 그린 마우스 자리를 쥔다.
pub struct Eye(Option<(usize, usize)>);

fn pointed() -> (usize, usize) {
    DONE.lock().iter().rev().find_map(|a| if let Act::To(x, y) = a { Some((*x, *y)) } else { None }).unwrap_or((40, 40))
}

impl Eye {
    pub fn open(_plain: bool) -> Option<Eye> {
        Some(Eye(None))
    }

    pub fn size(&self) -> (usize, usize) {
        size()
    }

    pub fn wait(&mut self, wait: Duration) -> Result<bool, Gone> {
        let now = pointed();
        if self.0.replace(now) != Some(now) {
            return Ok(true);
        }
        std::thread::sleep(wait);
        Ok(false)
    }

    pub fn show(&self, put: &mut dyn FnMut(usize, usize, &[u32])) {
        let ((width, height), (px, py)) = (size(), self.0.unwrap_or_default());
        for y in 0..height {
            let row: Vec<u32> = (0..width).map(|x| if x.abs_diff(px) < DOT && y.abs_diff(py) < DOT { 0xe0_3030 } else { ground(x, y) }).collect();
            put(0, y, &row);
        }
    }
}

/// 왼쪽은 종이, 가운데는 글줄, 오른쪽 모니터는 사진 같은 결.
fn ground(x: usize, y: usize) -> u32 {
    match PLACES.iter().position(|p| x >= p.x && x < p.x + p.width && y >= p.y && y < p.y + p.height) {
        Some(0) if x > 200 && y % 20 < 10 && (x * 7 / 5 + y / 20 * 13) % 11 < 6 => 0x20_2428,
        Some(0) => 0xf4_f4f2,
        Some(_) => ((x * y / 97) as u32 & 255) << 16 | ((x + y) as u32 / 5 & 255) << 8 | (y as u32 & 255),
        None => 0,
    }
}
