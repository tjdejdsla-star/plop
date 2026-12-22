<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../site/assets/logo-white.svg">
    <img src="../../site/assets/logo-black.svg" alt="plop" height="56">
  </picture>
</p>

<p align="center">
  <b>아이디어를 똑 떨어뜨리면, 나머지는 plop 이 알아서 해요.</b>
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
아이폰, Mac, Windows PC, 브라우저 어디서든 한 줄을 쓰면, 내 Mac 에서 도는 plop 이
그 한 줄을 프로젝트와 스레드와 단계로 나누고, 단계마다 맞는 AI 와 공들일 정도를
골라 돌린 뒤, 쉬운 말 몇 줄로 결과를 알려 줘요. 내가 나설 일이 있을 때만 불러요.

> [Mac용 plop 받기](https://plop.sungdong.app/) · [App Store 에서 iPhone·iPad 앱 받기](https://apps.apple.com/app/id6840802721)
> 지금 Mac 판이 어디까지 왔는지는 [공개 준비](#공개-준비)를 보세요.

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

모든 일은 내 Mac 에서 돌아요. 일과 파일과 기록은 Mac 에 남고, 폰과 다른 앱은 그것을
보는 창이에요. 자세히는 [How it works](../how-it-works.md)(영어)를 보세요.

## 필요한 것

- 늘 켜 두는 Apple 칩 Mac(M1 이상, macOS 13 이상 / 선택 Mac 앱은 macOS 26 이상)
- Apple 명령어 도구(없으면 설치하다가 받기 창이 떠요)
- 그 Mac 에 깔고 로그인해 둔 AI 도구 하나 이상(예: Claude Code, Codex, Antigravity(`agy`))
- 다른 곳에서 부탁하려면 아이폰, Windows PC, 브라우저 중 아무것이나(선택)

## 설치

> [Mac용 plop 1.17.1](https://github.com/tjdejdsla-star/plop/releases/tag/v1.17.1) 은 Apple 칩 Mac, macOS 13 이상에서 돼요.

1. [Releases](../../../../releases) 에서 `plop-<판>.dmg` 를 받아요. Apple 의 서명과 공증을 받은 파일이에요.
2. 열어서 **plop 설치** 를 눌러요. 바로 켜지고, 로그인할 때마다 저절로 켜지며 브라우저(`http://127.0.0.1:8787`)에서 바로 시작할 수 있어요.
3. plop 이 Mac 에 깔린 AI 도구를 찾아 쓸 수 있는 것을 보여 줘요.
4. 선택: macOS 26 이상이면 **plop.app** 을 응용 프로그램 폴더로 끌어다 놓아 Mac 앱으로도 쓸 수 있어요.
5. 선택: 아이폰이나 아이패드는 [앱을 받아](https://apps.apple.com/app/id6840802721) Mac 에 뜬 QR 을 찍어요. 계정도 로그인도 없어요.

새 판으로 바꿀 때는 새 디스크 이미지에서 **plop 설치** 를 열고 **새 판으로 바꾸기** 를 눌러요. 응용 프로그램 폴더에 plop.app 이 있으면 함께 바뀌어요.

지울 때는 같은 디스크 이미지에서 **plop 설치** 를 열고 **지우기** 를 눌러요.

## 소스에서 바로 켜기

서버는 파이썬 3.9 이상 표준 라이브러리만 써요.

```bash
git clone https://github.com/tjdejdsla-star/plop
cd plop/server
python3 server.py                       # http://127.0.0.1:8787
```

- 설정은 `server/data/config.json` 한 파일이에요. 보기는 `server/config.example.json`, 설명은 `server/docs/설정.md`. 설정이 없으면 Claude Code 하나가 모든 역할을 맡아요.
- 폰과 잠긴 연결로 짝지으려면 `cryptography` 꾸러미가 필요해요(`python3 -m pip install cryptography`). 나머지는 없어도 돼요.

## 개인 정보

- plop 은 내 Mac 에서 돌아요. 일을 모아 두는 plop 클라우드는 없어요.
- 계정과 로그인이 없어요. 기기는 QR 로 짝지어요.
- 같은 Wi-Fi 에서는 Mac 과 바로 이어지고, 밖에서는 잠긴 내용만 넘기는 중계를 거쳐요.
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
- [x] [App Store 의 iPhone·iPad 앱](https://apps.apple.com/app/id6840802721)

## 함께 만들기

오류 알림, 아이디어, 풀 리퀘스트 모두 반가워요. 먼저
[CONTRIBUTING.md](../../CONTRIBUTING.md) 를 읽어 주세요. 보안 문제는 공개 이슈로 올리지 말고
[SECURITY.md](../../SECURITY.md) 를 따라 주세요.

## 이름

Node.js 코드 생성기 [plopjs](https://github.com/plopjs/plop) 와는 관계없어요.

## 라이선스

[MIT](../../LICENSE)
