//! 화면을 잡는 스레드. 누군가 새 그림을 기다릴 때만 잡고, 보는 이가 모두 떠나면 끝난다.
use super::Desk;
use crate::os::screen::{self, Cover, Eye};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 이보다 자주 잡지 않는다. 폰의 화면에 넘치고 PC 만 바빠진다
const PACE: Duration = Duration::from_millis(25);
/// 바뀌는 것이 없을 때 한 번에 기다리는 틈. 그사이 마우스 모양을 다시 본다
const LOOK: Duration = Duration::from_millis(50);
/// 화면이 가려졌는지 다시 보는 틈
const COVERED: Duration = Duration::from_millis(250);
/// 빠른 길이 그림 없이 이만큼 거듭 끊기면 느리지만 확실한 길로 잡는다
const FLAPS: u32 = 3;

#[derive(Default)]
struct Camera {
    eye: Option<Eye>,
    /// 그림을 주지 못하고 끊긴 수
    flaps: u32,
    /// 마지막으로 가려졌는지 본 때와 그때 본 것
    cover: Option<(Instant, Option<Cover>)>,
    /// 지금 그려 둔 안내
    note: Option<(Cover, (usize, usize))>,
}

pub fn run(desk: &Arc<Desk>) {
    let _awake = screen::StayOn::new();
    let mut camera = Camera::default();
    loop {
        {
            let mut stage = desk.stage.lock();
            desk.asked.wait_while(&mut stage, |s| s.watchers > 0 && s.waiting == 0);
            if stage.watchers == 0 {
                stage.canvas.clear();
                stage.running = false;
                return;
            }
        }
        let start = Instant::now();
        camera.step(desk);
        std::thread::sleep(PACE.saturating_sub(start.elapsed()));
    }
}

impl Camera {
    fn step(&mut self, desk: &Desk) {
        if self.cover.is_none_or(|(at, _)| at.elapsed() > COVERED) {
            self.cover = Some((Instant::now(), screen::cover()));
        }
        if let Some((_, Some(cover))) = self.cover {
            self.eye = None;
            self.tell(desk, cover);
            return std::thread::sleep(LOOK);
        }
        self.note = None;
        let Some(eye) = self.eye.take().or_else(|| Eye::open(self.flaps >= FLAPS)) else {
            return std::thread::sleep(COVERED); // 모니터를 바꾸는 사이에는 잡을 것이 없다
        };
        self.eye = self.look(desk, eye);
        if self.eye.is_none() {
            self.cover = None;
        }
    }

    fn look(&mut self, desk: &Desk, mut eye: Eye) -> Option<Eye> {
        let is_new = match eye.wait(LOOK) {
            Ok(is_new) => is_new,
            Err(screen::Gone) => {
                self.flaps += 1;
                return None;
            }
        };
        let cursor = screen::cursor();
        let mut stage = desk.stage.lock();
        let canvas = &mut stage.canvas;
        let before = canvas.turn();
        let (width, height) = eye.size();
        canvas.resize(width, height);
        if is_new {
            self.flaps = 0;
            canvas.draw(|put| eye.show(put));
        }
        if let Some(cursor) = cursor {
            canvas.point(cursor);
        }
        if canvas.turn() != before {
            desk.moved.notify_all();
        }
        Some(eye)
    }

    /// 볼 수 없는 화면 대신, 무엇이 가렸고 어떻게 하면 되는지 적은 그림.
    fn tell(&mut self, desk: &Desk, cover: Cover) {
        let now = desk.stage.lock().canvas.size();
        let size = if now == (0, 0) { screen::size() } else { now };
        if self.note == Some((cover, size)) {
            return;
        }
        let (title, more) = match cover {
            Cover::Lock => ("PC 가 잠겨 있어요", "잠금은 PC 앞에서만 풀 수 있어요. 풀면 화면이 이어서 보여요."),
            Cover::Admin => ("PC 에 관리자 허용 창이 떠 있어요", "이 창은 PC 앞에서만 누를 수 있어요. 닫히면 화면이 이어서 보여요."),
        };
        let note = screen::note(size, &crate::i18n::note(title), &crate::i18n::note(more));
        let mut stage = desk.stage.lock();
        stage.canvas.resize(size.0, size.1);
        stage.canvas.draw(|put| note.chunks_exact(size.0.max(1)).enumerate().for_each(|(y, row)| put(0, y, row)));
        self.note = Some((cover, size));
        desk.moved.notify_all();
    }
}
