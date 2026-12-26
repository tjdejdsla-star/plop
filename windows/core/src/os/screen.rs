//! 화면을 보고 만지는 것: 그림 잡기, 마우스 모양, 마우스와 글쇠 누르기. 자리는 모두 모니터들을 한 장으로 이은 그림의 점이다.
#[cfg(windows)]
#[path = "windows_hand.rs"]
mod hand;
#[cfg(not(windows))]
#[path = "unix_screen.rs"]
mod imp;
#[cfg(windows)]
#[path = "windows_screen.rs"]
mod imp;
#[cfg(all(test, windows))]
#[path = "windows_stage.rs"]
pub mod stage;

#[cfg(windows)]
pub use hand::act;
pub use imp::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Ctrl,
    Shift,
    Alt,
    Win,
    Enter,
    Back,
    Tab,
    Esc,
    Home,
    End,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Insert,
    Delete,
    /// F1…F12
    F(u8),
    /// 글쇠 자리로 누르는 글자: A…Z, 0…9, 빈칸
    Letter(u8),
}

/// 이 PC 에 할 일 하나.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    To(usize, usize),
    Button(Button, bool),
    /// 옆으로, 아래로 굴리는 칸
    Wheel(i32, i32),
    Key(Key, bool),
    /// 글자 넣기. 한/영이 무엇이든 그대로 들어간다
    Text(char),
    /// Ctrl·Alt 와 함께 누르는 글자
    Chord(char, bool),
}

/// 모니터 하나의 자리.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// 마우스 모양. 점은 화면과 같은 0xAARRGGBB
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor {
    pub width: usize,
    pub height: usize,
    /// 가리키는 점
    pub x: usize,
    pub y: usize,
    pub dots: Vec<u32>,
}

/// 보통 프로그램이 볼 수 없게 화면을 가린 것.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cover {
    /// 잠금 화면
    Lock,
    /// 관리자 허용을 묻는 창
    Admin,
}

/// 그림을 더 잡을 수 없다: 모니터가 바뀌었거나 화면이 가려졌다. 새로 열어야 한다.
#[derive(Debug)]
pub struct Gone;
