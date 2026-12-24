//! 폰의 손가락과 글쇠를 이 PC 의 것으로 옮긴다. 폰은 Mac 의 글쇠로 말하므로 ⌘ 를 윈도우에서 하던 뜻으로 바꾼다:
//! ⌘C → Ctrl+C, ⌘Tab → Alt+Tab, ⌘Space → 찾기(Win+S), ⌘Q → Alt+F4, ⌘← → Home. ⌘ 만 눌렀다 떼면 윈도우 단추다.
use crate::os::screen::{Act, Button, Key};

/// 누르고 있는 동안의 ⌘
#[derive(Clone, Copy, Default, PartialEq)]
enum Command {
    #[default]
    Up,
    /// 눌렀지만 무엇과 함께인지 아직 모른다
    Alone,
    /// 무엇과 함께 눌렀다. 대신 누르고 있는 글쇠
    With(Option<Key>),
}

#[derive(Default)]
pub struct Hand {
    command: Command,
    /// 누르고 있는 것과, 뗄 때 할 일
    held: Vec<(u32, Act)>,
    buttons: u8,
}

const BUTTONS: [(u8, Button); 3] = [(1, Button::Left), (2, Button::Middle), (4, Button::Right)];
/// 굴리는 것은 누르는 순간마다 한 칸이다: (자리, 옆으로, 아래로)
const NOTCHES: [(u8, i32, i32); 4] = [(8, 0, -1), (16, 0, 1), (32, -1, 0), (64, 1, 0)];

impl Hand {
    pub fn point(&mut self, x: usize, y: usize, buttons: u8) -> Vec<Act> {
        let mut out = vec![Act::To(x, y)];
        let new = buttons & !self.buttons;
        if new & 7 != 0 {
            self.stand(Key::Ctrl, &mut out);
        }
        let moved = BUTTONS.iter().filter(|(bit, _)| (buttons ^ self.buttons) & bit != 0);
        out.extend(moved.map(|(bit, b)| Act::Button(*b, buttons & bit != 0)));
        out.extend(NOTCHES.iter().filter(|(bit, ..)| new & bit != 0).map(|(_, across, down)| Act::Wheel(*across, *down)));
        self.buttons = buttons;
        out
    }

    pub fn press(&mut self, sym: u32, down: bool) -> Vec<Act> {
        let mut out = vec![];
        match (is_command(sym), down) {
            (true, true) if self.command == Command::Up => self.command = Command::Alone,
            (true, true) => {}
            (true, false) => match std::mem::take(&mut self.command) {
                Command::Alone => out.extend(tap(&[Key::Win])),
                Command::With(Some(key)) => out.push(Act::Key(key, false)),
                Command::With(None) | Command::Up => {}
            },
            (false, true) => self.down(sym, &mut out),
            (false, false) => {
                if let Some(i) = self.held.iter().position(|(s, _)| *s == sym) {
                    out.push(self.held.remove(i).1);
                }
            }
        }
        out
    }

    /// 화면이 닫혔다. 눌린 채 남는 것이 없게 모두 뗀다.
    pub fn release(&mut self) -> Vec<Act> {
        let mut out: Vec<Act> = self.held.drain(..).rev().map(|(_, up)| up).collect();
        if let Command::With(Some(key)) = std::mem::take(&mut self.command) {
            out.push(Act::Key(key, false));
        }
        let left = std::mem::take(&mut self.buttons);
        out.extend(BUTTONS.iter().filter(|(bit, _)| left & bit != 0).map(|(_, b)| Act::Button(*b, false)));
        out
    }

    fn holds(&self, key: Key) -> bool {
        self.held.iter().any(|(_, up)| *up == Act::Key(key, false))
    }

    /// ⌘ 를 누르고 있으면 그 자리를 이 글쇠가 대신한다.
    fn stand(&mut self, key: Key, out: &mut Vec<Act>) {
        if self.command == Command::Up || self.command == Command::With(Some(key)) {
            return;
        }
        if let Command::With(Some(old)) = self.command {
            out.push(Act::Key(old, false));
        }
        self.command = Command::With(Some(key));
        out.push(Act::Key(key, true));
    }

    /// ⌘ 와 함께일 때 따로 정해 둔 것. 정한 것이 없으면 Ctrl 이 대신한다.
    fn with_command(&mut self, sym: u32, out: &mut Vec<Act>) -> bool {
        let instead: &[Key] = match (sym, self.holds(Key::Alt)) {
            (0x20, _) => &[Key::Win, Key::Letter(b'S')],
            (0x71 | 0x51, _) => &[Key::Alt, Key::F(4)],
            (0xff51, false) => &[Key::Home],
            (0xff53, false) => &[Key::End],
            (0xff52, false) => &[Key::Ctrl, Key::Home],
            (0xff54, false) => &[Key::Ctrl, Key::End],
            (0xff1b, true) => {
                // 강제 종료 창(⌘⌥Esc)은 작업 관리자다. 누르고 있던 Alt 는 잠깐 뗀다
                out.push(Act::Key(Key::Alt, false));
                out.extend(tap(&[Key::Ctrl, Key::Shift, Key::Esc]));
                out.push(Act::Key(Key::Alt, true));
                self.command = Command::With(None);
                return true;
            }
            (0xff09, _) => {
                self.stand(Key::Alt, out);
                return false;
            }
            _ => {
                self.stand(Key::Ctrl, out);
                return false;
            }
        };
        if let Command::With(Some(old)) = self.command {
            out.push(Act::Key(old, false));
        }
        self.command = Command::With(None);
        out.extend(tap(instead));
        true
    }

    fn down(&mut self, sym: u32, out: &mut Vec<Act>) {
        let modifier = modifier(sym);
        if modifier.is_none() && self.command != Command::Up && self.with_command(sym, out) {
            return;
        }
        let (down, up) = match (modifier.or_else(|| named(sym)), letter(sym)) {
            (Some(key), _) => (Act::Key(key, true), Act::Key(key, false)),
            (None, Some(c)) => match self.is_chord() {
                true => (Act::Chord(c, true), Act::Chord(c, false)),
                // 숫자와 빈칸은 입력기가 바꾸지 않으므로 진짜 글쇠로 누른다. 재생처럼 글쇠를 듣는 화면이 알아듣는다
                false if (c.is_ascii_digit() || c == ' ') && !self.holds(Key::Shift) => {
                    (Act::Key(Key::Letter(c as u8), true), Act::Key(Key::Letter(c as u8), false))
                }
                false => return out.push(Act::Text(c)),
            },
            (None, None) => return,
        };
        // 누른 채 있으면 폰이 같은 것을 거듭 보낸다. 떼는 것은 한 번이다
        if !self.held.iter().any(|(s, _)| *s == sym) {
            self.held.push((sym, up));
        }
        out.push(down);
    }

    fn is_chord(&self) -> bool {
        matches!(self.command, Command::With(Some(_))) || [Key::Ctrl, Key::Alt].into_iter().any(|k| self.holds(k))
    }
}

/// 함께 눌렀다가 거꾸로 뗀다.
fn tap(keys: &[Key]) -> Vec<Act> {
    keys.iter().map(|k| Act::Key(*k, true)).chain(keys.iter().rev().map(|k| Act::Key(*k, false))).collect()
}

fn is_command(sym: u32) -> bool {
    matches!(sym, 0xffe7 | 0xffe8 | 0xffeb | 0xffec)
}

fn modifier(sym: u32) -> Option<Key> {
    Some(match sym {
        0xffe1 | 0xffe2 => Key::Shift,
        0xffe3 | 0xffe4 => Key::Ctrl,
        0xffe9 | 0xffea => Key::Alt,
        _ => return None,
    })
}

fn named(sym: u32) -> Option<Key> {
    Some(match sym {
        0xff0d | 0xff8d => Key::Enter,
        0xff08 => Key::Back,
        0xff09 => Key::Tab,
        0xff1b => Key::Esc,
        0xff50 => Key::Home,
        0xff51 => Key::Left,
        0xff52 => Key::Up,
        0xff53 => Key::Right,
        0xff54 => Key::Down,
        0xff55 => Key::PageUp,
        0xff56 => Key::PageDown,
        0xff57 => Key::End,
        0xff63 => Key::Insert,
        0xffff => Key::Delete,
        0xffbe..=0xffc9 => Key::F((sym - 0xffbe + 1) as u8),
        _ => return None,
    })
}

/// 글자의 번호. 라틴 글자는 그대로, 나머지는 0x01000000 을 더해 온다.
fn letter(sym: u32) -> Option<char> {
    match sym {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(sym),
        0x0100_0000.. => char::from_u32(sym - 0x0100_0000).filter(|c| !c.is_control()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Act::{Chord, Text};

    fn key(key: Key, down: bool) -> Act {
        Act::Key(key, down)
    }

    /// 꾸밈 글쇠를 누른 채 한 번. 폰의 strike 와 같다.
    fn strike(hand: &mut Hand, mods: &[u32], sym: u32) -> Vec<Act> {
        let all = mods.iter().map(|m| (*m, true)).chain([(sym, true), (sym, false)]).chain(mods.iter().rev().map(|m| (*m, false)));
        all.flat_map(|(s, down)| hand.press(s, down)).collect()
    }

    const COMMAND: u32 = 0xffeb;

    #[test]
    fn korean_goes_in_as_text_and_digits_as_keys() {
        let mut h = Hand::default();
        assert_eq!(strike(&mut h, &[], 0x0100_0000 | '한' as u32), [Text('한')]);
        assert_eq!(strike(&mut h, &[], 'a' as u32), [Text('a')]);
        assert_eq!(strike(&mut h, &[], ' ' as u32), [key(Key::Letter(b' '), true), key(Key::Letter(b' '), false)]);
        assert_eq!(strike(&mut h, &[0xffe1], '!' as u32), [key(Key::Shift, true), Text('!'), key(Key::Shift, false)]);
        assert_eq!(strike(&mut h, &[], 0xff0d), tap(&[Key::Enter]));
        assert_eq!(h.press(0x0100_0007, true), [], "글자가 아닌 것");
    }

    #[test]
    fn command_means_what_it_means_on_windows() {
        let mut h = Hand::default();
        assert_eq!(strike(&mut h, &[COMMAND], 'v' as u32), [key(Key::Ctrl, true), Chord('v', true), Chord('v', false), key(Key::Ctrl, false)]);
        assert_eq!(strike(&mut h, &[COMMAND], 0xff09), [key(Key::Alt, true), key(Key::Tab, true), key(Key::Tab, false), key(Key::Alt, false)]);
        assert_eq!(strike(&mut h, &[COMMAND], ' ' as u32), tap(&[Key::Win, Key::Letter(b'S')]));
        assert_eq!(strike(&mut h, &[COMMAND], 'q' as u32), tap(&[Key::Alt, Key::F(4)]));
        assert_eq!(strike(&mut h, &[COMMAND], 0xff51), tap(&[Key::Home]));
        assert_eq!([h.press(COMMAND, true), h.press(COMMAND, false)].concat(), tap(&[Key::Win]));
        assert_eq!(strike(&mut h, &[0xffe3], 'c' as u32), [key(Key::Ctrl, true), Chord('c', true), Chord('c', false), key(Key::Ctrl, false)]);
        assert_eq!(h.release(), [], "눌린 채 남은 것이 없다");
    }

    #[test]
    fn a_click_a_drag_and_a_scroll() {
        let mut h = Hand::default();
        assert_eq!(h.point(5, 6, 1), [Act::To(5, 6), Act::Button(Button::Left, true)]);
        assert_eq!(h.point(9, 6, 1), [Act::To(9, 6)]);
        assert_eq!(h.point(9, 6, 0), [Act::To(9, 6), Act::Button(Button::Left, false)]);
        assert_eq!(h.point(9, 6, 16), [Act::To(9, 6), Act::Wheel(0, 1)]);
        assert_eq!(h.point(9, 6, 0), [Act::To(9, 6)]);
        h.press(COMMAND, true);
        assert_eq!(h.point(9, 6, 1)[1..], [key(Key::Ctrl, true), Act::Button(Button::Left, true)], "⌘ 누르고 고르기는 Ctrl");
    }

    #[test]
    fn nothing_stays_pressed_when_the_phone_leaves() {
        let mut h = Hand::default();
        for sym in [0xffe1, COMMAND, 'x' as u32, 'x' as u32] {
            h.press(sym, true);
        }
        h.point(1, 1, 5);
        let up = h.release();
        assert_eq!(up, [Chord('x', false), key(Key::Shift, false), key(Key::Ctrl, false), Act::Button(Button::Left, false), Act::Button(Button::Right, false)]);
        assert_eq!(h.release(), []);
    }
}
