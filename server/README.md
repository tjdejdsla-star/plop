# plop 서버

한 입력창에 쓴 글을 일 단위로 나누고, Mac 에 깔린 AI(Claude Code, Codex, Gemini, 로컬 모델)로 여러 일을 함께 처리하는 작은 서버입니다.
에이전트들의 알림과 물음을 받는 메신저, 프로그램을 켜고 끄는 조작판도 겸합니다. 아이폰·맥 앱과 웹 화면은 이 서버에 붙습니다.

- 파이썬 3.9 이상 표준 라이브러리만 씁니다. 새로 설치하는 것은 없습니다.
- 어느 AI 를 쓸지, 누구의 Mac 인지는 `data/config.json` 한 파일이 정합니다. 코드에는 사람마다 다른 값을 두지 않습니다.
- 구조는 `docs/구조.md`, 설정 항목은 `docs/설정.md`, 주소 약속은 `API.md`.

## 설치

남에게 줄 판은 `tools/release/build_release.py --app` 이 만드는 `plop-<판>.dmg` 입니다. 그 안의 plop.app(`tools/setup/`)이 창 하나에서 설치와 처음 설정을 끝내고, 그 화면은 `web/welcome/` 입니다.
설치 자리 `~/Library/Application Support/plop/{app,data,logs}`, 작업 구역 `~/plop/작업실`, 늘 켜 두기 launchd `app.plop.server`.

개발할 때는 이 폴더에서 바로 켭니다.

```
python3 server.py                 # http://127.0.0.1:8787
PLOP_DATA=/tmp/plop-data PLOP_SERVER_PORT=8790 python3 server.py   # 시험용: 다른 자료·포트로
```

- 코드를 고친 뒤에는 서버를 다시 켜야 반영됩니다(지시문 `prompts/` 와 `data/config.json` 은 바로 반영).
- 늘 켜 둔 서버를 다시 켤 때는 `POST /worker {"action":"restart"}` (하던 일은 새 서버가 이어받습니다).

## 폴더

| 자리 | 하는 일 |
| --- | --- |
| `server.py` | 주소를 받아 처리, 화면 내보내기, 실시간 알림, 잠금 규칙. 켜질 때 조각을 붙임 |
| `store.py` | 상태 저장(`data/plop.db`). 껐다 켜도 남음 |
| `worker.py` | 일 나누기·처리·결과 저장. 부탁마다 맡길 AI 를 고름(`route.py`, `alloc.py`) |
| `plugins.py` | **붙는 조각 목록과 순서.** 새 기능은 파일 하나 + 이 목록 한 줄 |
| `hooks.py` | **조각이 본체에 끼어드는 자리**(state·finish_job·화면 state·결과 단추·지시문). 지금 붙은 것은 `GET /internal/hooks` |
| `config.py` | 설정 읽기(`data/config.json`). 기본값과 항목 설명이 여기 있음 |
| `engines/` | AI 부품: Claude Code, Codex, Gemini(Antigravity), ACP, 로컬·API(OpenAI 호환), 내장 도구 |
| `channels/` | 바깥 알림 통로: 아이폰 푸시(APNs), 텔레그램, 웹훅, Mac 명령 |
| `permissions.py`, `approve.py`, `guard_hook.py` | 허락 판정과 카드, AI 도구 훅 |
| `prompts/` | AI 에게 주는 지시문. 말투·규칙은 여기만 고침. 사람마다 다른 것은 `data/prompts/` 에 같은 이름으로 |
| 그 밖의 `*.py` | 조각(기능 하나 = 파일 하나). 무엇이 있는지는 `plugins.py` |
| `web/` | 웹 화면 |
| `tools/` | 설치판 만들기(`release/`, `install/`), 키 도우미(`keyhelper/`), 화면 찍기(`appshot.mjs`, `capture/`), 새 앱 틀(`newapp/`) |
| `docs/` | 구조·**디자인 언어**·설정·승인·내 기능·에이전트 붙이기 |
| `clients/` | 에이전트가 plop 에 말을 보내는 작은 파일(`plopmsg.py`) |
| `mine/` | (있을 때만) 내 plop 에만 붙는 조각. `mine/pieces.py` 에 목록 |
| `data/` | 설정·기록·열쇠. 코드가 아님(꾸러미·저장소에 넣지 않음) |

## 새 기능(조각) 넣기

1. `이름.py` 를 만들고 `def install(srv):` 하나를 둡니다. `srv` 는 server 모듈이라 `srv.STORE`, `srv.WORKER`, `srv.ROUTES`, `srv.Bad`, `srv.H` 를 씁니다.
2. 주소는 `srv.ROUTES` 에 `(정규식, "GET"|"POST", 함수)` 를 더합니다.
3. 본체 결과를 다듬을 때는 함수를 바꿔 끼우지 말고 끼울 자리를 씁니다.
   ```python
   import hooks
   hooks.post(srv.STORE, "state", lambda out: out.update({"내칸": 1}))          # 화면 상태에 칸 더하기
   hooks.post(srv.STORE, "finish_job", lambda _o, jid, *a, **k: ...)             # 일이 끝난 뒤
   hooks.pre(srv.STORE, "finish_job", lambda jid, summary, path, result_text: {"summary": ...})   # 끝내기 앞에서 값 바꾸기
   hooks.post(worker_mod, "read_prompt", lambda text, name: text + "...")       # 지시문 덧붙이기
   ```
4. `plugins.py` 목록의 알맞은 자리(앞 조각의 결과가 필요하면 그 뒤)에 한 줄 넣습니다.
5. 설정 칸은 `config.part("이름")`, 켜고 끄기는 `config.switch(c, "갈래")` 로 읽습니다(`{"off": true}` 면 꺼짐).
6. `tests/이름_test.py` 를 만듭니다(아래 꼴).
7. 화면이 있으면 만들기 전에 [`docs/디자인.md`](docs/디자인.md) 를 읽고, 끝내기 전에 그 10절 점검표를 봅니다. 여백·글·색·부품·말이 모두 거기 정해져 있습니다.

## 시험

시험은 파일마다 따로 도는 스크립트입니다. 가짜 AI(`tests/fake_*.py`)와 임시 자료 폴더로 돌아 진짜 plop 과 Mac 설정을 건드리지 않습니다.

```
PLOP_RAM_GATE=0 python3 tests/smoke.py          # 하나
for t in tests/*_test.py; do PLOP_RAM_GATE=0 python3 "$t" >/dev/null || echo "실패 $t"; done   # 전부(한 번에 하나씩, 20분쯤)
```

- `verify_*_real.py`, `route_eval.py` 는 진짜 AI 를 부르는 확인용이라 평소에는 돌리지 않습니다.
- Mac 램이 빠듯하면 한 번에 하나씩만 돌립니다.

## 환경 변수

설정 파일에 같은 항목이 있으면 설정 파일이 먼저입니다.

| 이름 | 기본 | 뜻 |
| --- | --- | --- |
| `PLOP_DATA` | `data/` | 자료 폴더(설정·기록·열쇠) |
| `PLOP_CONFIG` | `<PLOP_DATA>/config.json` | 설정 파일 |
| `PLOP_SERVER_PORT` | 8787 | 시작 포트(쓰고 있으면 다음 번호) |
| `PLOP_WORK_DIR` | plop 폴더 세 칸 위 | 작업 폴더(work_dir) |
| `PLOP_PLAN_MODEL` · `PLOP_TALK_MODEL` · `PLOP_WORK_MODEL` | sonnet · sonnet · 기본 | 역할별 모델 |
| `PLOP_WORK_TIMEOUT` | 10800 | 일 하나의 최대 시간(초) |
| `PLOP_CLAUDE` · `PLOP_CODEX` · `PLOP_AGY` | 자동으로 찾음 | AI 실행 파일 자리 |
| `PLOP_RAM_GATE` | 1 | 0 이면 램 문지기를 끔(시험용) |

1.17.1 까지 쓰던 이름으로 넣어 둔 값도 그대로 읽습니다(`oldnames.py`).

## 알아 둘 점

- 여러 일을 함께 처리합니다(설정 `parallel`, 기본 10). 한도가 거의 차면 한 번에 하나씩만 합니다.
- 물음과 잡담은 일 목록에 올리지 않고 바로 답합니다. 맡기는 일만 목록으로 갑니다.
- 사용 한도에 닿으면 그 일을 줄에 되돌려 두고, 풀리면 하던 데서 이어 하거나 다른 AI 가 넘김 파일로 이어받습니다.
