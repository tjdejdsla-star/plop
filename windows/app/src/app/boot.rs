//! PC 를 켤 때 함께 켜기. 윈도우의 시작 프로그램 목록(설정 > 앱 > 시작 프로그램)에 이름을 올린다.
use super::keys;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 사람이 작업 관리자에서 끈 것은 여기에 적힌다. 첫 바이트가 홀수면 꺼 둔 것.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "plop";

pub fn on() -> bool {
    keys::text(RUN, NAME).is_some() && keys::bytes(APPROVED, NAME).and_then(|b| b.first().copied()).is_none_or(|b| b % 2 == 0)
}

pub fn set(on: bool) -> bool {
    keys::drop_value(APPROVED, NAME);
    if !on {
        keys::drop_value(RUN, NAME);
        return true;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    keys::set_text(RUN, NAME, &format!("\"{}\" --tray", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_on_and_off() {
        let was = on();
        assert!(set(true) && on());
        assert!(set(false) && !on());
        set(was);
    }
}
