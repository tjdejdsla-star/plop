//! 허용이 필요한 동작의 종류와 방식. 이름과 보이는 글은 Mac 판의 표와 같다(화면이 이름으로 부른다).

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Kind {
    ReadWork,
    ReadOut,
    WriteShop,
    WriteWork,
    WriteOut,
    Command,
    /// 읽어 낼 수 없는 명령
    Unclear,
    Web,
    Tools,
    /// 읽기만 하는 연결 도구
    ToolsRead,
    Apps,
    Press,
    Send,
    /// 다른 사람에게 가는 것(메일, 초대, 공유)
    Outbox,
    Install,
    Tweak,
    System,
    /// plop 자신 고치기
    Hub,
    Servers,
    Secret,
    Delete,
    /// Claude, plop, 바깥 연결 끄기: 늘 막는다
    Lifeline,
    /// 키 보관소 열기: 늘 막는다
    Keybox,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Mode {
    Allow,
    Remember,
    Ask,
    Block,
}

impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Mode::Allow => "allow",
            Mode::Remember => "remember",
            Mode::Ask => "ask",
            Mode::Block => "block",
        }
    }
    pub fn from(s: &str) -> Option<Mode> {
        [Mode::Allow, Mode::Remember, Mode::Ask, Mode::Block].into_iter().find(|m| m.id() == s)
    }
}

const NAMES: &[(Kind, &str)] = &[
    (Kind::ReadWork, "read_work"),
    (Kind::ReadOut, "read_out"),
    (Kind::WriteShop, "write_shop"),
    (Kind::WriteWork, "write_work"),
    (Kind::WriteOut, "write_out"),
    (Kind::Command, "command"),
    (Kind::Unclear, "unclear"),
    (Kind::Web, "web"),
    (Kind::Tools, "tools"),
    (Kind::ToolsRead, "tools_read"),
    (Kind::Apps, "apps"),
    (Kind::Press, "press"),
    (Kind::Send, "send"),
    (Kind::Outbox, "outbox"),
    (Kind::Install, "install"),
    (Kind::Tweak, "tweak"),
    (Kind::System, "system"),
    (Kind::Hub, "hub"),
    (Kind::Servers, "servers"),
    (Kind::Secret, "secret"),
    (Kind::Delete, "delete"),
    (Kind::Lifeline, "lifeline"),
    (Kind::Keybox, "keybox"),
];

/// 화면에서 고를 수 있는 종류 하나.
pub struct Cat {
    pub kind: Kind,
    pub label: &'static str,
    pub desc: &'static str,
    pub default: Mode,
    pub modes: &'static [Mode],
}

/// 한 번에 고르는 묶음. modes 는 CATS 와 같은 차례다.
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub warn: &'static str,
    pub modes: &'static [Mode],
}

const ALL: &[Mode] = &[Mode::Allow, Mode::Remember, Mode::Ask, Mode::Block];

pub const CATS: &[Cat] = &[
    Cat { kind: Kind::ReadOut, label: "작업 폴더 밖 읽기", desc: "작업 폴더 밖의 파일을 읽거나 목록을 봐요. 아무것도 바꾸지 않아요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::WriteShop, label: "작업실 안에서 만들고 고치기", desc: "AI 작업실 폴더 안에서 파일을 만들고 옮겨요.", default: Mode::Allow, modes: &[Mode::Allow, Mode::Remember, Mode::Ask] },
    Cat { kind: Kind::WriteWork, label: "작업 폴더의 파일 고치기", desc: "작업실 밖, 작업 폴더 안의 파일을 고치거나 새로 써요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::WriteOut, label: "작업 폴더 밖 파일 고치기", desc: "작업 폴더 밖의 파일을 고치거나 새로 써요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::Command, label: "프로그램 실행", desc: "스크립트나 시험을 돌리는 것처럼 위 어디에도 들지 않는 명령이에요. 프로그램마다 따로 기억해요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::Web, label: "인터넷에서 찾고 읽기", desc: "검색하고 웹 페이지를 읽어요. 보내지는 않아요.", default: Mode::Allow, modes: ALL },
    Cat { kind: Kind::Tools, label: "연결된 도구 쓰기", desc: "Gemini, 캘린더처럼 따로 연결해 둔 도구를 써요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::Apps, label: pc!("PC 화면과 앱 다루기"), desc: "브라우저를 움직이거나 앱을 열고 화면을 찍어요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::Press, label: "화면 누르기와 글자 넣기", desc: pc!("AI 가 PC 화면이나 브라우저를 직접 누르거나 글자를 넣어요. Basic 에서는 매번 묻고, Auto 는 검토 AI 가 정하고, Super 는 묻지 않아요."), default: Mode::Ask, modes: &[Mode::Ask, Mode::Block] },
    Cat { kind: Kind::Send, label: "바깥으로 보내기", desc: "git push, 메일, 올리기처럼 되돌리기 어려운 일이에요. 보내는 곳마다 따로 기억해요.", default: Mode::Remember, modes: ALL },
    Cat { kind: Kind::Install, label: "프로그램 설치", desc: "새 프로그램이나 꾸러미를 내려받아 설치해요.", default: Mode::Ask, modes: ALL },
    Cat { kind: Kind::Tweak, label: pc!("프로그램 끄기와 PC 설정 값 바꾸기"), desc: pc!("번호로 프로그램을 끄거나, PC 설정 값(defaults)을 바꾸거나, 늘 켜 둔 프로그램을 다시 켜요. 프로그램·설정마다 따로 기억해요. Claude·plop·바깥 연결은 늘 막아요."), default: Mode::Remember, modes: &[Mode::Remember, Mode::Ask, Mode::Block] },
    Cat { kind: Kind::System, label: "권한·시스템 바꾸기", desc: pc!("관리자 권한, 파일 권한, 자동 실행 등록, 절전·네트워크 설정처럼 PC 깊은 곳을 바꿔요. plop 의 설정·기록과 권한을 정하는 코드를 고치는 것도 여기에 들어요."), default: Mode::Ask, modes: &[Mode::Ask, Mode::Block] },
    Cat { kind: Kind::Hub, label: "plop 자신 고치기", desc: "plop 의 코드 폴더에서 화면·서버 코드를 고치거나 시험을 돌려요. 설정·기록(data)과 권한을 정하는 코드는 여기에 들지 않고 늘 물어요.", default: Mode::Ask, modes: &[Mode::Allow, Mode::Ask, Mode::Block] },
    Cat { kind: Kind::Servers, label: "운영 서버 폴더", desc: "운영 중인 서버 폴더가 얽힌 일이에요.", default: Mode::Ask, modes: &[Mode::Ask, Mode::Block] },
    Cat { kind: Kind::Secret, label: "비밀 파일이 얽힌 동작", desc: "키, 토큰, 비밀번호 같은 이름이 보이는 일이에요.", default: Mode::Ask, modes: &[Mode::Ask, Mode::Block] },
    Cat { kind: Kind::Delete, label: "지우기", desc: "파일이나 폴더를 지워요. 허용하지 않으면 지우는 대신 정리대기 폴더로 옮겨요.", default: Mode::Block, modes: &[Mode::Block, Mode::Ask] },
];

pub const PRESETS: &[Preset] = &[
    Preset { id: "careful", label: "자주 묻기", desc: "읽기와 작업실 안의 일 말고는 매번 물어요.", warn: "", modes: &[Mode::Remember, Mode::Allow, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Remember, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Block, Mode::Block, Mode::Block] },
    Preset { id: "normal", label: "보통", desc: pc!("처음 한 번만 묻고 같은 것은 기억해요. 설치와 PC 설정은 매번 물어요."), warn: "", modes: &[Mode::Remember, Mode::Allow, Mode::Remember, Mode::Remember, Mode::Remember, Mode::Allow, Mode::Remember, Mode::Remember, Mode::Ask, Mode::Remember, Mode::Ask, Mode::Remember, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Block] },
    Preset { id: "free", label: "적게 묻기", desc: pc!("읽기, 고치기, 프로그램 실행은 묻지 않아요. 새로운 곳으로 보내기, 설치, PC 설정만 묻고 지우기는 막아요."), warn: "", modes: &[Mode::Allow, Mode::Allow, Mode::Allow, Mode::Remember, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Ask, Mode::Remember, Mode::Ask, Mode::Remember, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Ask, Mode::Block] },
    Preset { id: "none", label: "안 묻기", desc: "묻지 않고 끝까지 해요(자동 허용 전부와 같아요). 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 하지 않아요.", warn: pc!("안 묻기를 켜면 plop 의 AI 가 프로그램 설치, 바깥으로 보내기(git push, 메일), PC 설정 바꾸기, plop 밖 Claude 세션의 허락까지 묻지 않고 바로 해요. 되돌리기 어려운 일도 있어요. 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 하지 않아요. 믿고 맡길 때만 켜 주세요."), modes: &[Mode::Allow, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Allow, Mode::Ask, Mode::Allow, Mode::Allow, Mode::Remember, Mode::Ask, Mode::Allow, Mode::Ask, Mode::Ask, Mode::Block] },
];

impl Kind {
    pub fn id(self) -> &'static str {
        NAMES.iter().find(|(k, _)| *k == self).map_or("command", |(_, n)| n)
    }
    pub fn from(s: &str) -> Option<Kind> {
        NAMES.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
    }
    pub fn cat(self) -> Option<&'static Cat> {
        CATS.iter().find(|c| c.kind == self)
    }
    /// 화면과 설정에서 쓰는 종류(안쪽에서만 쓰는 것은 가까운 것으로).
    pub fn public(self) -> Kind {
        match self {
            Kind::Unclear => Kind::Command,
            Kind::ReadWork => Kind::ReadOut,
            Kind::Lifeline => Kind::System,
            Kind::Outbox => Kind::Send,
            Kind::Keybox => Kind::Secret,
            Kind::ToolsRead => Kind::Tools,
            k => k,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::ReadWork => "작업 폴더 안 읽기",
            Kind::Unclear => "프로그램 실행",
            Kind::Lifeline => "Claude·plop·바깥 연결 끄기",
            Kind::Keybox => "키 보관소 열기",
            Kind::Outbox => "다른 사람에게 보내기",
            Kind::ToolsRead => "연결한 도구(읽기)",
            k => k.cat().map_or("프로그램 실행", |c| c.label),
        }
    }
    /// 명령 카드의 제목. 없으면 카드를 짓는 쪽의 말을 쓴다.
    pub fn title(self) -> &'static str {
        match self {
            Kind::ReadOut => "작업 폴더 밖을 읽어도 될까요",
            Kind::WriteShop => "작업실 안에 파일을 만들어도 될까요",
            Kind::WriteWork => "작업 폴더의 파일을 만들거나 옮겨도 될까요",
            Kind::WriteOut => "작업 폴더 밖의 파일을 만들거나 옮겨도 될까요",
            Kind::Web => "인터넷에서 읽어 와도 될까요",
            Kind::Apps => pc!("PC 의 앱이나 화면을 다뤄도 될까요"),
            Kind::Press => "화면을 누르거나 글자를 넣어도 될까요",
            Kind::Tweak => pc!("프로그램을 끄거나 PC 설정 값을 바꿔도 될까요"),
            Kind::System => pc!("PC 설정을 바꾸거나 프로그램을 꺼도 될까요"),
            Kind::Hub => "plop 자신을 고치거나 시험을 돌려도 될까요",
            Kind::Servers => "운영 서버 폴더가 얽힌 동작을 해도 될까요",
            Kind::Secret => "비밀 파일이 얽힌 동작을 해도 될까요",
            Kind::Delete => "지워도 될까요",
            Kind::Install => "프로그램을 설치해도 될까요",
            Kind::Send => "바깥으로 보내도 될까요",
            Kind::Outbox => "다른 사람에게 보내도 될까요",
            _ => "",
        }
    }
    /// 허용하면 어떻게 되는가.
    pub fn if_yes(self) -> &'static str {
        match self {
            Kind::ReadOut => "허용하면 읽기만 해요. 아무것도 바뀌지 않아요.",
            Kind::ReadWork => "허용하면 읽기만 해요. 아무것도 바뀌지 않아요.",
            Kind::WriteShop => "허용하면 작업실 안에 파일이 만들어지거나 바뀌어요.",
            Kind::WriteWork => "허용하면 작업 폴더의 파일이 만들어지거나 바뀌어요.",
            Kind::WriteOut => "허용하면 작업 폴더 밖의 파일이 만들어지거나 바뀌어요.",
            Kind::Command => pc!("허용하면 이 명령이 PC 에서 한 번 실행돼요."),
            Kind::Unclear => pc!("허용하면 이 명령이 PC 에서 한 번 실행돼요. plop 이 속을 다 읽어 내지 못한 명령이에요."),
            Kind::Web => "허용하면 인터넷에서 읽어 오기만 해요. 내보내는 것은 없어요.",
            Kind::Tools => "허용하면 연결해 둔 도구를 한 번 써요.",
            Kind::Apps => pc!("허용하면 PC 에서 앱이 열리거나 화면이 찍혀요."),
            Kind::Press => "허용하면 AI 가 화면을 한 번 누르거나 글자를 넣어요.",
            Kind::Send => pc!("허용하면 내용이 이 PC 밖으로 나가요. 보낸 것은 되돌리기 어려워요."),
            Kind::Outbox => "허용하면 메일이나 초대, 공유가 다른 사람에게 가요. 보낸 것은 되돌릴 수 없어요.",
            Kind::Install => pc!("허용하면 새 프로그램이 PC 에 깔려요. 나중에 지울 수 있어요."),
            Kind::Tweak => "허용하면 그 프로그램이 꺼지거나 설정 값이 바뀌어요. 같은 프로그램·설정은 다음부터 묻지 않아요.",
            Kind::System => pc!("허용하면 PC 의 설정이 바뀌어요."),
            Kind::Hub => "허용하면 plop 자신의 코드가 바뀌거나 시험이 돌아요.",
            Kind::Servers => "허용하면 운영 중인 서버의 폴더를 건드려요. 서버가 잠깐 멈출 수 있어요.",
            Kind::Secret => "허용하면 키나 비밀번호가 든 파일을 AI 가 다뤄요.",
            Kind::Delete => "허용하면 지워져요. 되돌릴 수 없어요.",
            _ => "허용하면 이 동작을 한 번 해요.",
        }
    }
}

/// 넓게 허용할 때 묻지 않는 종류.
pub const EASY: &[Kind] = &[Kind::ReadOut, Kind::WriteShop, Kind::WriteWork, Kind::WriteOut, Kind::Command, Kind::Web, Kind::Tools, Kind::Apps];

/// 터미널에서 읽기만 하는 명령을 한 종류로 기억하는 이름표.
pub const READ_CMDS: &str = "읽기:터미널에서 읽기만 하는 명령";

/// 가른 결과: 종류와, "처음 한 번만" 에 쓸 이름표. 이름표가 없으면 기억하지 못해 매번 묻는다.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub sigs: Vec<String>,
}

impl Found {
    pub fn bare(kind: Kind) -> Found {
        Found { kind, sigs: vec![] }
    }
    pub fn tagged(kind: Kind, mut sigs: Vec<String>) -> Found {
        sigs.sort();
        sigs.dedup();
        Found { kind, sigs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_name_and_presets_cover_every_choice() {
        for (k, n) in NAMES {
            assert_eq!(Kind::from(n), Some(*k));
            assert_eq!(k.id(), *n);
            assert!(!k.label().is_empty() && !k.if_yes().is_empty());
        }
        for p in PRESETS {
            assert_eq!(p.modes.len(), CATS.len(), "{}", p.id);
            for (c, m) in CATS.iter().zip(p.modes) {
                assert!(c.modes.contains(m) || p.id == "none", "{} {}", p.id, c.label);
            }
        }
    }

    #[test]
    fn labels_name_the_computer_they_are_on() {
        for c in CATS {
            let other = if cfg!(target_os = "macos") { "PC" } else { "Mac" };
            assert!(!c.label.contains(other) && !c.desc.contains(other));
        }
    }
}
