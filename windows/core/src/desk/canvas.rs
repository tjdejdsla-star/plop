//! 지금 이 PC 의 화면 한 장. 잡은 쪽이 바뀐 줄을 얹고, 보는 이마다 제가 본 뒤에 바뀐 네모만 떼어 간다.
use crate::os::screen::Cursor;
use std::sync::Arc;

/// 바뀐 것을 세는 네모의 한 변
pub const TILE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Area {
    fn touches(&self, o: &Area) -> bool {
        self.x < o.x + o.width && o.x < self.x + self.width && self.y < o.y + o.height && o.y < self.y + self.height
    }
}

#[derive(Default)]
pub struct Canvas {
    width: usize,
    height: usize,
    dots: Vec<u32>,
    /// 네모마다 마지막으로 바뀐 때(turn)
    tiles: Vec<u64>,
    /// 하나씩 느는 때. 화면을 비워도 되돌아가지 않아야 보던 이가 놓치지 않는다
    turn: u64,
    cursor: Arc<Cursor>,
    pointed: u64,
}

impl Canvas {
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub fn turn(&self) -> u64 {
        self.turn
    }

    /// 그때 뒤로 바뀐 마우스 모양
    pub fn cursor(&self, since: u64) -> Option<Arc<Cursor>> {
        (self.pointed > since).then(|| self.cursor.clone())
    }

    fn across(&self) -> usize {
        self.width.div_ceil(TILE)
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        if (width, height) == (self.width, self.height) {
            return;
        }
        self.turn += 1;
        (self.width, self.height) = (width, height);
        self.dots = vec![0; width * height];
        self.tiles = vec![self.turn; self.across() * height.div_ceil(TILE)];
    }

    pub fn point(&mut self, cursor: Cursor) {
        if *self.cursor != cursor {
            self.turn += 1;
            (self.cursor, self.pointed) = (Arc::new(cursor), self.turn);
        }
    }

    /// 여러 줄을 한꺼번에 얹는다. 정말 달라진 네모만 바뀐 것으로 친다. 하나라도 달라졌으면 true.
    pub fn draw(&mut self, rows: impl FnOnce(&mut dyn FnMut(usize, usize, &[u32]))) -> bool {
        let (next, width, height, across) = (self.turn + 1, self.width, self.height, self.across());
        let mut changed = false;
        rows(&mut |x, y, row| {
            let row = &row[..row.len().min(width.saturating_sub(x))];
            if y >= height || row.is_empty() {
                return;
            }
            let (mut at, end) = (x, x + row.len());
            while at < end {
                let stop = ((at / TILE + 1) * TILE).min(end);
                let (new, old) = (&row[at - x..stop - x], &mut self.dots[y * width + at..y * width + stop]);
                // 맨 위 바이트에는 잡은 길마다 다른 것이 들어 있다
                if new.iter().zip(&*old).fold(0, |sum, (a, b)| sum | (a ^ b)) & 0xff_ffff != 0 {
                    old.copy_from_slice(new);
                    self.tiles[y / TILE * across + at / TILE] = next;
                    changed = true;
                }
                at = stop;
            }
        });
        self.turn += u64::from(changed);
        changed
    }

    /// 그때 뒤로 바뀐 네모들. 옆으로 이어진 것은 most 개까지 하나로 묶는다.
    pub fn changed(&self, since: u64, within: &Area, most: usize) -> Vec<Area> {
        let mut out: Vec<Area> = vec![];
        for (i, _) in self.tiles.iter().enumerate().filter(|(_, t)| **t > since) {
            let (x, y) = (i % self.across() * TILE, i / self.across() * TILE);
            let one = Area { x, y, width: TILE.min(self.width - x), height: TILE.min(self.height - y) };
            if !one.touches(within) {
                continue;
            }
            match out.last_mut().filter(|a| a.y == y && a.x + a.width == x && a.width < most * TILE) {
                Some(a) => a.width += one.width,
                None => out.push(one),
            }
        }
        out
    }

    /// 그 자리의 그림을 0x00RRGGBB 로 떼어 준다. 그사이 화면이 작아졌으면 빈 자리는 검다.
    pub fn cut(&self, a: &Area) -> Vec<u32> {
        let mut out = vec![0; a.width * a.height];
        for (y, to) in out.chunks_exact_mut(a.width).enumerate().take(self.height.saturating_sub(a.y)) {
            let from = &self.dots[(a.y + y) * self.width..][..self.width];
            to.iter_mut().zip(from.iter().skip(a.x)).for_each(|(to, dot)| *to = dot & 0xff_ffff);
        }
        out
    }

    /// 보는 이가 없으면 큰 자리를 돌려준다.
    pub fn clear(&mut self) {
        self.resize(0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(c: &Canvas) -> Area {
        Area { x: 0, y: 0, width: c.size().0, height: c.size().1 }
    }

    #[test]
    fn only_what_really_changed_is_handed_out() {
        let mut c = Canvas::default();
        c.resize(200, 100);
        assert_eq!(c.changed(0, &whole(&c), 8).len(), 2, "처음에는 줄마다 하나로 묶인 전부");
        let seen = c.turn();
        assert!(!c.draw(|put| put(0, 0, &[0; 200])), "같은 그림은 바뀐 것이 아니다");
        assert!(c.draw(|put| put(130, 70, &[7, 0, 0])));
        let new = c.changed(seen, &whole(&c), 8);
        assert_eq!(new, [Area { x: 128, y: 64, width: 64, height: 36 }]);
        assert_eq!((c.cut(&new[0])[6 * 64 + 2], c.changed(c.turn(), &whole(&c), 8)), (7, vec![]));
        assert_eq!(c.changed(seen, &Area { x: 0, y: 0, width: 64, height: 64 }, 8), [], "보지 않는 자리");
        c.draw(|put| put(190, 99, &[0xff00_0001; 50]));
        assert_eq!(c.cut(&Area { x: 199, y: 99, width: 1, height: 1 }), [1], "화면 밖은 버리고 투명도는 뺀다");
    }

    #[test]
    fn a_smaller_screen_does_not_break_a_late_cut() {
        let mut c = Canvas::default();
        c.resize(200, 100);
        let (seen, old) = (c.turn(), whole(&c));
        c.resize(64, 64);
        assert_eq!(c.changed(seen, &whole(&c), 8).len(), 1, "크기가 바뀌면 전부 새것이다");
        assert_eq!(c.cut(&old).len(), 20000);
        c.clear();
        assert_eq!(c.cut(&old), vec![0; 20000]);
    }
}
