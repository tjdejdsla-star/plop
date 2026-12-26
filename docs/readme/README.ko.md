<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../site/assets/logo-white.svg">
    <img src="../../site/assets/logo-black.svg" alt="plop" height="56">
  </picture>
</p>

<p align="center">
  <b>아이디어만 똑, 나머지는 알아서</b>
</p>

<p align="center">
  <sub><a href="../../README.md">English</a> · 한국어</sub>
</p>

---

생각은 순간순간, 조각으로 떠올라요. 그걸 하나하나 적어 두고, 정리하고, 모델까지
고르는 건 내 일이 아니어야 해요.

- **적어 두지 않아도 돼요.** 떠오른 대로 똑 떨어뜨리세요. 무슨 일인지, 무엇이
  먼저인지, 무엇은 나중에 해도 되는지 plop 이 판단해요.
- **일마다 알맞은 AI 에게.** 어려운 건 깊이 생각하는 모델에게, 가벼운 건 빠른
  모델에게 맡겨요. 모델 메뉴를 열 일이 없어요.
- **나만의 에이전트가 돼요.** 앱을 만들고, 고치고, 스스로 확인해요. 쓸수록 내
  프로젝트와 내 방식을 더 잘 알아요.

plop 은 이미 쓰고 있는 AI 도구들을 한곳에서 부리는 무료 오픈소스 관제실이에요.
아이폰, Mac, Windows PC, 브라우저 어디서든 한 줄을 쓰면, 내 Mac 이나 PC 에서 도는 plop 이
그 한 줄을 프로젝트와 스레드와 단계로 나누고, 단계마다 맞는 AI 와 공들일 정도를
골라 돌린 뒤, 쉬운 말 몇 줄로 결과를 알려 줘요. 내가 나설 일이 있을 때만 불러요.

> [Mac·Windows용 plop 받기](https://plop.sungdong.app/) · [App Store 에서 iPhone·iPad 앱 받기](https://apps.apple.com/app/id6840802721)
> 지금 어디까지 왔는지는 [공개 준비](#공개-준비)를 보세요.

## 하는 일

**한 줄이면 알아서 나눠요.**
말하듯 쓰면 plop 이 어느 프로젝트 일인지 가리고, 목표 하나에 스레드 하나를 열고,
단계로 나눈 뒤 단계마다 AI 와 생각할 깊이를 골라요. 모델은 고르지 않아도 돼요.

**이미 깔린 AI 를 써요.**
Mac 에 깔린 AI 도구를 찾아 함께 일하게 해요. Claude Code, Codex, Antigravity 를 통한
Gemini, 로컬 모델. 한 AI 가 사용량 한도에 닿으면 다른 AI 가 넘김 메모를 받아 이어 해요.

**읽기 쉬운 결과.**
끝난 일은 무슨 일이 있었는지 한 줄로 먼저 말하고, 짧게 요약해요. 파일 경로나 기록은
물어볼 때만 보여 줘요.

**다른 AI 가 한 번 더 봐요.**
코드 일은 각자 작업 자리(git worktree)에서 하고, 다른 AI 가 샌드박스에서 직접 돌려
보고 판정한 뒤에만 합쳐요. 한 번 누르면 일 하나를 통째로 되돌려요.

**Mac 의 허용 창을 폰에서 눌러요.**
Mac 앱이 권한을 물으면 그 창을 폰에 카드로 띄워요. 한 번 허용하면 기억해요.

**먼저 시작해요.**
서버가 꺼지거나 CI 가 실패하거나 일정이 다가오면 plop 이 스스로 스레드를 열고 다음
할 일을 제안해요.

**키는 잠가 둬요.**
API 키는 서명된 도우미만 여는 macOS 키체인에 두고, 일마다 잠깐 쓰는 표만 빌려줘요.

**조용히 기억해요.**
링크나 메모를 던져 두면 plop 이 담아 뒀다가 쓸모 있을 때 꺼내 물어요.

## 어떻게 이어지나요

모든 일은 내 Mac 이나 PC 에서 돌아요. 일과 파일과 기록은 그 컴퓨터에 남고, 폰과 다른 앱은
그것을 보는 창이에요. 자세히는 [How it works](../how-it-works.md)(영어)를 보세요.

## 필요한 것

- 늘 켜 두는 Apple 칩 Mac(M1 이상, macOS 13 이상 / 선택 Mac 앱은 macOS 26 이상)
- 또는 Windows 11 PC
- AI 도구 하나 이상의 계정(예: Claude Code, Codex, Antigravity(`agy`)). 아직 컴퓨터에 없으면 plop 이 깔고 로그인하는 것을 도와줘요
- 다른 곳에서 부탁하려면 아이폰, 아이패드, 브라우저 중 아무것이나(선택)

## 설치

### Mac

> [Mac용 plop 1.21.0](https://github.com/tjdejdsla-star/plop/releases/tag/v1.21.0) 은 Apple 칩 Mac, macOS 13 이상에서 돼요.

1. [Releases](../../../../releases) 에서 `plop-<판>.dmg` 를 받아요. Apple 의 서명과 공증을 받은 파일이에요.
2. 열어서 **plop** 을 두 번 눌러요. 응용 프로그램 폴더에는 스스로 들어가요.
3. 나머지는 그 창 하나에서 끝나요. Mac 에 깔린 AI 도구를 찾아 로그인을 도와주고, 필요한 Mac 권한을 켜고, 얼마나 알아서 할지 고르고, 아이폰이나 아이패드([앱 받기](https://apps.apple.com/app/id6840802721))로 찍을 QR 을 보여 줘요. 계정도 로그인도 없어요.

그다음부터는 로그인할 때마다 저절로 켜져요. 처음 설정한 그 창이 바로 plop 앱이에요. 그 Mac 의 브라우저에서는 `http://127.0.0.1:8787` 로도 열려요.

새 판으로 바꿀 때는 설정에서 **업데이트** 를 누르거나, 새 디스크 이미지를 열어 plop 을 두 번 눌러요. 자료와 설정은 그대로예요.

지울 때는 설정 > 도움말의 **plop 지우기** 를 눌러요. 내 자료를 남겨 둘지 물어봐요.

### Windows

> [Windows용 plop 1.22.1](https://github.com/tjdejdsla-star/plop/releases/tag/windows-v1.22.1) 은 Windows 11 에서 돼요. 달라진 점과 아직 확인하지 못한 것은 그 페이지에 적어 두었어요.

1. [그 페이지](https://github.com/tjdejdsla-star/plop/releases/tag/windows-v1.22.1) 에서 `plop-<판>-setup.exe` 를 받아 열어요.
2. 아직 서명이 없어 파란 창이 떠요. **추가 정보** 를 누른 다음 **실행** 을 눌러요.

이 PC 에서 혼자 돌기도 하고, 내 Mac(1.21.0 이상)이나 다른 PC 에서 도는 plop 을 여기서 보며 쓸 수도 있어요.

판 번호와 받는 페이지가 Mac 판과 따로예요. Releases 의 *Latest* 는 Mac 판이에요. 원본은 이름표 `windows-v1.22.1` 의
[`windows/`](https://github.com/tjdejdsla-star/plop/tree/windows-v1.22.1/windows) 에 있어요.

## 소스에서 바로 켜기

plop 은 [Rust](https://rustup.rs) 로 쓴 프로그램 하나이고, Mac 과 Windows 가 같은 것을 써요. 보이는 화면은 `server/` 에
있고 지을 때 그 안에 담겨요. 그래서 설치한 plop 에는 Python 도 Node 도 필요 없어요.

```bash
git clone https://github.com/tjdejdsla-star/plop
cd plop/windows
cargo run -p plop-core                  # http://127.0.0.1:8787
```

- 프로그램은 [`windows/README.md`](../../windows/README.md), Mac 설치 파일은 [`mac/README.md`](../../mac/README.md) 에 적어 두었어요.
- `server/` 에는 1.18.0 까지 쓰던 파이썬 서버도 견주어 보려고 남겨 두었어요. 고침과 새 기능은 Rust 쪽에만 넣어요.

## 개인 정보

- plop 은 내 컴퓨터에서 돌아요. 일을 모아 두는 plop 클라우드는 없어요.
- 계정과 로그인이 없어요. 기기는 QR 로 짝지어요.
- 같은 Wi-Fi 에서는 컴퓨터와 바로 이어지고, 밖에서는 잠긴 내용만 넘기는 중계를 거쳐요.
  중계는 내용을 볼 수 없어요. 중계를 직접 띄우거나 Tailscale 같은 VPN 을 써도 돼요.
- 사용 기록을 밖으로 보내지 않아요.

연결한 AI 도구는 각자의 약관을 따라요. plop 은 내가 직접 깔고 로그인한 도구를 부를 뿐,
계정을 되팔거나 나눠 쓰게 하지 않아요.

## 공개 준비

- [x] 원작자 Mac 에만 맞는 설정을 모두 떼기
- [x] 계정 없이 QR 로 짝짓기(Mac 쪽, 아이폰 앱은 이어서)
- [x] 끝에서 끝까지 잠긴 중계, 같은 Wi-Fi 면 바로 연결(Mac 쪽)
- [x] 기기 언어를 따르는 화면(영어·한국어 먼저)
- [x] 서명·공증된 Mac 설치 파일을 Releases 에
- [x] PC 에서 혼자 도는 Windows 판
- [ ] 서명된 Windows 설치 파일
- [x] [App Store 의 iPhone·iPad 앱](https://apps.apple.com/app/id6840802721)

## 함께 만들기

오류 알림, 아이디어, 풀 리퀘스트 모두 반가워요. 먼저
[CONTRIBUTING.md](../../CONTRIBUTING.md) 를 읽어 주세요. 보안 문제는 공개 이슈로 올리지 말고
[SECURITY.md](../../SECURITY.md) 를 따라 주세요.

## 이름

Node.js 코드 생성기 [plopjs](https://github.com/plopjs/plop) 와는 관계없어요.

## 라이선스

[MIT](../../LICENSE)
