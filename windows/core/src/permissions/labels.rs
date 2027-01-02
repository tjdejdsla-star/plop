//! 명령 이름을 쉬운 말로 바꾸는 표.

pub const GIT_WORDS: &[(&str, &str)] = &[
    ("push", "코드 저장소에 올리기"),
    ("commit", "변경 내용 기록하기"),
    ("pull", "코드 저장소에서 가져오기"),
    ("fetch", "코드 저장소에서 가져오기"),
    ("clone", "코드 저장소 다운로드"),
    ("reset", "변경 내용 되돌리기"),
    ("checkout", "다른 버전으로 바꾸기"),
    ("switch", "다른 버전으로 바꾸기"),
    ("merge", "나눠 둔 코드 합치기"),
    ("rebase", "변경 기록 정리하기"),
    ("add", "기록할 파일 고르기"),
    ("stash", "변경 내용 임시 보관하기"),
    ("clean", "기록에 없는 파일 지우기"),
    ("init", "새 코드 저장소 만들기"),
    ("restore", "파일을 이전 내용으로 되돌리기"),
    ("rm", "파일을 지우고 기록에서 제외하기"),
    ("mv", "파일 옮기기"),
    ("tag", "버전 이름 보기"),
];
pub const RUN_WORDS: &[(&str, &str)] = &[
    ("test", "테스트 실행하기"),
    ("build", "앱 만들기"),
    ("run", "코드 실행하기"),
    ("start", "프로그램 실행하기"),
    ("dev", "개발용 서버 실행하기"),
    ("exec", "프로그램 실행하기"),
    ("archive", "배포용 앱 파일 만들기"),
];
pub const PROG_WORDS: &[(&str, &str)] = &[
    ("chmod", "파일 권한 바꾸기"),
    ("chown", "파일 소유자 바꾸기"),
    ("dd", "디스크 전체 덮어쓰기"),
    ("pytest", "테스트 실행하기"),
    ("make", "앱 만들기"),
    ("swift", "앱 만들거나 실행하기"),
    ("docker", "개발용 프로그램 실행하기"),
    ("tar", "압축 파일 만들거나 풀기"),
    ("zip", "압축하기"),
    ("unzip", "압축 풀기"),
    ("rsync", "폴더 동기화하기"),
    ("sed", "파일 내용 바꾸기"),
    ("ssh", "다른 컴퓨터에 접속하기"),
    ("scp", "다른 컴퓨터로 파일 보내기"),
    ("sftp", "다른 컴퓨터로 파일 보내기"),
    ("mail", "메일 보내기"),
    ("sendmail", "메일 보내기"),
    ("nc", "네트워크로 직접 전송하기"),
    ("robocopy", "폴더 동기화하기"),
    ("reg", "레지스트리 바꾸기"),
    ("schtasks", "예약 작업 바꾸기"),
    ("register-scheduledtask", "예약 작업 바꾸기"),
    ("netsh", "네트워크 설정 바꾸기"),
    ("powercfg", "절전 설정 바꾸기"),
    ("icacls", "파일 권한 바꾸기"),
    ("takeown", "파일 소유자 바꾸기"),
    ("diskpart", "디스크 설정 바꾸기"),
    ("format", "디스크 포맷하기"),
    ("bcdedit", "윈도우 시작 설정 바꾸기"),
    ("set-executionpolicy", "코드 실행 보안 설정 바꾸기"),
    ("set-mppreference", "윈도우 보안(Defender) 설정 바꾸기"),
    ("add-mppreference", "윈도우 보안(Defender) 설정 바꾸기"),
    ("set-itemproperty", pc!("PC 설정 값 바꾸기")),
    ("new-itemproperty", pc!("PC 설정 값 바꾸기")),
    ("dotnet", "앱 만들거나 실행하기"),
    ("msbuild", "앱 만들기"),
    ("send-mailmessage", "메일 보내기"),
];
pub const INSTALL_FROM: &[(&str, &str)] = &[
    ("npm", "npm"),
    ("pnpm", "npm"),
    ("yarn", "npm"),
    ("pip", "pip"),
    ("pipx", "pip"),
    ("uv", "pip"),
    ("gem", "gem"),
    ("cargo", "cargo"),
    ("go", "go"),
    ("winget", "winget"),
    ("choco", "Chocolatey"),
    ("scoop", "Scoop"),
];

pub fn say<'a>(list: &[(&str, &'a str)], k: &str) -> Option<&'a str> {
    list.iter().find(|(n, _)| *n == k).map(|(_, v)| *v)
}

/// 진행 제목과 권한 카드가 같은 동작과 대상을 가리키게 한다.
pub(super) const EXTRA: &[&str] = &[
    "코드 합치기 취소하기",
    "코드 합치기 계속하기",
    "진행 중인 코드 작업 끝내기",
    "진행 중인 코드 작업 취소하기",
    "진행 중인 코드 작업 계속하기",
    "현재 변경 건너뛰기",
    "기록할 내용 바꾸기",
    "다른 컴퓨터에서 파일 가져오기",
    "폴더 동기화하고 파일 지우기",
    "동기화할 항목 확인하기",
    "개발용 프로그램과 저장 공간 지우기",
    "개발용 프로그램 중지하고 지우기",
    "개발용 프로그램 다시 시작하기",
    "앱을 만들 때 생긴 파일 지우기",
    "인터넷에 새 버전 올리기",
    "자료와 표 지우기",
    "여러 항목 지우기",
    "파일 복사하기",
    "새 코드 버전 만들기",
    "임시 보관한 변경 내용 지우기",
    "임시 보관한 변경 내용 모두 지우기",
    "임시 보관한 변경 내용 적용하기",
    "임시 보관한 변경 내용 보기",
    "버전 이름 지우기",
    "버전에 이름 붙이기",
    "코드 버전 지우기",
    "기록할 파일에서 제외하기",
    "쓰지 않는 코드 기록 지우기",
    "작업 폴더 지우기",
    "저장소 연결 끊기",
    "개발용 프로그램 중지하기",
    "프로그램 실행 환경 만들기",
    "프로그램 실행 환경 받기",
    "쓰지 않는 개발 자료 지우기",
    "프로그램 실행 환경 지우기",
    "저장 공간 지우기",
    "네트워크 지우기",
    "개발용 프로그램 지우기",
    "압축 파일 만들기",
    "압축 풀기",
    "압축 파일 목록 보기",
    "압축 파일에서 항목 지우기",
    "데이터베이스 지우기",
    "자료 표 지우기",
    "자료 모두 지우기",
    "자료 지우기",
    "저장소의 코드 버전 지우기",
    "파일 받기",
    "변경 요청 닫기",
    "변경 요청 다시 열기",
    "변경 요청 수정하기",
    "검토 요청하기",
    "문제 닫기",
    "문제 다시 열기",
    "문제 수정하기",
    "문제 지우기",
    "자동 작업 기록 지우기",
    "자동 작업 중지하기",
    "자동 작업 켜기",
    "자동 작업 끄기",
    "변경 요청 합치기",
    "변경 요청 만들기",
    "공개한 버전 지우기",
    "코드 저장소 지우기",
    "저장한 값 지우기",
    "쓰지 않는 작업 폴더 기록 지우기",
    "예약 작업 만들기",
    "예약 작업 모두 지우기",
    "예약 작업 지우기",
    "예약 작업 보기",
    "예약 작업 실행하기",
    "예약 작업 중지하기",
    "예약 작업 끄기",
    "예약 작업 켜기",
    "다른 컴퓨터에서 명령 실행하기",
    "프로그램 실행 환경 올리기",
];

pub(super) struct Schedule<'a> {
    pub step: &'static str,
    pub question: &'static str,
    pub target: &'a str,
    pub warning: &'static str,
}

pub(super) fn schedule(p: &super::shell::Prog) -> Option<Schedule<'_>> {
    let args = &p.args;
    let has = |flag: &str| args.iter().any(|arg| arg.eq_ignore_ascii_case(flag));
    let after = |flag: &str| args.windows(2).find(|a| a[0].eq_ignore_ascii_case(flag)).map(|a| a[1].as_str());
    let n = p.name.as_str();
    let target = match n {
        "crontab" => after("-u"),
        "schtasks" => after("/tn"),
        "unregister-scheduledtask" | "disable-scheduledtask" | "enable-scheduledtask" | "register-scheduledtask" => {
            after("-TaskName").or_else(|| args.first().filter(|s| !s.starts_with('-')).map(String::as_str))
        }
        _ => return None,
    }
    .unwrap_or("");
    let mut warning = "";
    let (step, question) = match n {
        "crontab" if args.iter().any(|a| matches!(a.as_str(), "-r" | "-ri" | "-ir")) => {
            warning = "지우면 되돌릴 수 없어요.";
            ("예약 작업 모두 지우기", "예약 작업을 모두 지워도 될까요?")
        }
        "crontab" if args.iter().any(|a| a == "-l") => ("예약 작업 보기", "예약 작업을 봐도 될까요?"),
        _ if n == "register-scheduledtask" || n == "schtasks" && has("/create") => ("예약 작업 만들기", "예약 작업을 만들어도 될까요?"),
        "schtasks" if has("/query") => ("예약 작업 보기", "예약 작업을 봐도 될까요?"),
        _ if n == "unregister-scheduledtask" || n == "schtasks" && has("/delete") => {
            warning = "지우면 되돌릴 수 없어요.";
            if target == "*" {
                ("예약 작업 모두 지우기", "예약 작업을 모두 지워도 될까요?")
            } else {
                ("예약 작업 지우기", "예약 작업을 지워도 될까요?")
            }
        }
        "schtasks" if has("/run") => ("예약 작업 실행하기", "예약 작업을 지금 실행해도 될까요?"),
        "schtasks" if has("/end") => ("예약 작업 중지하기", "실행 중인 예약 작업을 중지해도 될까요?"),
        _ if n == "disable-scheduledtask" || n == "schtasks" && has("/disable") => ("예약 작업 끄기", "예약 작업을 꺼도 될까요?"),
        _ if n == "enable-scheduledtask" || n == "schtasks" && has("/enable") => ("예약 작업 켜기", "예약 작업을 켜도 될까요?"),
        _ => ("예약 작업 바꾸기", "예약 작업을 바꿔도 될까요?"),
    };
    Some(Schedule { step, question, target: if target == "*" { "" } else { target }, warning })
}

/// 접속 옵션의 값이나 명령 안의 주소를 컴퓨터 이름으로 읽지 않는다.
pub(super) fn remote(p: &super::shell::Prog) -> Option<(&str, bool)> {
    let n = p.name.as_str();
    let mut args = p.args.iter().map(String::as_str);
    if n == "invoke-command" {
        return args.find(|a| a.eq_ignore_ascii_case("-ComputerName")).and_then(|_| args.next()).map(|a| (a, true));
    }
    if !matches!(n, "ssh" | "plink" | "putty") {
        return None;
    }
    let mut run = None;
    while let Some(a) = args.next() {
        match a {
            "--" => return args.next().map(|to| (to, run.unwrap_or_else(|| args.next().is_some()))),
            "-N" => run = Some(false),
            "-m" if n != "ssh" => {
                args.next();
                run = Some(true);
            }
            "-p" | "-i" | "-l" | "-o" | "-J" | "-F" | "-L" | "-R" | "-D" | "-b" | "-c" | "-W" | "-E" | "-S" | "-B" | "-e" | "-I" | "-w" | "-O" | "-P"
            | "-Q" => {
                args.next();
            }
            "-m" | "-pw" | "-pwfile" | "-hostkey" | "-proxycmd" | "-load" | "-nc" | "-sercfg" => {
                args.next();
            }
            _ if a.starts_with('-') => (),
            _ => return Some((a, run.unwrap_or_else(|| args.next().is_some()))),
        }
    }
    None
}
