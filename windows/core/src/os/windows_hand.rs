//! 마우스와 글쇠를 누른다(SendInput). 관리자로 켠 창에는 윈도우가 막아 닿지 않는다.
use super::imp::{size, Physical};
use super::{Act, Button, Key};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

/// 휠 한 칸
const NOTCH: i32 = 120;

pub fn act(acts: &[Act]) {
    if acts.is_empty() {
        return;
    }
    let _physical = Physical::new();
    let all: Vec<INPUT> = acts.iter().flat_map(input).collect();
    // SAFETY: 살아 있는 목록과 그 수, 하나의 크기를 준다. 잠긴 화면이면 하나도 들어가지 않을 뿐이다
    unsafe { SendInput(all.len() as u32, all.as_ptr(), size_of::<INPUT>() as i32) };
}

fn input(act: &Act) -> Vec<INPUT> {
    match *act {
        Act::To(x, y) => vec![to(x, y)],
        Act::Button(b, down) => vec![mouse(0, 0, button(b, down), 0)],
        Act::Wheel(across, down) => {
            let turns = [(down, MOUSEEVENTF_WHEEL, -NOTCH), (across, MOUSEEVENTF_HWHEEL, NOTCH)];
            turns.into_iter().filter(|(n, ..)| *n != 0).map(|(n, flag, notch)| mouse(0, 0, flag, n * notch)).collect()
        }
        Act::Key(key, down) => vec![press(code(key), down)],
        Act::Text(c) => text(c),
        Act::Chord(c, down) => match chord(c) {
            Some(vk) => vec![press(vk, down)],
            None if down => text(c),
            None => vec![],
        },
    }
}

/// 이은 그림의 점을, 모니터 전부를 65536 으로 나눈 자리로. 윈도우가 되돌릴 때 버림을 하므로 올려 둔다.
fn to(x: usize, y: usize) -> INPUT {
    let (width, height) = size();
    let part = |at: usize, all: usize| (at.min(all.saturating_sub(1)) << 16).div_ceil(all.max(1)) as i32;
    mouse(part(x, width), part(y, height), MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, 0)
}

fn mouse(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    let mi = MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

/// 왼손으로 쓰려고 단추를 바꿔 둔 PC 에서는 윈도우가 다시 뒤집으므로 미리 뒤집어 보낸다.
fn button(b: Button, down: bool) -> MOUSE_EVENT_FLAGS {
    // SAFETY: 번호로 값을 묻기만 한다
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (press, lift) = match b {
        Button::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        b if (b == Button::Left) != swapped => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        _ => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
    };
    if down {
        press
    } else {
        lift
    }
}

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let ki = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

fn press(vk: VIRTUAL_KEY, down: bool) -> INPUT {
    // SAFETY: 번호를 다른 번호로 바꿔 받기만 한다
    let scan = unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_VSC_EX) };
    // 화살표처럼 뒤늦게 생긴 글쇠는 앞에 0xE0 이 붙는다. 붙이지 않으면 숫자판의 글쇠가 된다
    let far = if scan >> 8 == 0xe0 || FAR.contains(&vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
    key(vk, scan as u16 & 0xff, far | if down { 0 } else { KEYEVENTF_KEYUP })
}

const FAR: [VIRTUAL_KEY; 11] = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_INSERT, VK_DELETE, VK_LWIN];

/// 글쇠가 아니라 글자로 넣는다. 한/영이 무엇이든, 자판이 어느 나라 것이든 그대로 들어간다.
fn text(c: char) -> Vec<INPUT> {
    let units = c.encode_utf16(&mut [0; 2]).to_vec();
    units.iter().flat_map(|u| [key(0, *u, KEYEVENTF_UNICODE), key(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect()
}

/// 그 글자가 있는 글쇠. 자판에 없으면 None.
fn chord(c: char) -> Option<VIRTUAL_KEY> {
    let unit = u16::try_from(u32::from(c)).ok()?;
    // SAFETY: 글자 하나의 번호를 묻기만 한다
    let found = unsafe { VkKeyScanW(unit) };
    (found != -1).then_some(found as u16 & 0xff)
}

fn code(key: Key) -> VIRTUAL_KEY {
    match key {
        Key::Ctrl => VK_LCONTROL,
        Key::Shift => VK_LSHIFT,
        Key::Alt => VK_LMENU,
        Key::Win => VK_LWIN,
        Key::Enter => VK_RETURN,
        Key::Back => VK_BACK,
        Key::Tab => VK_TAB,
        Key::Esc => VK_ESCAPE,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::Insert => VK_INSERT,
        Key::Delete => VK_DELETE,
        Key::F(n) => VK_F1 + u16::from(n.clamp(1, 12)) - 1,
        Key::Letter(b) => b.into(),
    }
}
