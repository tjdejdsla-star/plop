//! 본체가 사람과 AI 에게 하는 말을 이 컴퓨터의 말로. 글은 윈도우의 말로 한 번만 적고 `pc!("이 PC 에")` 로 감싼다.
//! Mac 에서는 지을 때 "이 Mac 에"로 바뀌고 그 밖에서는 적은 그대로다. 문장이 통째로 다른 것은 그 자리에서 cfg 로 나눈다.
#[cfg(target_os = "macos")]
#[path = "../build/mac.rs"]
pub mod mac;

#[cfg(not(target_os = "macos"))]
macro_rules! pc {
    ($said:expr) => {
        $said
    };
}

#[cfg(target_os = "macos")]
macro_rules! pc {
    ($said:expr) => {{
        const SAID: &str = $said;
        const SIZE: usize = $crate::spoken::mac::fill(SAID, &mut []);
        const BYTES: [u8; SIZE] = {
            let mut b = [0; SIZE];
            $crate::spoken::mac::fill(SAID, &mut b);
            b
        };
        const TEXT: &str = match std::str::from_utf8(&BYTES) {
            Ok(s) => s,
            Err(_) => panic!("바꾼 글이 깨졌어요"),
        };
        TEXT
    }};
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn a_text_written_for_a_pc_speaks_of_the_mac() {
        for (said, want) in [
            (pc!("이 PC 에 없어요"), "이 Mac 에 없어요"),
            (pc!("다른 PC 를 연결하는 기능은 윈도우용 plop 에 아직 없어요."), "다른 Mac 을 연결하는 기능은 plop 에 아직 없어요."),
            (pc!("PC 가 꺼져 있어"), "Mac 이 꺼져 있어"),
            (pc!("PC로 보내고 PC 로그인"), "Mac으로 보내고 Mac 로그인"),
            (pc!("윈도우 자격 증명 관리자에 키를"), "Mac 키체인에 키를"),
            (pc!("아직 윈도우에서는 메일을 지켜보지 못해요."), "아직 메일을 지켜보지 못해요."),
            (pc!("RPC 와 PCI"), "RPC 와 PCI"),
            (pc!(""), ""),
        ] {
            assert_eq!(said, want);
        }
    }
}
