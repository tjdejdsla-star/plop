<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../site/assets/logo-white.svg">
    <img src="../../site/assets/logo-black.svg" alt="plop" height="56">
  </picture>
</p>

<p align="center">
  <b>한 줄만 쓰면, 내 Mac 의 AI 들이 나눠서 처리하고, 나는 확인만 해요.</b>
</p>

<p align="center">
  <sub><a href="../../README.md">English</a> · 한국어</sub>
</p>

---

plop 은 이미 쓰고 있는 AI 도구들을 한곳에서 부리는 무료 오픈소스 관제실이에요.
아이폰, Mac, Windows PC, 브라우저 어디서든 한 줄을 쓰면, 내 Mac 에서 도는 plop 이
그 한 줄을 프로젝트와 스레드와 단계로 나누고, 단계마다 맞는 AI 와 공들일 정도를
골라 돌린 뒤, 쉬운 말 몇 줄로 결과를 알려 줘요. 내가 나설 일이 있을 때만 불러요.

> **지금은 미리 보기예요.** 몇 달째 매일 쓰고 있고, 누구나 쓸 수 있게 공개를
> 준비하고 있어요. 아래에 *곧* 이라고 적은 것은 만드는 중이에요.
> [공개 준비](#공개-준비)를 보세요.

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

- 늘 켜 두는 Mac(최근 macOS, Apple 실리콘이나 Intel)
- 그 Mac 에 깔고 로그인해 둔 AI 도구 하나 이상(예: Claude Code, Codex, Antigravity)
- 다른 곳에서 부탁하려면 아이폰, Windows PC, 브라우저 중 아무것이나(선택)

## 설치

> 첫 공개 판은 아직 나오지 않았어요. 나오면 이 순서로 설치해요.

1. [Releases](../../../../releases) 에서 `plop.dmg` 를 받아요. Apple 의 서명과 공증을 받은 파일이에요.
2. 열어서 **plop 설치** 를 눌러요. 바로 켜지고, 로그인할 때마다 저절로 켜져요.
3. plop 이 Mac 에 깔린 AI 도구를 찾아 쓸 수 있는 것을 보여 줘요.
4. Mac 에 뜬 QR 을 폰이나 다른 컴퓨터로 찍어 짝지어요. 계정도 로그인도 없어요. *(곧)*

지울 때는 같은 디스크 이미지를 열고 **지우기** 를 눌러요.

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
- 계정과 로그인이 없어요. 기기는 QR 로 짝지어요. *(곧)*
- 같은 Wi-Fi 에서는 Mac 과 바로 이어지고, 밖에서는 잠긴 내용만 넘기는 중계를 거쳐요.
  중계는 내용을 볼 수 없어요. 중계를 직접 띄우거나 Tailscale 같은 VPN 을 써도 돼요. *(곧)*
- 사용 기록을 밖으로 보내지 않아요.

연결한 AI 도구는 각자의 약관을 따라요. plop 은 내가 직접 깔고 로그인한 도구를 부를 뿐,
계정을 되팔거나 나눠 쓰게 하지 않아요.

## 공개 준비

- [ ] 원작자 Mac 에만 맞는 설정을 모두 떼기
- [ ] 계정 없이 QR 로 짝짓기
- [ ] 끝에서 끝까지 잠긴 중계, 같은 Wi-Fi 면 바로 연결
- [ ] 기기 언어를 따르는 언어 고르기(영어·한국어 먼저)
- [ ] 서명·공증된 Mac 설치 파일을 Releases 에
- [ ] 아이폰 앱 TestFlight, 그다음 App Store

## 함께 만들기

오류 알림, 아이디어, 풀 리퀘스트 모두 반가워요. 먼저
[CONTRIBUTING.md](../../CONTRIBUTING.md) 를 읽어 주세요. 보안 문제는 공개 이슈로 올리지 말고
[SECURITY.md](../../SECURITY.md) 를 따라 주세요.

## 이름

Node.js 코드 생성기 [plopjs](https://github.com/plopjs/plop) 와는 관계없어요.

## 라이선스

[MIT](../../LICENSE)
