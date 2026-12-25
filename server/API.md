# 플롭 서버 API 약속 (v1.4)

화면, 아이폰 단축어, 주간 보고가 플롭 서버와 맞추는 약속입니다. 화면 쪽 약속은 `플롭-기능조각.md`의 "API 약속 v1"과 같고, 여기에는 거기에 없는 세부와 안쪽 통로를 더했습니다. 바꿀 때는 이 문서를 먼저 고치고 맨 아래 "바뀐 기록"에 한 줄 남깁니다.

- 자리: Mac mini `~/Work/_AI작업실/projects/plop`
- 주소: `http://127.0.0.1:8787` (Mac 안에서만 열림). 8787이 쓰는 중이면 8788부터 차례로 열고, 실제 번호를 `plop/data/port`에 적습니다.
- 요청과 응답은 JSON, UTF-8. 오류는 `{"ok": false, "error": "쉬운 말 설명"}`과 알맞은 상태 번호(400, 401, 403, 404, 409, 413, 415, 500).

## 0. 잠금 규칙

- 서버는 `127.0.0.1`에만 엽니다.
- `Host` 머리글이 `127.0.0.1`, `localhost`, 또는 `plop/data/hosts.txt`(한 줄에 하나)에 적힌 이름이 아니면 403.
- POST는 `Content-Type: application/json`만 받습니다(아니면 415). `Origin`이 있는데 `Host`와 다르면 403. 다른 웹사이트가 몰래 요청을 보내는 것을 막기 위해서입니다.
- `/capture`의 단축어 키: `X-Plop-Key` 머리글이 오면 `plop/data/shortcut.key` 내용과 비교해 다르거나 파일이 없으면 401. 터널을 거쳐 온 요청(`Cf-Connecting-Ip` 있음)이 `from:"shortcut"`인데 키가 없어도 401. 서버는 키 파일을 읽기만 하고 출력하지 않습니다.
- `/internal/*`은 터널을 거쳐 온 요청(`Cf-Connecting-Ip`, `Cf-Ray`, `X-Forwarded-For` 중 하나라도 있음)이면 403.
- 받은 글 내용은 서버 로그에 남기지 않습니다.

## 1. 화면이 쓰는 주소

```
GET  /            plop/web/index.html(web/page.html 과 조각에서 page.py 가 지은 것)을 내보냄. 맨 앞에 <script>window.PLOP_API=""</script> 한 줄을 붙임
GET  /state       { jobs, asks, done, usage, talk, mine, worker, engines, agents, msgs }
GET  /events      text/event-stream. 연결 직후와 바뀔 때마다  event: state / data: {전체 state}
GET  /events?pulse=1  웹용. 첫 state 직후와 25초 동안 다른 이벤트가 없을 때 event: pulse / data: 25 (초).
                       기존 /events 는 유휴 상태에서 SSE 주석만 보낸다. 첫 state를 받아야 연결 복구로 본다.
GET  /events?part=1   바뀐 칸만. 첫 소식은 전체 state 이고, 그 뒤로는 event: part / data: {"set": {칸: 값}, "gone": [없어진 칸]}
                       받은 state 에 set 을 얹고 gone 을 지우면 전체 state 와 같다. pulse=1 과 함께 쓸 수 있다.
                  25초마다 빈 주석 한 줄(":")로 연결 유지
POST /capture     {text, from:"hub"|"shortcut"}  →  {parts:[{id, raw, title, cat}]}
POST /ask/:id     {allow:true|false, note?}      →  {ok:true}   (이미 답했거나 만료된 카드면 409)
POST /asks/selected {ids:[양의 정수…], allow:true|false} → {decided:[이번에 처리한 번호…]}
  화면에 표시했던 번호와 지금 대기 중인 번호의 교집합만 처리한다. 빈 배열은 0건, 누락·잘못된 값은 400.
  Mac 직접 확인, 키, 올리기, 고르기, 시작 전 브리프는 개별 응답만 받는다. 종전 일괄 API는 그대로 둔다.
  기한이 지난 확인은 정기 만료 처리 전이라도 답할 수 없다. 동시 응답의 경우 먼저 처리된 답 하나만 반영한다.
  단일 응답의 ok가 true이거나 일괄 응답의 decided에 번호가 있을 때만 성공으로 표시한다.
  409를 받으면 해당 항목만 닫는다. 전송 실패나 불완전한 응답에는 입력을 보존하고 목록을 다시 확인한다.
POST /order       {ids:[...]}                    →  {ok:true}
GET  /health      {ok, version, api, worker:"idle"|"busy"|"paused", claude:"found"|"missing"}
```

### state

```
jobs:  [{ id, raw, title, cat, step, plan:[{t, who, s}], result?:{summary, path}, waiting?, failed?, error? }]
        배열 순서 = 처리 순서 (지금 하는 일이 맨 앞)
        step  0 받음(Claude 가 문구를 다듬는 중), 1 정리(차례 기다림), 2 작업, 3 검토, 4 끝
        plan  s: "d" 끝남 / "c" 지금 / "w" 기다림
        waiting:true  확인 카드의 답을 기다리느라 멈춰 있음
        failed:true   실패해서 멈춤. error 에 쉬운 말 이유. (POST /jobs/:id/retry 로 다시)
        끝난 일은 step 4 로 8초쯤 남았다가 jobs 에서 빠지고 done 에 올라갑니다.
asks:  [{ id, kind, title, what, from, mac? }]   먼저 온 것부터
        kind  "파일" | "명령" | "설치" | "보내기" | "Mac에서 직접"
        mac:true  Mac 앞에서만 처리할 수 있는 것. "Mac에서 눌렀어요"는 POST /ask/:id {allow:true}
done:  [{ title, at:"HH:MM", day:"YYYY-MM-DD", cat, path?, summary? }]   최근 것부터 30개. 시간은 Mac 지역 시간
usage: { week, five, gemini, days:[7], weekReset?, fiveReset?, est? }
        week, five  Claude 한도 사용 비율 0~100. Claude Code 가 알려 준 적이 없으면 null
        weekReset, fiveReset  한도가 새로 시작되는 시각 (ISO, Mac 지역 시간)
        gemini  플롭이 맡긴 일에서 오늘 Gemini 를 부른 횟수
        days    6일 전부터 오늘까지 끝낸 일 수
        est:true  비율이 10분 넘게 지난 값일 때
```

### /capture 의 동작

- 받은 말은 대화 AI 가 앞 대화와 맡긴 일까지 읽고 가릅니다(아래 "물음과 일 가르기"). 답은 바로 오고 `parts` 는 비어 있으며 `talk {id, reply_id}` 와 `route {to: "pending"}` 이 붙습니다. 갈 곳은 `event: route` 로 옵니다.
- 일로 넘어간 말은 뒤에서 나누는 AI 가 나누고 다듬습니다. 이때 일은 `step 0` 이고, 끝나면 `/events`로 `title`, `cat`, `plan`이 고쳐져 오고 `step 1`이 됩니다. 나눈 개수가 다르면 일이 늘거나(새 id) 줄 수 있습니다(합쳐진 일은 jobs 에서 빠짐).
- `mode: "task"`(맡기기)로 보낸 말, 예약과 바깥 신호, 쓸 대화 AI 가 없을 때(설치 전, 모두 한도, 내 컴퓨터의 모델뿐)는 낱말 규칙(`rules.py`)이 바로 나눠 `parts` 를 돌려줍니다.
- `text`에 별도 글자 수 제한은 없습니다. 긴 글은 한 덩어리로 접수하고 원문을 보관합니다. 첨부를 포함한 요청 전체는 100MB까지, 한 번에 일 8개까지입니다.
- `rid`는 영문·숫자·밑줄·하이픈으로 이루어진 8~64자의 선택 번호입니다. 앱은 `ios-…`, 웹은 `web-…`를 사용합니다. 응답을 못 받으면 같은 번호와 같은 본문으로 다시 보냅니다. 같은 번호의 요청이 처리 중이면 최대 60초 기다립니다.
- 같은 plop 의 `plop.db`에 최근 300건의 번호, 본문 지문과 응답을 저장합니다. 재시작 뒤에도 같은 요청은 저장한 응답을 돌려줍니다. 첨부 원본은 이 표에 보관하지 않습니다. 처음 요청의 입력 검증이 실패하면 같은 번호로 고쳐 보낼 수 있습니다.
- 내용이나 첨부 순서가 바뀌었거나 접수 도중 서버가 멈춰 결과가 불확실하면 HTTP 409를 돌려줍니다. 이때 목록에서 실제 접수 여부를 먼저 확인합니다. 번호가 없거나 유효하지 않은 기존 요청과 보관 범위를 지난 요청에는 중복 방지가 적용되지 않습니다.
- `files` 의 영상(`video/mp4`·`video/quicktime`·`video/x-m4v`, 하나 70MB, 요청 전체 100MB): 받으면 `videoshot.swift` 로 장면 4장과 길이·크기·찍은 때를 뽑아 `첨부/날짜/…-영상기록.md` 에 남기고 **원본은 바로 지웁니다**. 열 수 없는 영상은 415. 앱은 보내기 전에 960×540 mp4 로 줄입니다(플롭-238).

### 물음과 일 가르기 (v1.1)

받은 말은 말투가 아니라 무엇이 있어야 끝나는지로 가릅니다. 대화 AI 가 앞에서 나눈 말, 맡긴 일, 붙은 것까지 읽고 정합니다(`prompts/talk.md` 의 [가르기], 2026-12-23 부터. 그 전에는 낱말 규칙이 먼저 갈랐습니다).

- **글로 답하면 끝나는 말**: 그 자리에서 답합니다. 소식·날씨처럼 찾아야 아는 것도 지금 찾아서 답합니다.
- **무엇이 되어 있어야 끝나는 말**: 일로 넘깁니다. 넘길 일이 여럿이면 여러 줄로 넘기고, 말풍선에는 "~할게요" 한 문장이 남습니다.
- **섞인 말**("~되나? 되게 해 줘"): 답하고 이어서 넘깁니다.
- **적어 둘 말**(사용자가 몸으로 할 일): 날짜가 있으면 일정, 없으면 메모로 적습니다.
- 화면에서 직접 정하고 싶으면 요청에 `mode: "ask"`(물어보기) 또는 `mode: "task"`(맡기기)를 넣습니다. 없으면 자동.
- 끄기: 설정 `talk_front: false` 면 예전처럼 낱말 규칙이 가릅니다. 대화 AI 가 모두 쉬는 동안에도 규칙이 가릅니다.

```
POST /capture   {text, from, mode?}  →  {parts:[...], talk?:{id, reply_id}}
POST /talk/new  {}                   →  {ok:true}      새 대화로 시작(앞 대화 맥락을 잇지 않음)

state.talk: [{ id, role:"me"|"hub", text, at:"HH:MM", day, done, failed? }]   오래된 것부터 최근 30개
             done:false 는 답이 아직 써지는 중

/events 의 새 알림:
  event: talk
  data: { id, text, done, failed? }     id 는 reply_id. text 는 지금까지 쓰인 답 전체(덧붙일 조각이 아님). 0.2초쯤마다 옴
```

- 실제 Mac 에서 잰 값: 첫 글자까지 1.2~1.5초, 짧은 답은 2~4초에 끝남.
- 30분 안에 이어 물으면 앞 대화를 기억합니다.
- 대화는 읽기와 인터넷 찾기만 할 수 있고 파일을 만들거나 고치지 않습니다. 일 처리 줄과 따로 돌아서, 일이 돌고 있어도 바로 답합니다.
- 한도에 닿았거나 답하지 못하면 `failed:true` 와 쉬운 말 이유가 `text` 에 옵니다.

### 한도에 닿은 일 (v1.1)

일하다 Claude 사용 한도에 닿으면 실패로 두지 않고 `step 1` 로 되돌려 기다렸다가, 한도가 풀리는 시각에 하던 데서 이어 합니다. 기다리는 동안 다른 일도 시작하지 않습니다.

### 일정·메모로 간직하기와 확인할 것 (2026-12-17)

체크해서 지우는 할 일 목록은 없습니다. 사람이 직접 할 일("내일 3시 치과")을 적으면 날짜가 있는 것은 일정, 없는 것은 메모로 갑니다(`keep.py`).

```
대화 AI 가 답에 "[적어 두기] 내용" 줄을 쓰면(prompts/talk.md) 그 줄을 떼어 같은 길로 간직하고 어디에 적었는지 답에 붙임. "[적어 두기] 메모: 내용"은 날짜가 들어 있어도 메모
POST /capture        응답 parts[] 에서 간직한 조각은 AI 일이 아니라서 jobs 에는 없음. mode:"task" 로 보내면 가르지 않고 모두 AI 일로
state.today, GET /days   plop 일정은 agents[] 의 {agent:"plop", label:"일정", events:[{title, time?, sched}]}. 지우기·고치기는 /schedule/:sched
state.mine:          [{ id:"m12", title, from?, job?, note?, kind:"check", done, at?, day? }]   plop 이 확인을 부탁한 것(시안 고르기 포함)만
state.worker:        "idle" | "busy" | "paused"
state.done[]:        id(일 번호)가 붙음. GET /jobs/:id, POST /jobs/:id/followup 에 씀
POST /mine/:id       {done:true|false} → {ok:true}        (없으면 404)
POST /mine/:id/drop  {}                → {ok:true}
```

### /ask/:id

- `allow:false`와 함께 `note`(거절하며 남기는 말)를 주면 Claude 에게 그대로 전해집니다.
- 답이 없으면 30분 뒤 자동 거절되고 일의 기록에 남습니다.

### 한 번 허락하면 기억 (v1.3, 2026-11-26 사용자 결정)

- 확인 카드에서 허락하면 그 "종류"를 기억해, 같은 종류는 다음부터 카드 없이 통과시키고 일의 기록에 "기억한 허락"으로 남깁니다.
- 같은 종류의 기준: 터미널 명령은 프로그램과 하위 명령(예: `git push origin`), 설치는 무엇을 설치하는지까지, 바깥으로 보내기는 어디로 보내는지까지, 파일 고치기는 `~/Work` 아래 첫 폴더(또는 바깥이면 그 폴더), 웹 읽기는 사이트 주소.
- 기억하지 않는 것(매번 물음): Mac 보안 창이 필요한 일, sudo, 권한 바꾸기, 프로세스 끄기, 비밀 파일이 얽힌 명령. 지우기(rm)·비밀 파일 읽기·운영 서버 고치기는 지금처럼 카드 없이 그대로 막힙니다.
- 지우기는 하지 않습니다. 지워야 할 것은 `~/Work/_정리대기/` 로 옮기고 `이동기록.txt` 에 한 줄 남깁니다(옮기기도 처음 한 번은 물음).
- 거절과 자동 만료는 기억하지 않습니다.
- 읽기(v1.7): 작업 폴더 밖 파일 읽기(Read, Glob, Grep)는 "자리" 단위로 기억합니다. 자리는 `~/첫 폴더`, `~/Library/둘째 폴더까지`, `/tmp`, 그 밖은 앞의 두 단계. 터미널에서 읽기만 하는 명령(ls, cat, head, grep, find 등으로만 된 것)은 한 종류로 묶어 한 번 허락하면 다음부터 묻지 않습니다. 카드의 `what` 끝에 "허락하면 … 다음부터 묻지 않아요" 가 붙습니다. 비밀 파일 이름이 든 것, 결과를 파일로 쓰는 것, 운영 서버 폴더는 여기에 들지 않고 지금처럼 묻거나 막힙니다.

```
state.asks[]:  remember:true 가 붙은 카드는 허락하면 기억됨
POST /ask/:id  {allow:true, remember:false}   이번만 허락하고 기억하지 않기
GET  /remembered           {items:[{sig, title, what, count, day}]}   sig 가 "같은 종류"의 이름표, count 는 묻지 않고 통과시킨 횟수
POST /remembered/forget    {sig} 또는 {all:true}  →  {ok:true}       기억 지우기(다음에 다시 물음)
```

### /order

- `ids`에 적힌 순서대로 줄을 세웁니다. 적히지 않은 일은 그 뒤에 원래 순서대로. 지금 하는 일은 움직이지 않습니다.

## 2. 화면 약속 밖의 추가 주소 (써도 되고 안 써도 됨)

```
GET  /jobs/:id               {job:{...state의 job, status, body, result_text, notes:[{at,t}], runs:[...]}}
POST /jobs/:id/cancel        기다리는 일 또는 하는 일을 멈춤
POST /jobs/:id/retry         실패하거나 취소한 일을 다시 줄에 세움
POST /jobs/:id/followup      {text}  끝난 일에 같은 대화를 이어서 시킴 (맨 앞 순서)
POST /worker                 {action:"pause"|"resume"} → {worker}   다음 일을 시작하지 않게 멈춤/다시
POST /worker                 {action:"restart"} → {worker, restart:"pending"}   하던 일이 끝나면 서버를 다시 켬 (plopfix-334, 아래 '일 동시에 돌리기')
GET  /usage/detail?days=7    {days:[{date, runs, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens,
                              duration_ms, cost_usd_equiv, gemini}], totals, top_jobs, limit_last_seen}
POST /usage/refresh          {clear_cooldown?:true, engine?} → {ok, cleared:{engines, models, paused}, refreshed, refreshing, usage}
                              쿨다운(엔진·모델 한도 대기)과 한도 일시정지를 풀고 aiusage.refresh() 를 강제로 호출함
```

`cost_usd_equiv`는 Claude Code 가 알려 주는 참고값(종량제였다면 이 정도)이며, 구독이라 실제 청구는 없습니다.

## 3. 안쪽 통로 (Mac 안의 다른 조각용, 127.0.0.1 전용)

```
POST /internal/asks              확인 카드 올리기 → {id}
       {kind, title, what, from, mac?, job_id?, timeout?}
       timeout: 초. 생략하면 1800(30분), 0 이면 만료 없음
GET  /internal/asks/:id          {id, status:"pending"|"allowed"|"denied"|"expired", note}
       ?wait=25 를 붙이면 답이 날 때까지 최대 25초(최대 60) 붙잡음
POST /internal/jobs              일 등록(나누기 없이 바로 줄에) → {id}
       {raw, title?, cat?, body?, plan?:[{t, who}]}
POST /internal/jobs/:id          일 고치기 {title?, cat?, step?, plan?} → {ok:true}
POST /internal/jobs/:id/finish   일 끝내기 {summary, path} 또는 {ok:false, error} → {ok:true}
POST /internal/done              끝낸 일 알림 {title, cat?, path?, summary?} → {ok:true}  (at, day 는 서버가 지금 시각으로)
POST /internal/usage             사용량 써넣기 {week?, five?, weekReset?, fiveReset?(초 단위 시각), gemini_add?} → {ok:true}
```

`/internal/asks`에 `{job_id, tool_name, tool_input}`을 보내면(승인 중계 `approve.py`가 씀) 서버가 카드 문구를 일상어로 만들어 올립니다.

## 4. 일이 처리되는 방식 (참고)

1. 글이 오면 규칙으로 바로 나누고, 이어서 `claude -p`(구독 로그인, 도구 없음, 가벼운 모델)로 다시 나누고 다듬습니다.
2. 일꾼이 줄에 선 일을 한 번에 열까지(설정 `parallel`) 꺼내 저마다 따로 `claude -p`를 `~/Work`에서 실행합니다. `~/Work/CLAUDE.md`와 `~/Work/.claude/settings.json`의 규칙이 그대로 적용됩니다. 프로젝트 폴더로 들어가 실행하지 않는 이유는 그래야 금지 규칙이 빠지지 않기 때문입니다.
3. 규칙상 "물어볼 일"은 Claude Code 가 `--permission-prompt-tool`로 `approve.py`를 부르고, 플롭이 확인 카드의 답을 돌려줍니다. "금지"는 카드 없이 그대로 막힙니다.
4. 결과는 `_AI작업실/drafts/플롭-<번호>-<제목>` 파일로 남고, 요약과 경로가 `done`에 올라갑니다.
5. 종량제 API 키와 타사 로그인 프록시는 쓰지 않습니다. 서버는 `ANTHROPIC_API_KEY` 같은 환경 변수를 지우고 Claude 를 띄웁니다.

## 5. 엔진, 메신저, 조작판 (v1.4)

전체 그림은 `docs/구조.md`, 에이전트 붙이는 법은 `docs/에이전트-붙이기.md`. 아래는 모두 더해진 것이고, 앞의 약속은 그대로입니다.

### state 에 더해진 것

```
jobs[].engine     이 일을 하고 있는(했던) 엔진 이름. 예: "claude", "gemini", "local". 시작 전에는 없음
jobs[].plan[].who 그 단계를 맡은 엔진의 보이는 이름. 예: "Claude", "Gemini", "Gemma"
talk[].engine     그 답을 쓴 엔진 이름 (role:"hub" 인 것만)
engines: [{ name, label, type, auth:"subscription"|"key"|"local", ok, roles:["plan","talk","work"], cool?:"YYYY-MM-DDTHH:MM" }]
          ok:false 는 이 Mac 에 없거나 꺼져 있음. cool 은 한도에 닿아 그 시각까지 뒤로 미뤄 둠
agents:  [{ id, label, unread, waiting, online, last?, typing?, commands?:[{cmd, desc}] }]
msgs:    [{ id, agent, from:"agent"|"me", kind:"info"|"report"|"alert"|"ask"|"say"|"reply", text, at:"HH:MM", day,
            options?:["네","아니요"], waiting?:true, status?:"answered"|"expired", reply_to?, unread? }]   오래된 것부터 최근 60개
usage.engines: { 이름: { runs, tokens } }   오늘 플롭이 엔진별로 쓴 횟수와 토큰
```

`/events` 의 새 알림: `event: msg` (data 는 msgs 의 한 항목, 새 말이 올 때), `event: controls` (조작판 동작이 끝났을 때).
에이전트가 보낸 `text` 는 바깥에서 온 글이므로 화면에 넣을 때 글자 그대로(HTML 로 해석하지 않고) 넣습니다.

### 화면과 앱이 쓰는 주소

```
POST /capture            {text, from, mode?, engine?, to?}
                           engine: 이번 한 번만 맡길 엔진 이름. 함께 model(engines[].choices[].id), effort(low·medium·high·xhigh·max)도. effort 는 engine 없이 혼자 보내도 되고(맡을 AI 는 알아서), 맡은 모델에 없는 노력이면 바로 아래 것으로. 없으면 알아서, 고를 수 없는 값이면 400.  to: 에이전트 이름(그 에이전트에게 하는 말).
                           글이 "@이름 할 말" 로 시작해도 그 에이전트에게 갑니다. 이때 응답은 {parts:[], msg:{id, agent}}
POST /msg                {agent, text, reply_to?}   → {id}        에이전트에게 말하기
POST /msg/:id/reply      {option: 0} 또는 {text}    → {id}        물음에 답하기 (이미 답했거나 만료되면 409)
POST /msg/:id/read       {}                         → {ok}        해당 알림만 읽음 처리
POST /msg/read           {agent?}                   → {ok}        읽음 처리
GET  /msgs?agent=..&n=100                           → {msgs, agents}   한 에이전트와 주고받은 말 더 보기

GET  /engines            → {engines:[...], roles:{plan:[{engine, model}], talk:[...], work:[...]}, config_error?}
                           ?models=1 을 붙이면 켜져 있는 엔진의 모델 목록(models)도
POST /engines            {roles: {work: ["claude", "gemini:모델이름", "local"]}}   → 위와 같은 모양
                           역할별 순서를 바꿔 data/config.json 에 저장. 적은 역할만 바뀜. 모르는 엔진이면 400

GET  /controls           → {controls:[{id, label, state:"on"|"off"|"unknown", actions:[{id, label, confirm}], busy?, last?:{at, ok, text, action}, note?}],
                            llm_now:[{app, kind, task, detail?, done?, total?, since}]}
POST /controls/:id/:action   {}  → {ok, started}    뒤에서 실행하고, 끝나면 event: controls 로 알림. confirm:true 인 동작은 화면이 먼저 되묻기
GET  /health             engines: {이름: "ok"|"missing"}, config_error? 가 더해짐. claude 항목은 그대로
```

### 에이전트가 쓰는 주소 (Mac 안에서는 열쇠 없이, 터널로 오면 X-Agent-Key 필요)

```
POST /agent/send         {agent, text, kind?, label?, options?, wait?, ttl?, reply_to?, nid?}   → {id}
POST /agent/settle       {agent, nid}                                                     → {settled}
                         notif-1217 기다림 알림: kind alert + ttl + nid 로 보낸 알림은 기다림이 끝나면 settle 로 거둔다
                         (읽음, status "settled", 칸 log. 지우지 않음). 같은 nid 새 알림·ttl 지남도 거둠. 확인했어요(/msg/:id/read)는 같은 열쇠 경고 묶음 전체에
GET  /agent/reply/:id?wait=25                                                             → {status, text?, option?}
GET  /agent/inbox?agent=..&after=..&wait=25                                               → {msgs:[{id, text, reply_to, option}], next}
POST /agent/typing       {agent, on}
POST /agent/commands     {agent, label?, commands:[{cmd, desc}]}
```

## 바뀐 기록
- 2026-12-23 fast5-1223 바뀐 칸만 받는 `/events?part=1`, 받은 말은 대화 AI 가 앞 대화까지 읽고 가름(`talk_front`), `[보여주기] 찾기:`·`웹 사진:`, 모델 자리에 목록. 맨 아래 "빠르게, 맥락으로 알아듣기" 참고.
- 2026-11-27 v1.11.1 꺼질 때(SIGTERM) 하던 AI 도 함께 끄고, 다시 켜지면 하던 대화가 있는 일은 처음부터가 아니라 이어서 함(시스템 점검에서 찾은 것). 약속은 그대로.
- 2026-11-27 v1.11 큰 일을 미션으로 나누기와 함께 논의(jobs[].kind·missions·council, /engines 의 route.missions·council, pick.by 에 project·review). 맨 아래 v1.11 참고.
- 2026-11-27 v1.10 AI 능력 카드로 고르기(engines[].card·record, /engines 의 cards·route.learn, jobs[].rate, /jobs/:id/rate, pick.by 에 can·level·learn·none). 맨 아래 v1.10 참고.
- 2026-11-27 v1.9 부탁마다 가장 잘할 AI 고르기(jobs[].pick, done[].pick, talk[].why, engines[].good, /engines 의 route). 맨 아래 v1.9 참고.
- 2026-11-27 v1.7 여러 일을 동시에(parallel), 읽기 허락은 자리별로 한 번만, /status.txt 와 현황 파일, 플롭 피드백(state.feedback, /feedback). 맨 아래 v1.7 참고.
- 2026-11-26 v1.4 엔진 바꿔 끼우기(engines, /engines, capture 의 engine), 메신저(/agent/*, /msg, state.msgs·agents), 조작판(/controls), 바깥 알림 통로, 설정 파일(data/config.json). Gemini·로컬 모델·ACP 엔진의 허락 요청도 같은 확인 카드와 같은 기억을 씀. 앞의 약속은 그대로.
- 2026-11-26 v1.3 한 번 허락하면 기억(asks[].remember, /ask 의 remember, /remembered, /remembered/forget), 지우기 대신 정리대기로 옮기기.
- 2026-11-26 v1.2 내가 할 일(state.mine, /mine/:id, /mine/:id/hand, parts[].mine), state.worker, done[].id.
- 2026-11-26 v1.1 물음은 바로 답하기(talk), /capture 의 mode, /talk/new, event: talk, 한도에 닿은 일 자동 이어 하기, state 에 talk 추가.
- 2026-11-25 v1 처음 작성. 화면 약속에 더한 것: job 의 waiting/failed/error, done 의 path/summary, /ask 의 note, /health, 2장과 3장.

## v1.5 (2026-11-26) 결과 파일 보기, 엔진별 사용량

- `GET /jobs/:id/file` : 끝난 일의 결과 파일을 그대로 돌려줌. `_AI작업실` 안의 파일만, 20MB 까지, 종류는 그림(png jpg gif webp svg), 글(md txt csv json html 은 모두 text/plain), pdf. 그 밖이거나 없으면 404. 비밀 파일 이름은 막음. 응답에 `Content-Security-Policy: sandbox` 가 붙음(그림은 img 로, 글은 fetch 로 읽어 쓰기).
- `state.done[].file` : 보여 줄 수 있을 때만 `{url:"/jobs/14/file", kind:"image|text|pdf", name:"파일이름"}`. 없으면 이 칸이 없음.
- `state.usage.engines` : 오늘 엔진별 `{이름:{runs,tokens}}` (플롭이 시킨 것만, 이름은 claude gemini codex local).
- `state.usage.enginesWeek` : 같은 모양으로 최근 7일.
- `state.usage.saved` : `{today:{runs,tokens}, week:{runs,tokens}, est:true}`. Claude 말고 다른 엔진이 대신 한 몫을 그대로 센 어림값(그 일을 Claude 가 했다면 썼을 양이 아니라, 다른 엔진이 실제로 쓴 양).

## v1.6 (2026-11-27) 결과 미리 보기 그림

- `GET /done/:id/thumb` (같은 것: `GET /jobs/:id/thumb`) : 끝난 일의 결과 파일을 작은 JPEG 로 돌려줌. 긴 변 600px, 100KB 아래, `image/jpeg`. 그림은 줄인 것, 글·html·pdf 는 첫 장. 처음 한 번 만들 때 1~3초 걸리고 그 뒤로는 저장해 둔 것을 줌. 출입 확인은 다른 GET 과 같음.
- 만들 수 없으면 404: 결과 파일이 없음, `_AI작업실` 밖, 비밀 파일 이름, 지원하지 않는 종류(v1.5 의 `/jobs/:id/file` 과 같은 조건).
- `state.done[].thumb` : 미리 보기가 될 때만 `"/done/14/thumb"`. 없으면 이 칸이 없음.
- `state.done[].shots` (plopfix-341) : 앱·웹 화면을 고친 일의 전후 실제 화면 `[{name:"홈", before:"/done/14/shot/0b?v=…"|null, after:"/done/14/shot/0a?v=…"}]`, 최대 4쌍. 없으면 이 칸이 없음. 이 칸이 있으면 `explain` 은 전후를 한 장에 붙인 그림(`/done/14/shots`, SVG), 원래의 설명 그림은 `diagram`, `thumb` 는 고친 뒤 화면이 된다. 글 결과의 `file.name` 은 확장자 없이 온다.
- `GET /jobs/:id` 의 `job.shots` : 끝난 일이면 같은 모양(plopfix-341).
- 전후 화면은 일하는 AI 가 `tools/appshot.mjs` 로 찍어 drafts 에 `플롭-번호-전-화면이름.jpg`, `플롭-번호-후-화면이름.jpg` 로 둔다.
- 움직임 영상(capture-1210)은 같은 도구의 `영상` 으로 찍어 `플롭-번호-영상-장면이름.mp4`. capture.py 가 일이 끝날 때 보고의 show_files 맨 앞에 넣어 결과 창 show 에 kind video(+ clip: true)로 나온다(일 하나에 셋까지, 딸린 미션 것 포함). 올리기 카드(need kind ship)의 show 에도 함께. 끄기 config capture {"off": true}.

## v1.7 (2026-11-27) 여러 일을 동시에, 읽기 허락 줄이기, 플롭 밖 현황, 플롭 피드백

여러 일을 동시에
- 줄에 선 일을 한 번에 열까지 함께 처리합니다(설정 `parallel`, 기본 10, 1 이면 예전처럼 한 줄). 그래서 `state.jobs` 에 step 2~3 인 일이 여럿일 수 있습니다. `state.worker` 는 하나라도 하고 있으면 `busy`.
- 엔진마다 동시에 맡는 수는 `engines.<이름>.max_parallel`(내 컴퓨터에서 도는 모델은 기본 1, 나머지는 10). 맡을 엔진이 꽉 찬 일은 기다리고 뒤의 일이 먼저 갑니다.
- 5시간 한도를 85%(설정 `parallel_save_at`), 이번 주 한도를 95% 넘게 썼으면 풀릴 때까지 한 번에 하나씩만 합니다.
- 함께 도는 일들에게는 서로의 제목을 알려 주어 같은 파일을 건드리지 않게 합니다.
- `POST /jobs/:id/cancel` 은 그 일만 멈춥니다. `/order` 는 아직 시작하지 않은 일의 차례만 바꿉니다.
- step 1(정리)은 이제 "차례를 기다림"일 때만 보입니다. 자리가 비어 있으면 0 에서 바로 2 로 갑니다.

플롭 밖에서 보는 현황
- `GET /status.txt` : 지금 하는 일, 기다리는 일, 확인 카드, 내가 할 일, 오늘 끝낸 일, 사용량을 사람이 읽는 글(text/plain)로 줍니다.
- 같은 글을 `<작업실>/플롭-현황.md` 에 적어 둡니다(바뀔 때마다, 적어도 5분에 한 번. 설정 `status_file`, 비우면 끔). 받은 글의 원문은 적지 않고 제목과 요약 한 줄까지만 적습니다.

플롭 피드백 (플롭 자체에 대한 의견)
- 받은 글이 플롭 자체(화면, 앱, 기능)에 대한 의견이면 일로 돌리지 않고 피드백으로 모읍니다. "피드백: …" 처럼 쓰면 규칙으로 바로, 그 밖에는 나누는 AI 와 답하는 AI 가 알아봅니다.
- `/capture` 응답에 `feedback:[{id,text}]` 가 붙고, `talk` 에 "플롭 피드백으로 적어 뒀어요" 가 올라옵니다. `parts` 에는 들지 않습니다.
- `state.feedback[]` : `{id, text, status:"new|taken|done", day, at, note?}` (끝난 것은 7일 동안).
- `GET /feedback` (`?status=new`), `GET /feedback.txt`, `POST /feedback {text, say?}`(화면에서 바로 남기기. say 가 참이면 대화에도 한 줄), `POST /feedback/:id {status?, note?}`(가져감·끝남 표시와 답).
- `POST /jobs/:id/feedback` : 이미 일로 올라간 것을 피드백으로 옮김(일은 그만두고 `{ok, feedback:번호}`). 되돌리려면 `POST /jobs/:id/retry`.
- 같은 내용을 `<작업실>/플롭-피드백.md` 에 적어 둡니다(설정 `feedback_file`).

## 사진·음성 첨부 (2026-11-27, 플롭의 AI 가 1.6.3 으로 만든 것. 1.7.0 에 들어 있음. 실제 전송 확인 전)

```
POST /capture  {text, from, mode?, files?:[{type, data, transcript?}]}  →  앞과 같고, 첨부가 있으면 files: 저장한 개수
```

- `type`: 무엇이든 됩니다(anyfile-1225). 모르는 종류는 `application/octet-stream` 과 `name` 으로 보내면 형식을 스스로 알아봅니다. 415 는 이제 없습니다.
- `data`: 파일 내용 base64(data: 머리 없이). 하나 70MB, 한 번에 10개, 요청 전체 100MB 까지(넘으면 413).
- `up`: 큰 파일은 `data` 대신 먼저 나눠 올리고 그 번호를 적습니다. `POST /upload {id?, name, type, size, at, data}` → `{id, got, done}`. 첫 조각은 `id` 없이 보내고, 그다음은 답의 `got` 을 `at` 으로 적어 이어 보냅니다. 조각 하나는 8MB 까지, 파일 하나는 2GB 까지. 끊기면 `data` 없이 물어 `got` 부터 이어 갑니다. 하루가 지나면 지웁니다.
- 이 기능이 있는지는 `/health` 의 `features` 에 `anyfile` 이 있는지로 압니다.
- `transcript`: 음성일 때 화면이 받아쓴 글(선택). 이 Mac 에는 음성 받아쓰기 도구가 없어서, 없으면 AI 는 소리 내용을 모릅니다.
- `files` 가 있으면 `text` 가 비어도 됨("첨부한 것을 보고 내용을 알려 줘" 로 채움).
- 저장 자리: `~/Work/_AI작업실/첨부/YYYY-MM-DD/HHMMSS-n.확장자` (받은 파일 이름은 쓰지 않음). 내용은 로그에 남기지 않음.
- 받은 글 끝에 `[첨부]` 덩어리(파일 경로, 받아쓴 글)를 붙여 AI 에게 줍니다. 맡기는 일은 일 처리 지시문 끝에, 물음은 바로 답하기에 붙습니다. 사진은 AI 가 Read 로 열어 직접 봅니다.
- 화면: 입력칸 왼쪽 + (사진·음성 파일 고르기), 마이크(녹음, 다시 누르면 멈춤). 사진은 화면에서 긴 변 2048px JPEG 로 바꿔 보냅니다(HEIC 도 이때 바뀜).
- 플롭 의견("피드백: …")에 붙인 첨부는 그 피드백 글 끝에 `[첨부]` 덩어리로 함께 적힙니다.
- `state.done[].file.kind` 에 `html` 이 생겼습니다(1.6.3): 미리 보기 그림은 페이지 모양으로 그리고, 화면은 코드 대신 그림과 요약을 보여 줍니다.


## v1.7.1 (2026-11-27) Mac 화면 주소

- `GET /health` 와 state(`GET /state`, `/events` 의 state)에 `links` 칸이 생겼습니다: `{"screen": "https://…", "vnc": "vnc://호스트[:포트]"}`.
- 값은 설정 파일(`data/config.json`)의 `links` 에서 읽습니다. `screen` 은 https:// 로 시작하는 주소만, `vnc` 는 vnc://호스트[:포트] 모양만 내려 줍니다. 맞는 값이 하나도 없으면 `links` 칸 자체가 없습니다.
- 화면은 칸이 없으면 "Mac 화면 보기"를 숨깁니다. 그 밖의 약속은 1.7.0 과 같습니다.

## v1.8 (2026-11-27) 허락 설정, 확인을 기다리는 일이 다른 일을 막지 않음

허락이 필요한 동작을 열네 가지 "종류"로 나누고, 종류마다 네 가지 방식 가운데 하나로 정한다.

| 방식 | 뜻 |
|---|---|
| `allow` 항상 허용 | 묻지 않는다. 일의 기록에는 "자동 허용"으로 남는다 |
| `remember` 처음 한 번만 묻기 | 허락하면 같은 것은 다음부터 묻지 않는다 |
| `ask` 매번 묻기 | 늘 카드로 묻는다 |
| `block` 금지 | 묻지 않고 거절한다. AI 에게는 그 동작 없이 이어 가라고 알려 준다 |

### GET /permissions

```
{"items": [{"id": "read_out", "label": "작업 폴더 밖 읽기", "desc": "한 줄 설명", "mode": "remember", "default": "remember",
            "modes": ["allow", "remember", "ask", "block"]}, …14개],
 "modes": [{"id": "allow", "label": "항상 허용"}, {"id": "remember", "label": "처음 한 번만 묻기"}, {"id": "ask", "label": "매번 묻기"}, {"id": "block", "label": "금지"}],
 "presets": [{"id": "careful", "label": "자주 묻기", "desc": "…"}, {"id": "normal", "label": "보통", "desc": "…"}, {"id": "free", "label": "적게 묻기", "desc": "…"}],
 "preset": "normal",            // 지금 값이 어느 묶음과 똑같으면 그 이름, 하나라도 다르면 null
 "fixed": [{"label": "작업 폴더 안 읽기", "mode": "allow", "desc": "…"}],   // 바꿀 수 없는 것 (보여 주기만)
 "ask_wait_min": 60,            // 확인 카드의 답을 기다리는 시간(분, 5~170)
 "remembered": 12}              // 기억해 둔 허락의 수 (목록은 GET /remembered)
```

- `items` 는 화면에 보일 차례대로 온다. 종류마다 `modes` 에 든 방식만 고를 수 있다. (지우기는 금지·매번 묻기만, Mac 설정 바꾸기·운영 서버 폴더·비밀 파일은 매번 묻기·금지만)
- 종류 이름(`id`): `read_out` `write_shop` `write_work` `write_out` `command` `web` `tools` `apps` `send` `install` `system` `servers` `secret` `delete`

### POST /permissions

`{"preset"?: "careful"|"normal"|"free", "modes"?: {"종류": "방식", …}, "ask_wait_min"?: 숫자, "forget"?: true}` → 바뀐 뒤의 GET /permissions 와 같은 모양.

- `preset` 을 주면 열네 가지를 그 묶음으로 한꺼번에 바꾼다. `modes` 는 적은 종류만 바꾼다. 둘을 같이 주면 묶음을 먼저 넣고 그 위에 `modes` 를 덮는다.
- 고를 수 없는 방식이나 모르는 종류면 400 과 `error`(쉬운 말).
- `forget: true` 는 기억해 둔 허락을 모두 지운다. (하나씩 지우는 것은 예전대로 POST /remembered/forget)
- 바꾼 값은 `data/config.json` 의 `permissions`, `ask_wait_min` 에 적히고, 2초쯤 뒤부터 새로 오는 허락 요청에 쓰인다. 이미 떠 있는 카드는 그대로다.

### state.asks[] 에 더해진 것

- `cat`: 이 카드가 어느 종류인지 (`GET /permissions` 의 `items[].id`). 카드에서 "이 종류는 다음부터 묻지 않기" 같은 단추를 만들 때 `POST /permissions {"modes": {cat: "allow"}}` 로 쓸 수 있다.
- `why`: 왜 묻는지 한 줄 (쉬운 말). 없을 수도 있다.
- `left_min`: 이만큼(분) 지나면 답이 없는 것으로 치고 그 동작만 건너뛴다.
- `what` 에는 도구 이름 대신 쉬운 말이 온다. 화면·브라우저를 다루는 도구는 "크롬 창에서 화면 안의 값을 읽거나 바꾸려고 해요" 처럼 온다.
- `mac: true` 는 이제 Apple 보안 창이 뜨는 동작(열쇠고리, 개인정보 보호 설정)에만 붙는다. 브라우저·화면 조작 도구, 앱 열기, AppleScript 는 `mac` 없이 오고 기억할 수 있다(`remember: true`).
- 터미널 명령 카드의 `title` 이 종류에 맞게 달라진다: "작업 폴더 밖을 읽어도 될까요", "Mac 설정을 바꾸거나 프로그램을 꺼도 될까요", "지워도 될까요" 등. `kind` 는 예전 다섯 가지 그대로다.

### 무엇이 달라졌나

- 이어 붙인 명령(`a && b | c`), 반복문, `$( )` 가 섞인 명령도 안에서 실제로 실행되는 프로그램을 모두 찾아 종류를 정한다. 예전에는 이런 명령이 모두 "기억할 수 없는 명령"이라 매번 물었다.
- 프로그램 실행은 프로그램마다 기억한다(`python3`, `git commit`, `npm run`). 인자와 폴더가 달라도 같은 프로그램이면 다시 묻지 않는다. 한 명령에 프로그램이 여럿이면 아직 허락받지 않은 것만 묻는다.
- 돌려서 하는 것도 같은 종류로 본다: `find -exec rm`, `xargs rm`, 코드 안의 지우기(`python3 -c "…rmtree…"`), `git reset --hard` 는 지우기. 주소에 파일 내용을 끼워 넣은 `curl` 은 보내기. `ssh` 는 매번 묻는 보내기.
- 플롭 자신을 건드리는 것은 늘 "Mac 설정 바꾸기"로 묻는다: 플롭의 주소로 무언가를 보내는 명령(읽기는 제외), 플롭 폴더의 코드와 설정 파일 고치기. 플롭의 `data/config.json` 은 읽기여도 비밀 파일로 본다. AI 가 허락 설정을 스스로 바꾸지 못하게 하려는 것이다.
- 집 폴더의 점 파일(`~/.zshrc`), 자동 실행 등록(`~/Library/LaunchAgents`), `.claude/` 설정, 시스템 폴더를 고치는 것도 "Mac 설정 바꾸기"다.
- 무엇을 하는지 읽어 낼 수 없는 명령(`eval`, 코드 안에서 다른 명령을 부르는 것)은 어떤 설정에서도 묻지 않고 넘어가지 않는다.
- 금지로 둔 종류는 카드 없이 바로 거절되고, `POST /internal/asks` 의 답에 `status: "denied"` 와 `message`(AI 에게 줄 말)가 함께 온다. 묻지 않고 통과한 것은 `status: "allowed"` 가 바로 온다. 카드가 뜬 것은 `status: "pending"`, `wait_min`.
- 확인 카드의 답을 기다리는 일은 "한 번에 처리할 일의 수"에 들지 않는다. 그동안 다음 일이 시작된다(전체는 `parallel` 의 두 배까지).
- 답을 기다리는 시간이 30분 고정에서 `ask_wait_min`(기본 60분)으로 바뀌었다. 지나면 그 동작만 건너뛰고 일은 이어 간다. 건너뛴 것은 끝난 일의 요약 뒤에 "못 한 것: …" 으로 붙는다.
- 일을 하는 AI 의 지시문이 바뀌었다: 할 수 있는 것은 끝까지 하고, 고르는 것도 안전한 쪽으로 스스로 정한다. "내가 할 일"로 넘기는 것은 본인 로그인·인증·결제, 몸으로 가야 하는 일, 취향으로 고르는 마지막 선택, 실제로 바깥에 올리고 보내는 일뿐이다.
- 1.7 까지 기억해 둔 허락은 그대로 통한다. `data/auto-allow.txt` 가 `off` 이거나 설정 파일이 깨져 있으면 예전처럼 모두 묻는다.

## v1.8.1 (2026-11-27) 허락 설정의 설명 말씨

`GET /permissions` 의 `items[].desc`, `presets[].desc`, `fixed[].desc` 와 `state.asks[].why` 를 화면과 같은 "~해요" 말씨로 바꿨다. 항목과 값은 1.8.0 과 같다.

## v1.8.2 (2026-11-27) 눌러 보는 html 결과, 확인할 것에 일 번호와 한마디

- `GET /jobs/:id/file` 이 html 결과를 `text/html` 로 준다(그 밖의 글은 예전대로 `text/plain`). iframe 이나 새 창으로 바로 열면 페이지가 그려지고 페이지 안의 단추가 눌린다. 응답의 `Content-Security-Policy`:
  `sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline' https://cdn.jsdelivr.net https://fonts.googleapis.com; font-src data: https://cdn.jsdelivr.net https://fonts.gstatic.com; img-src data: blob:; media-src data: blob:; base-uri 'none'; form-action 'none'`
  - `allow-same-origin` 이 없어 페이지는 플롭의 쿠키, 저장소, 주소에 닿지 못한다. `connect-src` 가 없어 바깥으로 보내지 못한다. 바깥에서 받는 것은 글꼴과 글꼴 스타일뿐이다. 바깥 스크립트(CDN 의 라이브러리), 바깥 그림, 양식 보내기, 새 창은 막힌다.
  - 페이지가 `localStorage` 를 쓰면 막혀서 오류가 날 수 있다(값은 저장되지 않는다).
  - `fetch` 로 글만 읽던 쓰임은 그대로 된다.
- `state.mine[]` 에 `job`(이 할 일을 남긴 일의 번호. `done[].id` 와 같은 값)과 `note`(무엇을 어디서 보고 하면 되는지 한두 문장)가 더해졌다. 둘 다 없을 수 있다(사용자가 직접 적은 할 일, 한마디 없이 남긴 할 일). 예전 할 일은 제목이 같은 끝난 일을 찾아 `job` 을 채워 두었다.
- 일을 하는 AI 의 지시문: "내가 할 일: 할 일 | 한마디" 꼴로 남기고, 열어 보고 골라야 하는 것은 한 파일(되도록 html)에 모아 결과 파일로 남긴다.

## v1.9 (2026-11-27) 부탁마다 가장 잘할 AI 고르기

예전에는 설정에 적힌 순서의 첫 AI 에게 맡기고 안 되면 다음으로 넘겼다. 이제 일(work)과 물음(talk)은 내용을 먼저 보고 가장 잘할 AI 를 고른다.
순서는 그 일을 똑같이 잘할 때 누구 먼저인지와 넘길 차례로만 쓴다. 분석은 낱말 규칙과, 어차피 한 번 도는 나누기가 함께 적어 주는 한 낱말로 하므로 AI 를 따로 부르지 않는다. 자세한 것은 `docs/구조.md`.

### state 에 더해진 것

```
jobs[].pick   { engine, label, why, by, need? }   이 일을 맡은(맡을) AI 와 그 까닭. 줄에 설 때부터 있고, 시작하거나 넘겨받을 때 바뀔 수 있다
                engine  엔진 이름. 예: "gemini"        label  보이는 이름. 예: "Gemini"
                why     화면에 그대로 보일 한 줄. 예: "찾아보고 조사하는 일이라 Gemini에게 맡겼어요."
                by      어떻게 정했나: "rule"(낱말 규칙) "ai"(나누는 AI 의 판단) "order"(가릴 것이 없어 적힌 순서) "only"(맡길 AI 가 하나)
                        "user"(사람이 고름) "resume"(하던 대화 잇기) "local"(내 컴퓨터에서만 하는 분류) "save"(한도를 아끼려 양보)
                        "fast"(대화를 바로 답할 AI) "cool"(가장 맞는 AI 가 쉬는 중) "handoff"(앞의 AI 가 못 해서 넘겨받음) "wait"(모두 쉬는 중)
                need    일의 성격: research longread media code write files think simple big
done[].pick   { engine, label, why }              끝난 일을 누가 왜 맡았는지
talk[].why    그 답을 쓴 AI 를 고른 까닭 한 줄 (role:"hub" 인 것만, engine 과 함께)
engines[].good   ["찾아보고 조사하기", "긴 자료 읽기", ...]   이 AI 가 가장 잘한다고 보는 일 (최대 3개, 설정 화면용)
```

`POST /capture` 응답의 `parts[]` 에도 `pick` 이 온다(받자마자 누가 맡을지 보여 줄 수 있음). 나누기가 끝나면 바뀔 수 있으니 `state.jobs[].pick` 을 따른다.
`GET /jobs/:id` 의 `job.pick` 도 같다.

### 고르는 방식 보기와 바꾸기

```
GET  /engines   → { engines:[...], roles:{...}, route:{ mode:"best"|"order", save:"quality"|"balance"|"save" } }
POST /engines   { route: { mode?, save? } }        적은 것만 바뀜. roles 와 함께 보내도 됨. 틀린 값이면 400
```

- `mode`: `best`(기본) 부탁마다 가장 잘할 AI 를 고른다. `order` 예전처럼 적힌 순서대로.
- `save`: 한도 아끼기. `balance`(기본) 80% 넘게 쓴 AI 는 가벼운 일부터 양보. `quality` 양보하지 않음. `save` 50% 부터 양보.
- 화면의 "누가 먼저 할지"는 이제 "맡길 수 있는 AI 와, 똑같이 잘할 때 누구 먼저"라는 뜻이다.

### 그 밖에 달라진 것

- 글에 "제미나이로 조사해 줘", "클로드한테 맡겨 줘"처럼 AI 를 짚어 말하면 `/capture` 의 `engine` 을 준 것과 같다.
- 받아쓰지 못한 음성이 붙은 일은 직접 들을 수 있는 AI 를 먼저 고른다.
- 내 컴퓨터에서만 하기로 한 분류(`local_only_cats`)의 글은 나누기도 내 컴퓨터의 AI 에게만 맡긴다.
- 바로 답하기에서 AI 가 바뀌면 앞선 대화 몇 줄을 새 AI 에게 건네준다.
- 설정에 `route`, 엔진마다 `good` 이 더해졌다(`docs/설정.md`). 적지 않으면 기본값으로 돈다.

## v1.9.1 (허락: 잘못 묻던 것 고침, 카드의 "앞으로 묻지 않기")

- 인터넷에서 읽기만 하는 명령은 반복문, `case`, 적힌 값을 담은 변수(`for u in a b; do curl …/$u; done`, `name=x; curl …/$name`)가 있어도 `web` 으로 본다. 읽은 것을 `/dev/null` 에 버리는 것(`curl -o /dev/null`)은 파일 쓰기가 아니다.
- 그대로 `send`(매번 묻기)인 것: 주소에 다른 명령의 결과를 끼운 것(`$(cat 파일)`), 그 결과를 담은 변수, `read`·`export` 로 바뀐 변수, 파일 이름을 도는 반복문 변수, 값을 모르는 변수(`$USER`).
- `state.asks[].can_always`: `true` 면 그 카드에 "이런 일은 앞으로 묻지 않기"(그 종류를 `allow` 로 바꾸기)를 보여도 된다. 읽기, 작업실·작업 폴더 고치기, 프로그램 실행, 웹 읽기, 연결된 도구, 앱 다루기 카드에만 온다.
  바깥으로 보내기(`send`), 설치(`install`), 작업 폴더 밖 고치기(`write_out`), Mac 설정·운영 서버·비밀 파일·지우기 카드에는 오지 않는다. 이 종류들은 설정 화면에서만 바꾸게 하고, 카드에서는 `remember`(이 곳만 기억)까지만 권한다.

## v1.10 (2026-11-27) AI 능력 카드로 고르기, 결과로 배우기

1.9 는 "조사는 Gemini, 코드는 Claude"처럼 엔진 종류마다 정해 둔 점수표로 골랐다. 다른 AI 를 붙인 사람, 로컬 모델만 쓰는 사람에게는 맞지 않아 방식을 바꿨다.
AI 마다 능력 카드(사실)를 두고, 부탁에 필요한 것과 맞춰 보고, 그동안의 결과로 고친다. 1.9 의 약속(`pick`, `why`, `route.mode`·`save`, `good`)은 그대로다. 자세한 것은 `docs/구조.md`.

### GET /engines 에 더해진 것

```
engines[].card   { web, tools, see, hear, context, level, local, cost, model?, note?, good, src, evidence? }
                   web·tools·see·hear  true | false | null(모름)      인터넷 찾기 · 파일과 명령 · 그림 보기 · 음성 듣기
                   context  한 번에 읽는 양(천 토큰) 또는 null       level  1~5 (어려운 일을 어디까지 해내는가)
                   cost     "subscription" | "key" | "local"          local  내 컴퓨터 안에서만 도는가
                   good     ["research", "write", ...]                같은 조건이면 조금 더 쳐 주는 일의 종류 (이름은 cards.names)
                   src      { web: "default"|"auto"|"user", ... }     값이 어디서 왔나: 처음 값 · 스스로 알아냄 · 설정에서 고침
                   evidence [{ about?, text, url? }]                  처음 값의 근거 (있을 때만)
engines[].record { done, failed, up, down }                           최근 90일의 기록 (있을 때만): 끝냄 · 끝까지 못 감 · 좋아요 · 별로
route            { mode, save, learn }                                learn: 결과로 배우기 (기본 true)
cards            { names: { research: "찾아보고 조사하기", ... }, updated, status }   일의 종류 이름, 자료 파일(cards.json)의 날짜와 상태
```

### 카드 고치기, 배우기 끄기

```
POST /engines   { cards: { "<엔진 이름>": { level?, web?, tools?, see?, hear?, context?, note?, good? } } }
                  적은 것만 바뀐다. 값을 null 로 주면 그 항목만 되돌리고, 엔진 전체를 null 로 주면 고친 것을 모두 지운다.
                  level 1~5 정수, web·tools·see·hear true·false, context 양수(천 토큰), note 200자, good 은 일의 종류 목록.
                  틀리면 400. roles, route 와 함께 보내도 된다. 응답은 GET /engines 와 같다.
POST /engines   { route: { learn: false } }
```

### 끝난 일에 좋아요·별로

```
POST /jobs/:id/rate   { rate: 1 | -1 | 0 }     1 좋아요, -1 별로, 0 지우기. 끝난 일만(아니면 409). → { ok, rate }
state.jobs[].rate, state.done[].rate, GET /jobs/:id 의 job.rate     1 또는 -1 (남긴 것이 있을 때만)
state.done[].fresh   true = 끝났지만 아직 열어 보지 않음(화면은 '확인 전'으로 따로 그림). 열어 본 일·옛 기록에는 없음 (plopfix-196)
POST /jobs/:id/seen  {}   끝난 일을 열어 봤다. 그 일의 fresh 를 끈다. → { ok, changed }
```

그 일을 한 AI 의 그 종류 일 기록에 남아 다음에 고를 때 쓰인다. 같은 일에 여러 번 눌러도 마지막 것 하나만 센다.

### pick.by 에 더해진 값

```
"can"    꼭 필요한 것(인터넷, 그림, 음성, 긴 자료)을 할 수 있는 AI 라서
"level"  난이도에 맞는 AI 라서 (어려운 일은 더 잘 해내는 AI, 쉬운 일은 가벼운 AI)
"learn"  그동안 결과가 더 좋았던 AI 라서
"none"   꼭 필요한 것을 해낼 AI 가 하나도 없어, 그 가운데 가장 가까운 AI 에게
```

`why` 는 지금처럼 그대로 보여 주면 된다.

### 나누는 AI 가 적는 것

`need` 에 더해 `level`("easy"|"normal"|"hard")과 `uses`(["web","see","hear","long"] 가운데 꼭 필요한 것)를 적는다. 적지 않으면 낱말 규칙과 기본값으로 돈다.
누가 하면 좋을지는 나누는 AI 가 정하지 않는다.

### v1.10.1 (2026-11-27) 조사 자료로 채운 처음 값, 같은 AI 안에서 모델 고르기

- `cards.json` 의 처음 값을 모델별 조사 자료로 채웠다(근거는 `engines[].card.evidence[]` 의 `text`, `url`). 자료의 날짜와 한계는 `GET /engines` 의 `cards.updated`, `cards.status`.
- `pick.model`: 엔진 안에서 일에 맞춰 고른 모델 이름(있을 때만). `jobs[].pick`, `done[].pick`, `parts[].pick`. 예: Gemini 에 조사를 맡기면 `"gemini-4-carbon-medium"`.
- `card.good` 은 많이 앞서는 것부터 적힌 목록이다. 설정과 `POST /engines` 의 `good` 은 지금처럼 목록으로 보낸다.

## v1.11 (2026-11-27) 큰 일을 미션으로 나누기, 큰 AI 들이 함께 논의하기

큰 일 하나를 "프로젝트"로 보고 그 안에 미션 여러 개를 둔다. 미션마다 가장 잘할 AI 가 따로 맡고(서로 기다릴 필요가 없는 미션은 함께 돈다), 마지막 미션이 결과를 하나로 모은다.
함께 논의를 켜 두면 계획은 계획을 세운 AI 와 다른 큰 AI 가 한 번 고치고, 결과는 만든 AI 와 다른 큰 AI 가 한 번 검토한다. 고칠 것이 나오면 만든 AI 가 한 번만 고친다.
화면이 아무것도 바꾸지 않아도 된다: 프로젝트는 지금처럼 일 하나로 보이고, `plan`(단계 목록)에 미션이 한 줄씩 들어온다. 미션과 검토는 `state.jobs` 와 `state.done` 에 따로 나오지 않는다.

### 설정

```
GET  /engines 의 route   { mode, save, learn, missions, council }
                           missions  "off" | "big"(기본: 나누는 AI 가 큰 일로 본 것만) | "always"(나눌 수 있으면 언제나)
                           council   "off" | "big"(기본: 큰 일·고위험·어려움·주관 판단) | "always"(모든 일)
POST /engines            { route: { missions: "off", council: "always" } }     적은 것만 바뀐다. 틀린 값은 400.
```

- 글에 "나눠서 해 줘", "미션으로", "여러 AI 가" 라고 쓰면 큰 일이 아니어도 나눈다. "같이 논의해서", "서로 검토", "교차 검토", "다른 AI 한테 검토" 라고 쓰면 큰 일이 아니어도 함께 논의한다. (둘 다 설정이 "off" 면 하지 않는다.)
- 맡을 AI 를 직접 고른 일(`capture` 의 `engine`, 글에서 AI 를 짚은 것)과 내 컴퓨터에서만 하기로 한 분류의 일은 나누지도, 함께 논의하지도 않는다.
- 함께 논의는 등급 4 이상인 AI 가 둘 이상 있을 때만 한다. 검토를 맡을 AI 의 구독 한도가 95% 이상 찼으면 건너뛰고 까닭을 남긴다(`route.save` 가 `quality` 면 건너뛰지 않는다).

### 프로젝트가 된 일 (`state.jobs[]`, `GET /jobs/:id` 의 `job`)

```
kind      "project"                       (보통 일에는 없다)
plan      [{ t, who, s }]                 미션이 한 줄씩 (나누지 않고 검토만 붙은 일은 그 일의 단계 + "다른 AI 의 검토" 한 줄)
missions  [{ id, title, s, kind, who?, why?, model?, result?, error?, waiting? }]
            s       "w" 기다림 · "c" 하는 중 · "d" 끝 · "f" 멈춤
            kind    "mission" | "review"(다른 AI 의 검토)
            who·why·model   그 미션을 맡은 AI, 고른 까닭 한 줄, 고른 모델
            result  { summary, path }     끝난 미션의 결과
            error   멈춘 까닭               waiting  확인 카드의 답을 기다리는 중
council   { plan?, review? }              함께 논의한 기록 (있을 때만)
            plan    { by, changes }       계획을 함께 본 AI 와 고친 것 한두 문장(고친 것이 없으면 빈 글). 못 했으면 { skipped: "까닭" }
            review  { by, ok, notes, fix? }   검토한 AI, 통과했는가(true·false·null 모름), 고칠 것, fix: "w" 고치는 중 · "d" 고침 · "f" 고치다 멈춰 앞의 결과로 마무리
                    못 했으면 { skipped: "까닭" }
pick      미션 여럿: { label: "여러 AI", by: "project", why: "미션 3개로 나눠, ..." }      하나: 그 일을 맡은 AI 의 것 그대로
result    마지막 미션의 결과 (검토를 거쳤으면 요약 끝에 "· Gemini 검토 통과" 또는 "· Gemini 검토를 반영함")
```

- `GET /jobs/:id` 의 `runs[]` 에는 딸린 미션이 쓴 것도 함께 오고, 줄마다 `job_id` 가 붙는다. 미션 하나의 자세한 것은 `GET /jobs/<미션 id>` 로 본다.
- 미션이 하나라도 멈추면 프로젝트가 `failed` 로 보이고 `error` 에 "미션 「제목」: 까닭"이 온다. `POST /jobs/:id/retry` 는 끝나지 않은 미션만 다시 한다.
- `POST /jobs/:id/cancel` 은 딸린 미션을 모두 멈춘다. `followup` 은 끝난 프로젝트의 마지막 미션을 한 AI 가 하던 대화에서 잇는다. `rate` 는 마지막 미션을 한 AI 의 기록에 남는다.
- 미션이 묻는 확인 카드는 지금처럼 `state.asks` 에 오고 `from` 이 미션 제목이다. 프로젝트에는 `waiting: true` 가 붙는다.
- 검토하던 AI 가 멈추면 프로젝트를 멈추지 않고 검토 없이 마무리한다.

### pick.by 에 더해진 값

```
"project"  미션으로 나눈 프로젝트 (pick.engine 이 없다)
"review"   결과를 만든 AI 와 다른 AI 라서 검토를 맡음
```

### 나누는 AI 가 적는 것

큰 일이면 `missions: [{ title, body, need, level, uses, after: [먼저 끝나야 하는 미션 번호(1부터)] }]` 를 2~5개 적을 수 있다. 마지막 미션은 앞의 것을 모두 기다린다.
지시문은 `prompts/plan.md`(나누기), `prompts/council_plan.md`(계획 함께 보기), `prompts/review.md`(결과 검토).

## v1.11.2 (허락: 끄기 막기, 화면 누르기는 늘 묻기, 비켜 가는 길 막기)

- 종류가 15가지가 됐다. `GET /permissions` 의 `items[]` 에 `press`("화면 누르기와 글자 넣기", 고를 수 있는 값은 `ask`·`block`)가 더해졌다.
  화면을 다루는 도구의 누르기·글자 넣기·화면 안 코드 돌리기, `cliclick`, `osascript` 의 System Events click·keystroke 가 여기에 든다. 묶음(맡기기 포함)과 상관없이 매번 묻고 기억하지 않는다.
  화면 보기·찍기·페이지 열기·앱 열기는 그대로 `apps`. `state.asks[]` 의 `cat` 이 `press` 인 카드에는 `can_always` 가 오지 않는다.
- Claude 앱·claude 세션, 플롭 자신, 바깥 연결(cloudflared, tailscale, 화면 공유, ssh)을 끄거나 Mac 을 끄고 재우는 명령, 무엇을 끄는지 미리 확인할 수 없는 끄기(`kill $( )`, `xargs kill`, `pkill -u`, 코드 안의 `os.kill`)는
  설정과 상관없이 카드 없이 거절한다(기록의 `cat` 은 `system`, `note` 는 "설정에서 금지"). `kill 12345` 처럼 번호를 적은 것은 그 프로세스를 확인해 위에 들지 않으면 전처럼 `system` 으로 묻는다.
  이 명령 안에서 방금 띄운 프로그램을 끄는 것(`… & PID=$!; kill $PID`, `kill %1`)은 막지 않는다. 끄려면 설정 파일에 `"lifeline_guard": false`.
- 실행하는 스크립트 파일의 속도 본다(끄기, 플롭 자신 건드리기, 24시간 안에 쓴 스크립트의 지우기). 플롭 폴더를 상대 경로나 `cd` 로 건드려도, 플롭 포트만 적어도 플롭 자신으로 본다.
- 연결된 도구가 사실은 명령을 돌리거나 파일을 쓰거나 프로세스를 끄는 것이면(Desktop Commander 의 `start_process`, `write_file`, `kill_process` 등) 터미널 명령·파일 쓰기와 같은 규칙으로 본다.
- 로컬 모델과 Gemini(ACP)의 내장 도구도 플롭 폴더와 Mac 설정 자리에 쓸 때, 플롭 저장소를 읽을 때 같은 규칙으로 묻는다.

## v1.11.3 (확인 카드: 어느 일에서, 무엇을 하려고, 허용하면 어떻게 되는지)

사용자 요청(2026-11-28): "확인들은 정확히 어떤 작업에서 뭘 위해인지 친절하게 알려줘." 예전 항목(`kind`, `title`, `what`, `from`, `why`, `cat`, `left_min`, `remember`, `can_always`)은 그대로이고, `state.asks[]` 에 아래가 더해진다. 모두 없을 수 있다.

```
job:    { id, title, asked?, step?, part? }   어느 일에서. id·title 은 화면의 일 목록(state.jobs)과 같은 번호·이름.
                                              asked 는 처음 맡긴 말(120자), step 은 그 일의 지금 단계, part 는 미션으로 나눈 일일 때 그 미션 이름.
say:    "고친 것이 맞는지 시험을 돌려 보려고"   AI 가 적은 까닭(140자, 한 줄). AI 의 말이라 그대로 믿을 것은 아니다: "AI 의 말"이라고 가려 보일 것.
does:   ["설치: ffmpeg (Homebrew)", …]        플롭이 명령을 직접 읽어 낸 것(최대 4줄, 줄마다 110자). AI 가 뭐라고 적든 이것은 플롭이 본 사실이다.
if_yes: "허용하면 새 프로그램이 Mac 에 깔려요. 나중에 지울 수 있어요."
if_no:  "거절하면 이 동작만 건너뛰고, 나머지 일은 이어서 해요."
detail: "brew install ffmpeg"                 원래 명령 그대로(1500자). 접어 두었다가 "자세히"에서 보일 것.
```

- 권하는 카드 차례: (1) `job.title`(+ `job.part`, `job.step`) (2) `title` (3) `does` 를 줄로 (4) `say` 를 "AI 의 말"로 (5) `if_yes`, `if_no` (6) `why` (7) 접힌 `detail`. `does` 가 있으면 `what` 은 보이지 않아도 된다(같은 내용의 옛 모양).
- `does` 의 보기: "프로그램 끄기: Blender(번호 1234)", "지우기: build, dist", "깃 저장소에 올리기(push)", "인터넷 주소로 보내기: hooks.example.com", "늘 켜 둔 프로그램 다시 켜기: com.example.app", "스크립트 실행: tests/run.py", "새 파일 만들기: 글/a.md", "플롭 자신의 코드·설정·주소를 건드림".
- `POST /internal/asks` 로 글 카드를 올릴 때도 `say`, `if_yes`, `if_no` 를 함께 보낼 수 있다(300자).
- 바깥 알림(텔레그램 등)의 확인 글 첫 줄에 "'일 이름' 일에서 · AI 의 까닭 · 플롭이 읽은 첫 줄"이 붙는다.

### GET /acts?sec=300 (방금 한 동작들)

Mac 화면에 Apple 허용 창이 떴을 때 "어느 일에서 뜬 것 같은지"를 알려 주려는 주소. 지난 `sec` 초(10~3600, 기본 300) 동안 AI 들이 하려던 동작을 새것부터 12개까지.

```
{ "acts": [ { id, at: "13:05:12", ago_sec: 8, status: "allowed"|"pending"|"denied"|"expired", auto: true|false,
              does: [...], say?, mac?: true, job?: { id, title, asked?, step?, part? } } ],
  "running": [ { id, title, asked?, step?, part? } ] }
```

- `auto: true` 는 묻지 않고 지나간 것(항상 허용, 기억한 허락). `mac: true` 는 Apple 허용 창이 뜰 만한 동작.
- 허용 창 카드에는 `acts[0]`(가장 최근 동작)의 `job.title` 과 `does` 를 "이 창은 '일 이름'에서 뜬 것 같아요: …"로, 없으면 `running` 의 일 이름들을 보이면 된다. 짐작이라는 것을 말씨에 남길 것.

## v1.11.4 (2026-11-28) 램 문지기: 램이 모자라면 새 일을 기다리게

사용자 요청(2026-11-28): "램을 쓰다 보니 초과돼서 과부하 오는 상황을 사전에 막고 세션을 기다리게." 플롭은 새 일을 출발시키기 전에 이 컴퓨터의 램을 보고(`ramgate.py`), 모자라면 늦춘다. 하던 일과 다른 프로그램은 끄지 않는다. 화면은 고치지 않아도 그대로 돌고, 아래 항목을 보이면 "왜 안 시작하지?"에 답이 된다.

```
state.ram   (램이 넉넉하면 이 항목 자체가 없다. GET /health 에도 같은 모양으로 온다)
{ "state": "warn" | "crit",
  "text":  "램이 모자라 새 일을 한 번에 하나씩만 시작해요 (남은 램 1.8GB).",   그대로 보이면 되는 한 줄
  "avail_gb": 1.8,          바로 쓸 수 있는 램
  "since": "13:20" }        언제부터
```

- `warn`(모자람): 새 일을 한 번에 하나씩만 시작한다. `crit`(거의 없음): 새 일을 시작하지 않고 줄에 세워 둔다(`jobs[].status` 는 `queued` 그대로). 램이 돌아오면 저절로 이어 간다.
- 권하는 자리: 지금 하는 일 목록 위에 `text` 한 줄. 바뀔 때 `/events` 로 알림이 간다(기다리는 일이 있거나 화면이 상태를 읽을 때 잰다, 10초 간격).
- 현황 글(`/status.txt`, 작업실의 현황 파일)에도 같은 한 줄이 든다.
- 설정은 설정 파일에서만: `ram_gate`(끄기), `ram_need_gb`, `ram_max_wait_min`, `ram_check_sec` (docs/설정.md).
- 대화(바로 답하기)와 일 나누기는 늦추지 않는다. 늦추는 것은 일(미션·검토 포함)의 출발뿐이다.


## v1.11.5 (2026-11-28) 플롭을 고쳐 달라는 말은 바로 일로, 모델은 일에 맞게

사용자: "플롭에 맡기면 메모만 해 두고 미룬다", "작업 중인 게 어디 뜨는지 모르겠다", "모델을 일에 맞게, Fable 만 쓰지 말고 Fable 을 다 쓰면 Opus".

- **플롭 고치기 일**: 1.7 부터 플롭 자체에 대한 말(화면·기능·동작을 고쳐 달라)은 일로 돌리지 않고 피드백 목록에만 적었다. 이제 설정 `feedback_mode` 가 `job`(기본)이면 그 말을 바로 일로 올린다. 낱말 규칙·나누는 AI·바로 답하는 AI 어느 쪽에서 알아봐도 같다.
  - 일의 `body` 가 `[플롭 고치기] ` 로 시작한다. `/capture` 의 `parts[]` 에 `fix: true`. 미션으로 나누지 않는다.
  - 피드백 목록에도 남기되 `status: taken`, `note: "일 #N 로 바로 고치는 중"`.
  - 일하는 AI 는 플롭 코드 자리·사본 만들기·시험·직접 다시 켜지 않기 안내를 함께 받는다.
  - 확인 카드: 플롭 고치기 일에서 사용자가 플롭 코드 고치기(Edit·Write)를 한 번 허용하면, 같은 일의 플롭 코드(data/·점 파일 제외) 고치기는 다시 묻지 않는다(`note: 이 일에서 허락한 플롭 고치기`). 다른 일, data/ 는 그대로 묻는다.
  - 서버 코드를 고친 일은 끝맺는 말에 `다시 켜기: 필요` 를 쓴다. 플롭이 하던 일이 모두 끝나면 *.py 문법을 보고 `launchctl kickstart -k gui/<uid>/<launchd_label>` 로 스스로 다시 켠다(설정 `self_restart`, `launchd_label`). 문법 오류면 켜지 않고 대화에 알림.
  - 예전처럼 적어만 두려면 `feedback_mode: "note"`.
- **Claude 모델 고르기**: Claude 에 모델을 적지 않은 일은 분배표로 고른다(아래 "plop 분배표"). `pick.model` 에 보인다.
- **모델만의 한도**: Claude Code 가 `rate_limit_event`(`status: rejected`, `rateLimitType` 이 five_hour·seven_day 가 아닌 것) 나 "You've hit your Fable limit" 을 내면 Claude 전체가 아니라 그 모델만 풀릴 때까지 쉬게 하고 `ladder`(Fable → Opus → Sonnet) 의 다음 모델로 같은 일을 바로 이어 한다. 일 기록에 "Claude Fable 한도가 다 돼서 Opus 로 이어 합니다". 쉬는 모델은 `GET /engines` 의 `engines[].models_cool {모델: 풀리는 때}`, 다시 켜도 기억(kv `model_cool`).
- 시험: `tests/v1115_test.py`(24). `v17_test.py` 는 `PLOP_FEEDBACK_MODE=note` 로 예전 방식을 시험.

## v1.11.6 (2026-11-28) 플롭 밖에서 도는 AI 세션의 허락 요청도 카드로)

> 2026-12-23 바뀜: 사용자 결정으로 **카드는 더 이상 올리지 않는다.** 훅은 모두 맡기기로 바로 정한 허용·거절만 전하고, 사람이 정할 물음은 `pass` 로 그 AI 의 창에 맡긴다. 아래의 카드·`src`·기다림(`outside_wait_min`) 설명은 옛 기록이다. 설정 `"ai_hook_fixed": true` 면 대신 답하기를 늘 켜진 기능으로 보고 `state.notice.ai_hook` 을 비워 보내, 아이폰·Mac·웹 설정에서 "권한 요청" 스위치가 사라진다(훅은 그대로 걸려 있다).

사용자 요청(2026-11-28): "클로드의 모든 허용 등은 클로드 자체 세션으로 하는 것이더라도 플롭이 허용 및 승인할 수 있게", "클로드뿐 아니라 모든 AI 에서의 승인들을 플롭에서".

- 길: Claude Code 와 Codex 에는 허락을 물으려는 순간 바깥 프로그램을 부르는 자리(PermissionRequest 훅)가 있다. `tools/ai_hook.py --app claude|codex` 가 그 물음을 `POST /internal/asks` 에 `outside: {app, cwd, session, mode}` 를 붙여 올리고, 답을 기다렸다가 사람이 누른 대로 돌려준다.
- 플롭이 맡긴 일과 다른 점: **설정(묶음, 항상 허용, 기억한 허락)과 상관없이 늘 카드로 묻는다.** 플롭이 스스로 허용하는 일은 없다. `can_always`·`remember` 가 오지 않는다.
- 카드에는 `src: { app: "claude"|"codex", label: "Claude"|"Codex", where: "폴더 이름", cwd: "~/…", mode? }` 가 오고 `job` 은 없다. `from` 은 "Claude 세션 · 폴더 이름". `say`·`does`·`if_yes`·`if_no`·`detail`·`why`·`left_min` 은 다른 카드와 같다. 화면은 `src` 가 있으면 일 이름 자리에 "플롭 밖 · Claude 세션 · 폴더 이름"을 보이면 된다.
- 플롭에서는 정할 수 없어 그 AI 의 원래 물음 창(Mac 화면)에 맡기는 것(돌려주는 값 `status: "pass"`, 기록의 status 는 `passed`): Claude·플롭·바깥 연결·Mac 을 끄는 명령, 플롭 자신의 주소·폴더·설정을 건드리는 동작(카드를 스스로 누르는 길을 막는다), 고르거나 답하는 물음(AskUserQuestion, 계획 승인), 설정 `"outside_asks": false`.
- 카드는 묻는 세션이 살아 있는 동안만 남는다(훅이 25초마다 소식을 보내고, 75초 동안 소식이 없으면 거둔다). 답이 없이 `outside_wait_min`(기본 30, 최대 55분)이 지나거나 플롭이 꺼져 있으면 훅은 아무 말 없이 끝나고, 그 AI 가 Mac 화면에서 원래대로 묻는다.
- 플롭이 띄운 AI 에는 환경 변수 `PLOP_INSIDE=1` 이 붙어 훅이 비켜난다(플롭이 제 길 approve.py 로 이미 묻는다).
- 켜고 끄기: `python3 tools/ai_hook.py install|uninstall|status claude|codex`. `~/.claude/settings.json`(또는 `~/.codex/hooks.json`)의 `hooks.PermissionRequest` 에 한 줄을 넣고 뺀다. 고치기 전 파일은 `…bak-plop-날짜` 로 남긴다. status 는 켜짐이면 끝난 코드 0. Codex 는 새 훅을 처음 한 번 `/hooks` 에서 직접 믿는다고 해야 돈다.
  조작판(`controls`)에 넣는 보기: `{"id": "ask-claude", "label": "Claude 허락을 플롭으로 받기", "check": {"command": ["/usr/bin/python3", "<플롭>/tools/ai_hook.py", "status", "claude"]}, "actions": {"start": {"label": "켜기", "steps": [["/usr/bin/python3", "<플롭>/tools/ai_hook.py", "install", "claude"]]}, "stop": {"label": "끄기", "steps": [["/usr/bin/python3", "<플롭>/tools/ai_hook.py", "uninstall", "claude"]]}}}`
  **켜는 것은 사람이 한다.** AI 가 다른 AI(또는 자신)의 허락 설정을 바꾸지 않는다.
- 안 되는 것: Gemini CLI 는 허락을 묻는다는 알림만 낼 수 있고 바깥에서 허용을 돌려줄 수 없다. Claude 앱의 대화 창·클라우드 세션의 허용 단추, LM Studio 같은 앱 안의 단추도 바깥에서 누를 길이 없다(그 앱에서 누르거나, Mac 화면에 뜬 것은 Mac 허용 창 카드·화면 조종으로). 이 AI 들도 플롭에 맡긴 일로 돌 때는 예전부터 플롭 카드로 묻는다.
- 시험: `tests/v1116_test.py`.


## v1.12 (2026-11-28) 찾기 알아듣기, 가벼운 부탁은 대화로 바로, 세션 현황, 최근 스크린샷 붙이기

사용자(2026-11-28): "검색도 인식하게", "사진 찾아 달라는 간단한 작업에도 어떻게 반응할지 대비", "내 세션들이 어떻게 돌아가고 있는지 확인". 기획안에서 고른 것: 애매한 찾기는 바로 보여 주고 좁히기, Mac 에서는 작업 폴더·다운로드·데스크탑·문서만, 간단한 부탁은 파일 없이 대화로 바로, 세션 현황은 '지금' 화면에 한 줄(누르면 펼침), 메모리가 모자라면 알려 주기(닫기 단추 없음). 스크린샷은 Mac 사진 보관함과 아이폰 앱 둘 다.

- **문장 나누기**: 쉼표·마침표·"그리고"는 앞뒤가 모두 혼자 서는 부탁일 때만 가른다. "…한 줄로 답해 줘. 파일은 만들지 마."처럼 뒷말이 앞에 붙는 것은 한 덩어리.
- 2026-12-23 부터 아래의 찾기와 가벼운 부탁은 대화 AI 가 읽고 정한다(찾은 것은 `[보여주기]` 줄로, 말풍선의 `extra.find` 모양은 같다). `rules.find`·`rules.quick` 은 대화 AI 를 쓸 수 없을 때만 쓰고, 그때만 `/capture` 의 답에 `find`·`quick` 이 온다.
- **찾기**(`rules.find`): 한 가지 부탁이 찾아 달라는 말이면 일 목록에 올리지 않는다. `/capture` 의 답에 `find: {where, q, total?}`, `parts: []`, `talk`.
  - `where: file | photo` (Mac 의 파일·사진): AI 없이 바로 찾아 말풍선에 적는다(Spotlight, 없으면 폴더 훑기). 숨김 폴더·Library·node_modules·비밀 파일은 찾지 않는다.
  - `where: plop` ("저번에 기획한 거 어디 있어?"): 플롭이 끝낸 일 전체에서 찾는다. 없으면 대화 AI 가 답한다.
  - `where: web` ("검색해 줘", "알아봐 줘"): 대화로 바로 답한다(조사를 잘하는 AI 를 고르고, 일로 넘기지 않으며 끝에 출처).
  - "찾아서 표로 정리해서 줘"처럼 길게 할 것이 붙으면 보통 일로 간다.
- **말풍선에 딸린 것** `talk[].extra` (그 말풍선의 `/events` 의 `talk` 알림에도 `extra`):
```
{"find": {"where": "file"|"photo"|"plop", "q": "벽화 안내서", "total": 3, "places": ["작업 폴더", "다운로드", …],
          "items": [{"name", "where": "작업 폴더 › 벽화", "day": "오늘 13:05", "at": 초, "kind": "image|pdf|text|html|file", "size",
                     "url": "/found/<표>", "thumb"?: "/found/<표>/thumb"}],            plop 는 [{"id","title","day","summary"?,"path"?,"url"?: "/jobs/N/file"}]
          "chips"?: [{"label": "스크린샷만", "send": "스크린샷 찾아줘", "mode"?: "ask"|"task"}]}}   누르면 send 를 그 mode 로 /capture
{"quick": {"state": "doing"|"done"|"failed"|"moved"|"canceled", "job": N}}       가벼운 부탁의 답 말풍선
{"sessions": {"low": true, "idle": [{"id","name","where","moved"}]}}            메모리 알림 말풍선
```
  - 권하는 모양: 그림은 `thumb` 을 작은 칸으로 늘어놓고 누르면 `url`, 파일은 이름·자리·때 한 줄. `chips` 는 말풍선 아래 작은 단추.
- **찾은 파일 열기** `GET /found/<표>`, `GET /found/<표>/thumb`: 표는 서버가 서명한 것만 통한다. 그림·PDF·글은 그대로, 나머지는 내려받기. 찾는 폴더 밖이나 비밀 파일은 404. `GET /find?q=&where=file|photo|plop&limit=12` 는 같은 찾기를 JSON 으로.
- **가벼운 부탁**(`rules.quick`, "LM Studio 켜 줘", "drafts 파일 몇 개인지 세어 줘", "남은 python 꺼 줘"): 일 목록(`state.jobs`)과 끝낸 일 목록에 올리지 않는다. `/capture` 의 답에 `quick: {job}`. 가볍게 시작하고(딸린 도구 묶음 없이, 쉬운 일 모델) 답을 그 말풍선에 적는다. 허락 카드·램 문지기·동시 처리 규칙은 보통 일과 같다(자리가 찼어도 가벼운 것 하나는 바로 시작). AI 가 해 보니 큰 일이면 보통 일로 옮기고 말풍선에 "일 목록에 올렸어요". 끄기는 설정 `quick: false`.
- **최근 스크린샷 붙이기**: 맡기는 말이 "최근 스크린샷 5장 참고해서 …", "카톡 캡처한 거 …", "어제 찍은 사진 세 장으로 …"처럼 그림을 가리키고 첨부가 없으면, 플롭이 찾아 작업실 `첨부/날짜/` 로 복사해 일에 붙인다(일 기록에 "최근 스크린샷 5장을 찾아 붙였어요"). 숫자가 없으면 5장, "중/전부"면 10장, 최대 10장. Mac 사진 보관함은 설정 `find.photos: true` 일 때(macOS 의 사진 접근 허락이 필요, 없으면 하루 한 번 "Mac에서 직접" 카드).
  - `POST /wanted {"text"}` → `{"ok": true, "n": 5, "kind": "shot"|"image", "since": 초|null}` (가리키지 않으면 `n: 0`). 앱이 보내기 전에 물어 아이폰의 최근 스크린샷 n 장을 `files` 로 함께 보내면 된다. 첨부가 붙어 오면 서버는 Mac 에서 따로 찾지 않는다.
  - 첨부 한도 한 번에 **10개**(전에는 6, 하나 20MB, 요청 전체 40MB 그대로).
- **세션 현황** `state.sessions` (이 Mac 에 열려 있는 Claude 세션, `~/.claude/sessions` 를 읽기만 함. `.key` 파일은 열지 않음):
```
{"total": 9, "busy": 2, "wait": 0, "idle": 7, "mem_free"?: 12, "line": "세션 9개 · 일하는 중 2개",
 "items": [{"id", "name", "where": "shop", "state": "busy"|"wait"|"idle", "moved": 초 전, "started": 초 전, "app": "Claude 앱"|"터미널"|"Claude Code", "engine": "claude"}],
 "low"?: {"text": "Mac 메모리가 모자라요 (남은 램 0.8GB).", "since": "13:20"}}
```
  - 권하는 자리: '지금' 화면에 `line` 한 줄, 누르면 `items` 를 펼침(일하는 것이 먼저). `low` 가 있으면 그 줄 끝에 함께. 닫기·끄기 단추는 두지 않는다(플롭은 아무것도 끄지 않는다).
  - 바뀌면 `/events` 로 알림(10초마다 살핌). `GET /sessions` 는 같은 것에 `text`(사람이 읽는 글). `/status.txt` 와 대화 AI 의 현황에도 들어간다("내 세션들 뭐 해?").
  - 메모리 알림: 램 문지기가 모자라다고 보거나 남은 메모리가 `sessions.low_mem`(8%) 이하인 것이 두 번 잇달면 `low` 를 켜고, 세 시간에 한 번 대화에 "가장 오래 쉰 세션" 과 함께 알린다.
- 대화 AI 는 받은 말과 낱말이 겹치는 예전 일(최근 12개 밖이어도)을 함께 받는다.
- 시험: `tests/v112_test.py`(나누기·찾기·세션 읽기), `tests/v112_server_test.py`(서버 전체).

## 같이 묻기·시작 전 어림 (2026-11-28, askmany.py · estimate.py, 1.12 위에 얹음)
- **여러 AI 에게 같이 묻기**: "둘 다한테 물어봐", "클로드랑 제미나이한테 물어봐", "AI 들한테 다 물어봐", 또는 `/capture` 에 `many: true | "all" | ["gemini","claude"]`.
  같은 물음을 AI 마다 따로(서로의 답을 보지 않고) 묻고 답 말풍선을 AI 수만큼 만든다. 읽기 도구만 쓰고 파일을 만들지 않는다. 일 목록에는 올리지 않는다.
  - 고르는 법: 짚어 말한 AI 들. 아니면 이 물음을 가장 잘할 차례로 "둘 다"는 둘, "모두"는 설정 `many.max`(기본 3)까지. 한도에 닿아 쉬는 AI, 구독 한도 95% 넘은 AI, 꼭 필요한 것을 못 하는 AI 는 빼고 까닭을 적는다.
    내 컴퓨터의 AI 는 짚어 말했을 때만. 램 문지기가 빠듯하다고 하면 내 컴퓨터의 AI 는 빼고 한 AI 씩 차례로, 거의 없으면 한 AI 만 답한다. 남은 AI 가 하나면 혼자 답하고 까닭을 적는다.
  - "검색해 줘"처럼 인터넷 찾기 물음이면(1.12 의 `where: web`) AI 마다 인터넷으로 찾아 출처를 적게 한다. 물음 없이 "둘 다한테 물어봐"만 오면 바로 앞의 내 물음을 같이 묻는다.
  - `/capture` 답: `talk: {id, reply_id, reply_ids: [..], many: {id, engines, labels, q, notes?}, estimate: {time, limit, text}}`
  - `talk[].many = {id: 내 말 번호, n, of, label, picked?}`. **같은 `many.id` 끼리 나란히** 놓으면 된다(고치지 않은 화면에서는 AI 이름이 붙은 답이 차례로 보인다). `talk[].why` 첫 답에 누구에게 물었는지·뺀 까닭·"AI 수만큼 한도를 더 써요".
  - `POST /talk/<답 번호>/pick {}` → `{ok, engine, label}`: 더 나은 답 고르기. 그 AI 의 기록에 좋아요로 남고(다시 고르면 옮겨 감), 다음 물음은 그 AI 의 대화를 잇는다. 고르지 않으면 다음 물음은 앞선 대화 몇 줄을 건네받아 새로 시작한다.
  - 함께 논의(v1.11)와 다름: 함께 논의는 큰 일의 결과 하나를 다른 큰 AI 가 고치고 검토한다. 같이 묻기는 물음에 답이 여럿.
  - 설정 `many: {"on": true, "max": 3}`.
- **시작 전 어림** `jobs[].estimate`, `/capture` 의 `parts[].estimate`, `GET /jobs/N` 의 `estimate`:
```
{"text": "3~8분 · 5시간 한도의 2~4%", "time": {"min": 초, "max": 초, "text": "3~8분"},
 "limit"?: {"five": {"min", "max"}, "week"?: {"min", "max"}, "text": "5시간 한도의 2~4%"}, "limit_note"?: "…시간만 어림했어요.",
 "basis": "같은 AI 가 한 비슷한 일 6개의 기록으로 어림했어요.", "sure": "low"|"mid"|"high", "big": bool, "over"?: true, "warn"?: "남은 5시간 한도(12%)보다 …"}
```
  - AI 를 부르지 않는다(어림에 한도를 쓰지 않음). 시간은 이 플롭에서 비슷한 일(같은 AI·종류·크기, 3개 이상)이 걸린 시간의 25~80% 범위, 확인 카드를 기다린 시간은 뺌, 미션은 순서를 따라 더함. 기록이 없으면 보통 값과 `sure: low`.
  - 한도는 Claude 가 알려 주는 한도 비율이 두 안내 사이에 얼마나 올랐는지를 그 사이 플롭이 쓴 양과 견줘 잰다(`limit_log` 표). 견줄 기록이 3쌍이 안 되면 비워 두고 `limit_note`. 같은 Mac 의 다른 세션도 같은 한도를 쓰므로 작은 쪽 값을 믿는다. Gemini·내 컴퓨터 AI 는 시간만.
  - 권하는 자리: 일 카드 제목 아래 작은 글씨로 `text`, `over` 면 `warn` 을 한 줄. 누르면 `basis`.
  - 설정 `estimate: {"on": true, "ask": "never"|"over"|"big", "five_per_usd"?, "week_per_usd"?}`. `ask` 가 over(남은 한도를 넘길 것 같을 때)·big(큰 일은 늘)이면 시작 전에 "시작해도 될까요?" 카드(`asks[].kind: "estimate"`), 허용·답 없음이면 시작, 거절이면 그 일을 그만둔다. 기본 never(보여 주기만).
  - `GET /estimate`: 쌓인 기록 수, 한도를 잰 값(`limit.five.per_unit·pairs·notes`), 지난 어림이 맞은 비율(`checked`).
- 시험: `tests/many_est_test.py`(76).

## v1.13 (2026-11-28) 나를 기억하기, 링크·파일을 던지면 알아서

사용자가 다음 기능 기획안에서 고른 두 가지(2026-11-28 13:38). "날씨는 서울 기준, 자주 쓰는 폴더, 말투처럼 한 번 말한 것을 기억", "유튜브 링크는 영상을 직접 볼 수 있는 AI 가 요약하고, 문서는 간추림". 새 파일 `aboutme.py`, `dropin.py`, `prompts/drop.md`, `prompts/watch.md`. worker·server 에는 짧게 끼워 넣기만 했다.

### 나를 기억하기
- **말로**: AI 를 거치지 않고 바로 처리한다(0초, `/capture` 의 답에 `me: "add"|"forget"|"forget_all"|"forget_last"|"list"|"undo"|"keep"|"drop"|"mine"`, `parts: []`, `talk`).
  - 넣기: "기억해 줘: 날씨는 서울 기준", "…라고 기억해 줘", "앞으로 답은 짧게 해 줘", "다음부터는 표로 정리해 줘", "항상 출처를 붙여 줘". 일 사이에 섞여 와도 그 줄만 기억으로 빼고 나머지는 일로.
  - "내일 3시 치과 기억해 줘"처럼 날짜·시각이 붙은 것은 기억이 아니라 **일정**으로 적는다.
  - 빼기: "날씨 기준 잊어 줘", "3번 잊어 줘", "방금 거 잊어 줘", "기억한 거 다 지워 줘". 여럿이 걸리면 빼지 않고 번호로 말해 달라고 답한다. 뺀 것은 7일 동안 "기억 되돌려 줘"로 되살린다.
  - 보기: "뭘 기억하고 있어?"
- **대화에서 알아채기**: 답하는 AI 가 사용자가 새로 알려 준 오래 갈 사정을 답 끝에 `[기억] 한 문장`(앞의 것을 바꾸면 `[기억 3] …`)으로 적으면, 플롭이 그 줄을 떼어 적고 답 끝에 "기억해 둘게요: … (아니면 "방금 거 잊어 줘")"를 붙인다. 그 줄은 글자가 늘어나며 오는 동안에도 화면에 보이지 않는다. 설정 `me.learn`: `auto`(기본) · `ask`(적기 전에 "기억해 둘까요"라고 묻고, "응 기억해 줘"/"아니"로 답) · `off`.
- **쓰기**: 바로 답하기의 지시문과 일 처리의 주문에 `[기억해 둔 것]` 이 들어간다. 고정한 것 → 이번 말과 낱말이 겹치는 것 → 기준·말투·나에 대해(일에는 자리도) → 새것 순서로 14줄·1000자까지. 받은 말과 다르면 받은 말이 먼저.
- **적지 않는 것**: 비밀번호·열쇠·토큰·주민번호·카드·계좌·인증번호·학번·긴 무작위 글자. 설정 `me.block` 에 정규식을 더 적을 수 있다. 하나 200자, 모두 `me.max`(기본 60)개까지. 한 낱말만 다른 말("날씨는 서울 기준" → "날씨는 부산 기준")은 앞의 것을 바꾼다.
- `state.me` = `{"n": 기억 수, "maybe": 물어볼 것 수, "on": bool}`
- `GET /me` → `{"on", "learn", "max", "items": [{"id", "text", "kind": "base|tone|place|me|etc", "kind_label", "src": "said|noticed|screen", "src_label", "day", "last_day"?, "pin"?}], "maybe": [{"id","text"}], "undo": 되살릴 수 있는 수, "kinds": [...]}`
- `POST /me {"text", "kind"?}` 넣기 · `POST /me/:id {"text"?, "kind"?, "pin"?}` 고치기·고정 · `POST /me/:id/forget` · `POST /me/forget {"all": true}` · `POST /me/undo` · `POST /me/maybe/:id {"keep": bool}` · `POST /me/settings {"on"?, "learn"?}`. 못 적는 말은 400 과 까닭, 없는 번호는 404.
- 권하는 자리(화면 스레드 몫): 설정 탭에 "나를 기억하기" 구역. 목록(종류 표시, 고정, 지우기), 켜기·끄기, 알아채기 세 가지, 되돌리기. 대화의 "기억해 둘게요" 말풍선은 그대로 보여도 된다.

### 링크·파일을 던지면 알아서
- **설명 없이 던진 것**(주소·파일만, 또는 "이거 봐줘", "요약해줘" 정도만 붙은 것)은 나누지도 묻지도 않고 대화로 바로 답한다. `/capture` 의 답에 `drop: ["youtube"|"web"|"pdf"|"image"|"media"|"gdoc"|"photo"|"audio"|"doc"|"file", …]`, `parts: []`, `talk`. "이 영상 보고 안내서 만들어 줘"처럼 할 일이 붙으면 예전처럼 일로 간다.
- **누가 보나**: 능력 카드의 `hear`(영상·음성을 그대로 받음)가 있는 AI. 이 Mac 에서는 Gemini. 이름으로 정하지 않는다. 그런 AI 가 없으면 답 첫 줄에 "영상을 직접 보지는 못했고 설명 글만 읽었어요"라고 밝히고, 영상 안의 내용을 짐작해 쓰지 않는다. 말이 붙은 물음에 유튜브 주소가 있어도 같은 AI 쪽으로 간다.
- **답의 틀**(`prompts/drop.md`): 무엇인지 한 줄 → 핵심 3~5줄 → 영상은 눈여겨볼 대목 `분:초`, 문서는 기한·낼 것, 웹 글은 근거 → "더 할 수 있는 것: …" 두 가지. 주소의 `t=` 시각부터 본다. 영상은 답을 7분(`drop.timeout`)까지 기다린다.
- **일을 영상을 못 보는 AI 가 맡으면**: 볼 수 있는 AI 가 먼저 보고 적은 것(`prompts/watch.md`: 제목·요지·분:초 흐름·화면에만 나온 것·숫자)을 주문에 붙인다. 같은 영상은 30일 동안 다시 보지 않는다(`data/drops/yt-<id>.md`). `GET /jobs/:id` 의 `runs[]` 에 `kind: "watch"`.
- **문서 첨부**: `/capture` 의 `files[]` 에 pdf·한글(hwp·hwpx)·워드·엑셀·파워포인트·글(txt·md·csv)·rtf 도 받는다. 종류가 `application/octet-stream` 으로 오면 `name` 의 확장자로 가린다. docx·pptx·xlsx·hwpx·txt 는 글만 뽑아 옆에 `.txt` 로 두고 AI 에게 그 자리를 준다(표준 라이브러리만). pdf 는 AI 가 직접 읽는다. 옛 hwp 는 Mac 에 `hwp5txt` 가 있을 때만 뽑는다.
- 설정 `drop`: `{"on": true, "watch": true, "timeout": 420}`. `on: false` 면 예전 길.
- 시험: `tests/medrop_test.py`(118개, 가짜 AI `tests/fake_md.py`).

## v1.15 말 나누기 정확도 (2026-11-30, rules.py · talkroute.py · store.py 의 mine.due)

받은 말을 규칙으로 처음 나누는 단계를 사용자가 실제로 보낸 말로 재고 고쳤다. 주소·이벤트 이름은 그대로이고, 값이 늘었다.

- 덜 쪼개기: 앞 부탁을 꾸미는 말("나눠서 해 줘", "다만, …", "한 장으로만", "제미나이와 협력하고 …"), 늘어놓은 예시("A, B 같은 …"), 주소만 있는 줄, 끝나지 않은 줄("대화 출력 대기시")은 앞·뒤 조각에 붙는다. "써 주고 …도 만들어 줘"처럼 '주고' 뒤에서는 가른다.
- 갈 곳: '줘' 없이 시키는 말끝(새로짜·다듬어·좋겠어·해야할듯·하지마라·좀 더 둥글게·다시 돌려), 고장 알림(동작하지 않아·너무 넓음·어색하네·안 보여)은 일로, 인사·짧은 시험 말·추천·물음표 없는 물음("왜 …", "무슨 …야")은 대화로 바로. 그래서 `route.to=pending`(대화 AI 가 정하는 중)이 크게 줄었다.
- `state.route.week` (새 값): 최근 7일 받은 말 가운데 사람이 바꾸기(`/reroute`)로 고치지 않은 비율.
  `{"n": 받은 말 수, "fixed": 바꾼 수, "rate": % | null, "by_ai": 규칙으로 애매해 AI 가 정한 수, "merged": 나눈 일을 AI 가 다시 합친 말 수, "days": 7, "line": "이번 주 맞힌 비율 92% · 받은 말 48개 중 4개를 바꿨어요"}`. 30초마다 새로 셈.
- `GET /route/week`: 위 값을 지금 셈 + `fixes` (바꾸기로 고친 말 최근 20개 `{text, to, was, at, ts}`; `at` 은 보이는 글 "11-30 01:58", `ts` 는 유닉스 초).
- kv `route_log`: 받은 말마다 `{at, to, by, n, ids, final?, fixed?}` (15일, 3000개까지). kv `route_fixes` 에 `was`(처음 간 곳)가 붙는다.
- 고친 말은 다음에 비슷한 말이 오면 처음부터 그쪽으로 가고(by: you), 대화 AI 에게도 보기로 가며, `tests/route_eval.py` 가 돌 때 `data/plop.db` 의 고친 말을 정답으로 더해 잰다.
- 대화 답은 차례표로(`cards.json` 의 `talk`, 설정 `talk_order`): 연결되어 있고 쉬지 않는 AI 가운데 그 갈래의 맨 앞이 답한다. 그냥 하는 말은 `pick.by="fast"`, `pick.why="바로 답하려고 빠른 Claude가 받았어요."`, 찾아보기·사진·영상·긴 글은 `by="rule"`. 한도를 거의 다 쓴 AI 대신 받으면 `save`, 그것을 할 AI 가 없으면 `none`. 규칙으로 정하지 못한 말(pending)도 이 AI 가 받아 정한다.

## 1.15.1 끝난 일 보고 문지기와 보고 수준 (2026-11-30, outgate.py)

까닭: 일 #156 의 마지막 말이 영어였고 "Flop" 이라 씀, 플롭 피드백 23번 "끝남과 열어보기가 크게 다르지 않다". 끝남 카드는 **무엇이 바뀌었나**(전과 후), 열어 보기는 **원본과 근거**로 나눈다. 화면 약속: 공유 폴더 `ai-system/plop-끝난일보고/화면-약속.md`.
- 일 지시문(`prompts/work.md`) 끝맺는 형식: `요약:`(한 문장) · `바뀐 것: 전 → 후`(줄마다, 3줄까지, 없으면 "없음") · `근거:`(3줄까지) · `파일:` · `못 한 것:` · `내가 할 일:`.
- 끝난 일을 보이기 전에 거른다: 한국어만(코드·경로·고유한 이름은 그대로) · 요약 세 문장 120자 안 · Flop/플랍 → 플롭(모델 없이) · 내 할 일은 AI 가 못 하는 것(로그인·결제·몸으로·고르기·올리기·지우기)만, 뺀 것은 일 기록(notes)에. 걸리면 가벼운 모델로 **한 번만** 고쳐 쓰고(실행 기록 `runs.kind = "gate"`), 그래도 남으면 규칙으로 자르고 넘긴다. 일을 막지 않는다. 미션은 규칙만, 큰 일은 마무리할 때 한 번.
- `state.done[].report` = `{head, changes:[{before, after}], missed?, evidence_n?}` (끝남 카드용). `summary` 는 예전 그대로(= head + " · 못 한 것: …").
- `GET /jobs/:id` 의 `job.report` = 위에 더해 `evidence[]`, `said`(AI 가 마지막에 한 말, 영어였으면 한국어로 옮긴 것. 화면은 `result_text` 대신 이것), `checked {by: rule|model, ok, fixed[]}`.
- 저장: `jobs.report`(JSON).
- 설정 `report_gate`: `{"off": false, "rewrite": true, "engine": "claude", "model": "haiku", "timeout": 90}`. `off: true` 면 예전 길. 환경 `PLOP_REPORT_GATE=0` 도 끔.
- 시험: `tests/v115_report_test.py`(38, 가짜 Claude 의 `영어보고`·`보고시험`).
- **보고 수준**(사용자 2026-11-30 02:19 "초급자·중급자·고급자로 설정에서, 나는 쉽게. 출처나 프로그래밍 말 없이 자연어로만"): 설정 `report_level` = `"easy"`(초급자, 기본) · `"mid"`(중급자) · `"pro"`(고급자).
  - easy: 끝남 보고(head·changes·missed·evidence)에 파일 이름·위치·주소·출처·코드 표시·프로그래밍 낱말·영어 낱말(Mac·iPhone·Claude·Gemini 같은 이름 빼고)이 있으면 가벼운 모델이 일상어로 고쳐 쓴다. mid: 파일 이름은 두고 긴 위치·주소·코드만. pro: 거르지 않음(한국어·길이·이름만).
  - 일하는 AI 의 지시문에도 수준 한 줄이 들어간다(`prompts/work.md` 의 `{report_rule}`). 결과 파일은 예전처럼 자세히.
  - `GET /report/level` → `{"report_level", "report_levels": [{"id", "label", "desc"}]}`, `POST /report/level {"report_level": id}` (답은 같은 모양 + ok). `state.report_level`.
  - 화면: easy 면 끝남 창의 위치 복사 줄·'AI가 남긴 말'·고른 AI 까닭을 숨김, mid 는 위치 줄만 보임, pro 는 모두.

## 끝난 일로 대화 시작하기 (talkabout.py, 2026-11-30)
- `GET /state`: `talk_about: true`, `talk_about_now: {job, title} | null`
- `POST /talk/new {"job": n}` → `{ok, about: {job, title}, talk_id}`. 새 대화 + plop 말풍선(extra.about). 404 없는 일, 409 안 끝난 일. body 없으면 예전처럼(놓고 이야기하던 결과도 지움).
- `POST /capture {..., "about": n}`: 대화 AI 가 그 결과를 맥락으로 받고, 일로 넘기면 그 일에 이어서 시킴(followup). mode task 면 바로 이어서(parts[0].followup=true). 답에 about.
- 자세한 화면 약속: 공유 폴더 ai-system/plop-결과로대화/화면-약속.md. server.py 끼우기: projects/plop-patch-about/apply_talkabout.py

## v1.16 시안 고르기 (drafts.py)

만들기 부탁(디자인·화면·포스터·로고·이름·문구·소리처럼 정답이 하나가 아닌 것)은 기본으로 서로 다른 시안 3개를 만든다.
글에 개수("시안 두 개")가 있으면 그 수(2~5), "하나만/바로/시안 없이"면 만들지 않는다. 나누기 JSON 의 `drafts`(0·2~5)가 기본 판단.
설정 `data/config.json` 의 `"sian": {"auto": true, "n": 3}` (auto=false 면 글에 "시안"이 있을 때만).

- AI 는 시안마다 따로 파일을 만들고 끝에 `시안: A | 이름 | 한 줄 | 파일` 줄을 적는다. 플롭이 읽어 kv `drafts:<일>` 에 남기고, 내 할 일 "시안 고르기"(mine[].drafts=true)를 붙인다. AI 가 적은 고르기 할 일은 거둔다.
- `state.done[].drafts` = `{job, round, state: "open"|"picked"|"again", live?: false, items: [{key, name, desc?, file: {url, kind, name}, thumb}], picked?, note?, mine?}`. 고를 수 있는 것은 state=open 이고 live 가 false 가 아닐 때.
- `state.done[].from_drafts` = `{key, name, n}`: 고른 안으로 마무리한 판.
- `GET /jobs/:id/draft/:key` 시안 파일(결과 파일과 같은 보안 머리글), `GET /jobs/:id/draft/:key/thumb` 작은 그림.
- `POST /jobs/:id/pick {key, note?}`: 고르기. 할 일 끝냄, 대화 기록 한 줄(extra.trace.act=pick), 같은 일을 "[시안 고름]" 지시로 맨 앞에 다시 세움(하던 대화를 이어서). 답 `{ok, picked, name, job}`. 이미 골랐으면 409, 시안이 없으면 404.
- `POST /jobs/:id/pick {again: true, note?}`: 모두 새로 만들기. 새 시안은 쓰지 않은 글자(예: D·E·F)로, round+1.
- `POST /jobs/:id/followup {text}` 와 앞 일 고치기에서 "B안으로", "두 번째 거"처럼 시안을 말하면 고른 것으로 처리(답에 picked).

## v1.16.2 물음 가르기·난이도에 맞춘 모델과 노력 (2026-11-30)

- 말 나누기: 물음표가 든 말("승인은 언제나? 금요일에 결제했는데")은 시키는 말끝이 없으면 대화로 간다. 이미 한 일("예약했어", "저번주 금요일에 했는데")은 내 할 일이 아니고, "저번주 금요일"을 다가오는 금요일로 읽지 않는다. 주소 속 `?` 는 세지 않는다.
- 하던 대화: AI 마다 따로 잇는다. kv `talk_session` 의 맨 앞이 마지막에 답한 AI 의 판이고 `rest` 는 그 앞에 답하던 AI 들의 판, `last` 는 그 판이 마지막으로 본 답의 번호(그 뒤에 나눈 말만 건넨다), `chosen` 은 사람이 고른 AI(30분 안에는 그 AI 가 계속 답한다).
- 노력: `Req.effort`(low·medium·high·xhigh). Claude 는 일의 등급(route.request 의 level)에 따라 `--effort` 를 붙인다. 분배표를 쓰지 않는 일(사람이 모델을 고른 일)은 cards.json `engines.claude_code.effort_by_level`. 설정 `engines.<이름>.effort` 가 글이면 늘 그것, `false` 면 붙이지 않음, `effort_by_level` 로 바꿀 수 있음. haiku 에는 붙이지 않는다.
- Gemini(agy) 는 노력이 모델 이름에 들어 있어 cards.json `engines.agy.by_level` = {"2": "gemini-4-hydrogen-low", "3": "gemini-4-neon-medium", "4": "gemini-4-neon-high", "5": "gemini-4-neon-xhigh"}. 조사·글·가벼운 일(by_kind)은 예전대로 앞선다.
- 등급: 나누는 AI 가 적은 난이도(easy 2, normal 3, hard 4) + 큰 일이면 1.

## v1.16.3 일 카드에 모델과 노력 (2026-11-30)

`jobs[].pick` · `done[].pick` 에 실제로 쓸 모델과 노력이 붙는다. 일을 고를 때(줄에 설 때)와 시작할 때·넘겨받을 때 다시 적힌다. 모르는 값은 키가 빠진다(로컬처럼 노력을 고르지 않는 엔진, 기본 모델로 도는 경우).
- `model`: 엔진에 넘기는 이름 ("opus", "gemini-4-neon-medium"), `model_label`: 짧은 이름 ("Opus", "Sonnet", "Fable", "Neon", "Carbon", "Helium", "Hydrogen", "Flash")
- `effort`: "low" | "medium" | "high" | "xhigh" | "max", `effort_label`: "낮음" | "보통" | "높음" | "아주 높음" | "최대"
- `effort_step`: 1부터, `effort_of`: 단계 수(보통 4, max 일 때만 5). Claude 는 일의 등급으로 고른 --effort, Gemini 는 모델 이름 끝(-low·-medium·-high·-xhigh)에서 읽는다.
- 미션으로 나뉜 일: 부모 일의 pick 은 없고(store.job_public), 미션마다 자기 pick 에 실린다.
- 대화 답(talk)에는 싣지 않는다.

## 고친 뒤 새 판 넣기 (plopfix-199, appupdate.py)

- 일이 끝나면 그 일이 시작된 뒤 바뀐 앱 코드(플롭 아이폰 앱·플롭 맥 앱·숲, 사본 *.bak* 과 열쇠 파일은 뺌)를 찾는다. 플롭 고치기 일이 아직 돌면 다 끝난 뒤 한 번만 묻는다.
- 메신저 에이전트 `update`(이름 "새 판")가 물음을 보낸다: options `["지금 넣기","폰 안 쓸 때","오늘 밤","늘 바로"]`, ttl 600초. 답이 없으면 지금 넣기. 답은 보통 `POST /msg/:id/reply` 로.
- 폰 안 쓸 때: User-Agent 가 `Hub/` 로 시작하는 `/events` 흐름이 없고 2분 동안 아이폰 앱 요청이 없을 때. 오늘 밤: 23시.
- 넣고 나면 `update` 가 "…에 새 판을 넣었어요 (N분 걸림)\n바뀐 것: 「일 제목」" 또는 "…에 넣지 못했어요" + 까닭 + options `["다시 해 보기"]` 를 보낸다. 늘 바로로 넣을 때는 options `["다음부터 묻기"]`.
- 플롭 아이폰 앱: 같은 와이파이·케이블로 바로 넣기(`아이폰에-설치.command --now`), 안 되면 TestFlight 로 올리기(`tools/testflight.sh --now`). 둘 다 안 되면 "바로 넣기: 까닭 / TestFlight: 까닭".
- 숲: 기능을 모은 `MyApp-testflight`(release/testflight 갈래)를 지켜보고 `scripts/testflight.sh` 로 TestFlight 에 올린다.
- 묻거나 미뤄 둔 동안 `plop-ios/build/.hold` 를 새로 써서 30분 자동 설치(`아이폰에-설치.command --auto`)와 TestFlight 예약(`testflight.sh --auto`)이 먼저 넣지 않게 한다.
- `state.webver`: web/index.html 의 바뀐 시각(초). 조각을 고치면 2초 안에 다시 지어져 값이 바뀐다. 웹 화면은 이 값이 달라지면 글을 쓰는 중이 아닐 때 스스로 새로 고친다.
- 상태는 kv `appupdate` 에 둔다(플롭이 다시 켜져도 이어 감).

## 열 개까지 함께, 겹치는 일은 합치기 (plopfix-248, 2026-11-30)

사용자: "차례 기다리는 게 너무 많아, 10개까지도 나눠 진행하고, 진행 중인 일이랑 겹치면 그 일에 합치기".

- 동시에 하는 일: `parallel` 기본 3 → 10, 끝 8 → 10(`Worker.MAX_PARALLEL`). 엔진마다의 기본 `max_parallel` 도 8 → 10(내 컴퓨터 모델은 그대로 1).
- 램 문지기: macOS 압박 2단계만으로 `warn` 이 되던 것을, 남은 램(막 출발한 일 몫 1.5GB 씩 뺀 값)이 기준 이상이면 `ok` 로 본다. 남은 램이 기준보다 적으면 예전처럼 하나씩, `crit` 은 그대로. `ramgate.py` 의 판정(밖에서 쓰는 `run`·`wait`)은 바꾸지 않았다.
- 합치기 대상(`{recent}`): 하는 중·기다림·받음 일을 먼저, 최근 끝난 일은 뒤에, 25개까지(예전 8개라 10개가 돌면 하는 중인 일이 빠졌다). 이 글보다 먼저 받은 글의 일만 싣는다(함께 나누던 두 글이 서로를 짚어 둘 다 거둬지지 않게).
- 나누기 답에 `same: true`(앞 일과 같은 일을 다시 맡김)가 오면, 하는 중·기다리는 앞 일은 멈추거나 고치지 않고 뒤 일만 거둔다. 뒤 일 `error`: "같은 일 #N 에 합쳤어요.", 대화에 한 줄. 끝난 앞 일에는 예전처럼 이어서 시키기.
- 앞 일이 아직 나누는 중일 때 뒤 글이 붙인 바뀐 점(`[뒤에 들어온 요청으로 바뀐 점`)은 앞 일 나누기가 끝나도 지워지지 않는다.
- 시험: `tests/parallel10_test.py`(9). `v17_test.py` 는 셋 기준이라 `PLOP_PARALLEL=3` 으로 돈다.

## 알림 등급과 아이폰 푸시 (플롭-246, 2026-11-30, notice.py · channels/apns.py)

설계: `_AI작업실/drafts/플롭-242-알림-설계.md`. 알림마다 등급이 붙는다: 1 답 기다림 · 2 때 됨 · 3 문제 · 4 끝남 · 5 조용한 보고.

- `state.msgs[]` 에 `level`(1~5)과 `nid`(알림 이름. 같으면 앞 알림을 바꿔 씀, 없으면 `msg-번호`)가 붙는다.
  서버 감시 `srv-<id>`(꺼짐 3 → 다시 켜짐 5, 소리 없이 바꿔 씀), 내 할 일 기한 `mine-<번호>`(2), 예약 알림(2).
- `state.done[]` 의 `id`·`fresh` 로 앱이 알림 이름 `done-<id>` 를 만들고, 다른 기기에서 열어 보면(fresh 없어짐) 알림을 거둔다.
- `state.notice = {quiet, span, push: {on, say, devices, can_test}}`: 지금 조용한 시간인가, 조용한 시간("23:00-07:00" | ""), 아이폰 푸시 상태.
- `POST /notify/settings {quiet}`: `""`, `"22:00-07:00"`, `"23:00-07:00"`(기본), `"00:00-08:00"` 가운데 하나. 설정의 `notify.quiet` 에 적힌다.
- `POST /push/register {token, env}`: 아이폰 앱이 Apple 푸시 기기 번호를 알린다. env = `sandbox`(Xcode 판) | `production`(TestFlight·App Store). data 폴더의 push-devices 파일(최근 5대).
- `POST /push/test`: 시험 푸시 한 장. 열쇠가 없으면 409.
- 아이폰 푸시 켜기: developer.apple.com Keys 에서 만든 Apple 푸시 열쇠 파일(AuthKey_열쇠번호)을 data 의 비밀 폴더에 둔다. 팀 번호는 설정 `apns.team_id` 또는 plop-ios/Config/Local.xcconfig.
- 푸시 규칙: 1·2 언제나, 3·4 는 Mac 을 2분 넘게 안 만졌을 때만(조용한 시간엔 모았다가 끝날 때 "밤사이 …" 한 장), 5 는 보내지 않음(바꿔 쓰기만 소리 없이). 끝남 2분 안 3개째부터 "끝난 일 N개" 한 장.
  확인 카드는 같은 줄(없으면 같은 일)로 10분 안에 울렸으면 소리 없이 앞 알림을 바꿔 쓰고, 10분 동안 답이 없으면 한 번만 더 울린다(같은 줄의 카드는 합쳐서). 닫히기 5분 전("5분 뒤 닫혀요")도 그 한 번에 들고, 이미 다시 울렸으면 소리 없이 바꾼다. 줄도 일도 없는 카드는 늘 울린다. 끄기는 `POST /notify/settings {"ask_once": false}`(기본 true). `push/log` 의 `why` 에 "같은 일이라 소리 없이"·"10분 답 없어 다시 울림". 답하거나 열어 보면 조용한 푸시 `{"clear": [nid…]}` 로 다른 기기 알림을 지운다.
- 바깥 통로(텔레그램 등)는 `events` 를 적지 않으면 등급 1~3 만 보낸다(전에는 다 보냄).
- 시험: `tests/notice_test.py`(바깥으로 보내지 않음), 앱 `PlopUITests/PushUITests.swift`(시뮬레이터에 `simctl push`).

## 보안 1130: 터널 요청의 로그인 증표 확인 (access_guard.py)
- 터널로 온 요청(Cf-Ray·Cf-Connecting-Ip·X-Forwarded-For 가 있는 것)은 guard() 에서 `Cf-Access-Jwt-Assertion` 의 서명(RS256, 팀 certs)·발급처·aud·시간을 확인한다. Mac 안(127.0.0.1) 요청은 그대로.
- 설정 `data/config.json` 의 `access`: `{"mode": "log"|"enforce"|"off", "team": "<팀>", "aud": [], "owners": [], "apps": []}`. log = 기록만(기본), enforce = 틀리면 403 "로그인 확인이 안 됐어요.".
- 계정 서버 중계 요청(account.is_relay)은 보지 않는다.
- 기록 `data/access-guard.log`(600): 시각, 모드, ok/bad, 이유(no-jwt·jwt-sign·jwt-old·not-owner·app-not-listed 등), 누구(email: 또는 app:앞6자리), 방법, 경로. 증표 값과 물음은 남기지 않음.
- 결과 파일(/jobs/:id/file 등)은 플롭 자신의 data/ 아래 파일을 내주지 않는다.

## 한 줄 나누기(줄) API - 1.16.11~
자세한 약속은 공유 폴더 ai-system/plop-자동분배/API-줄.md. GET /threads?project=이름&limit=30, GET /threads/:id, GET /projects/cards, POST /threads/:id/move, POST /threads/:id/rename.
- `POST /talk/:id/move {thread: 번호 | new: true}` 말 하나와 그 답, 거기서 나온 일을 다른 스레드나 새 스레드로 옮긴다 → `{ok, thread, from, moved, jobs}`. 번호는 내 말이나 그 답의 것. 답하는 중이거나 이미 그 스레드면 409.
- 1.16.14(now-1203): 줄마다 now(하는 중이면 그 일의 jobs[].now, 답을 기다리면 "답을 기다려요", 차례면 "차례를 기다려요", 끝난 줄은 빈 글)와 now_ai(지금 단계 AI 갈래, 있을 때만).

## 답하지 않는 AI (플롭-363, 2026-12-03)
- `agy acp` 는 허락을 거절당하면 AI 에게 알리지 않고 차례를 말없이 끝낸다(`end_turn`, 글 없음). `engines/acp.py` 가 같은 대화에서 거절 까닭을 알려 이어 하게 한다(한 실행에 5번까지).
- Claude 말고 다른 AI 가 못 끝내면(빈 답, 끊김, 시간 초과, 다시 물어도 끝맺음 없음) 실패·끝남으로 적지 않고 다음 AI 에게 넘기며, 다음은 Claude 부터다(`Worker._claude_next`). 넘길 AI 가 없으면 실패로 적는다. 내 컴퓨터에서만 하는 분류는 예전처럼 바깥 AI 로 넘기지 않는다.
- 넘길 AI 가 있으면 명령이 도는 중이 아닐 때 5분(`worker.MUTE_SEC`) 조용하면 끊고 넘긴다. 명령이 도는 중이거나 Claude 는 예전대로 `idle_min`(15분). 확인 카드를 기다리는 동안은 끊지 않는다.
- 대화는 첫 글자가 `talk_first_wait`(40초) 안에 없으면 넘긴다(예전 그대로).

## 사용 한도가 모자랄 때 (plopfix-336, 2026-12-03, limitwatch.py)
- 한도 안내만 답으로 온 결과("⚠ Individual quota reached … Resets in 1h13m29s")는 끝남이 아니라 한도 멈춤이다(engines/base.py `settle`). 다음 AI 가 이어받고, 넘길 AI 가 없으면 줄로 돌아가 풀릴 때 스스로 이어서 한다. 안내문에 적힌 때까지 그 AI 를 쉬게 하고(kv `engine_cool`) 다시 켠 뒤에도 기억한다.
- `state.limit` = `{"key", "level": "stop"|"warn", "text"}` (없으면 항목 자체가 없다). stop: 맡을 AI 가 모두 한도에 닿아 일이 멈춤. warn: 쉬는 AI·모델이 있음 / Claude 한도가 거의 찼는데 남은 일이 있음. `key` 가 바뀔 때 한 번 띄운다(화면은 토스트 + 사용량 화면 아래 한 줄).
- 시작 전에 맡을 AI(Claude)의 남은 한도로 끝까지 못 할 것 같으면 그 일 기록에 "주의: …" 를 남기고 다음 AI 를 앞에 세운다. `pick.by` 에 `"short"` 가 더해졌다. 줄에서 한도를 기다리는 일의 `wait_why` 는 "한도가 풀리면 시작 · HH:MM쯤".
- `state.redo` = `[{"id": 일 번호, "title", "did": 대신 한 AI, "want": 원래 맡을 AI, "ready": bool, "when"?: "HH:MM"}]` 한도 때문에 다른 AI·모델이 대신 끝냈고 결과가 그만 못할 것 같은 일. 최근 것부터, 14일·30개까지.
- `POST /redo/<일 번호>` `{"act": "go"}` 원래 맡을 AI 로 다시 줄에 세움(끝난 일 다시 하기와 같은 길) · `{"act": "drop"}` 그대로 두기 → `{"ok": true, "redo": [...]}`. 한도가 풀리면 대화에 한 번 알린다.

## 일 동시에 돌리기 · 서버 하나만 (plopfix-334, 2026-12-03)
- **플롭 고치기 구역**: 플롭 고치기 일(`body` 가 `[플롭 고치기] `, `need: code`)은 제목과 원문 낱말로 손댈 곳을 어림한다(worker.py `FIX_ZONES`·`fix_zones`). 구역: 화면의 물방울·목록·대화창·일 상세·설정(`plop:web:*`), 화면 전체(`plop:web`), 서버(`plop:server`), 어림이 안 되면 전체(`plop`). 구역이 겹치는 일끼리만 기다리고 나머지는 동시에 돈다. 앱 원본은 `plop-ios/.install-hold` 가 있는 동안 고치지 않고 drafts 에 적으므로 구역을 잡지 않는다(없어지면 화면 일은 `plop:app` 도 잡아 한 번에 하나).
- 겹치지 않는 뒤 일은 앞 일보다 먼저 나갈 수 있다. 다만 같은 스레드의 뒤 일은 앞 일을 앞지르지 않고, 설정 `fix_patience_min`(기본 15)분 넘게 밀린 일은 자기 구역을 맡아 같은 곳을 고칠 뒤 일이 더 앞지르지 못한다.
- plop 수정도 전체 실행 자리(`parallel`)와 메모리 여유, 엔진별 한도 안에서 함께 진행한다. 이전 설정 `fix_parallel`은 더 이상 적용하지 않는다.
- 기다리는 일의 `wait_why`에는 같은 대화의 순서, 작업 구역 겹침, 메모리 부족 등 실제 대기 이유를 표시한다.
- **서버는 data 폴더마다 하나**: server.py 가 `data/server.lock` 을 잡은(flock) 뒤에만 기록(Store)을 연다. 못 잡으면 "이 data 폴더로 켜진 플롭 서버가 이미 있어서 켜지 않아요" 로 바로 끝난다(포트를 옮겨 하나 더 켜지지 않는다). 시험 서버는 `PLOP_DATA` 를 따로 준다. 서버가 켜져 있는 data 의 plop.db 를 다른 프로그램이 `Store()` 로 열어도 하는 중인 일을 줄로 되돌리지 않는다(되살리기는 서버가 켜질 때만).
- 엔진이 돌고 있는 일의 `status` 가 바깥에서 `queued` 로 바뀌면 일꾼이 5초 안에 `running` 으로 바로잡는다.
- **다시 켜기**: 서버 코드를 고친 다른 세션·스크립트는 `launchctl kickstart -k` 로 바로 끄지 말고 `curl -s -X POST localhost:8787/worker -H 'Content-Type: application/json' -d '{"action":"restart"}'` 를 쓴다. 새 일을 멈추고 하던 일이 모두 끝나면 문법을 보고 스스로 다시 켠다(플롭 고치기 일의 `다시 켜기: 필요` 와 같은 길). 다시 켜라고 시킨 뒤 꺼질 때까지는 새 일을 꺼내지 않는다. launchctl 로 바로 끄면 예전처럼 하던 일이 끊겼다가 켜진 뒤 이어서 한다.
- 시험: `tests/parallel_zone_test.py`(46).

## 고치기 일은 각자 사본에서 동시에 · 다시 켜도 돌던 AI 이어받기 (2026-12-03)
- **사본에서 고치기** (`fixws.py`, 설정 `fix_workspace` 기본 켬, `PLOP_FIXWS=0` 이면 끔): 플롭 고치기 일(읽기만 하는 일·검토 제외)은 시작할 때 원본을 `projects/plop-고치기사본/<일 번호>/plop` 로 뜨고(macOS `cp -c` 복제, data·.bak 제외, 옆에 `plop-ios` 바로가기) 거기서 고친다. 뜰 때의 모습은 `…/base`. 안내문 `PLOPFIX_GUIDE` 의 `{here}` 가 사본을 가리키고 `PLOPFIX_WS` 가 덧붙는다.
- 끝나면(`_fix_merge`, 보고·내 할 일보다 먼저) base·사본·지금 원본을 세 갈래로 견줘(`git merge-file`) 이 일이 바꾼 줄만 원본에 넣는다. 원본 옆에 `파일.bak-plopfix-<번호>` 를 남기고, 바뀐 줄은 `data/fixws/<번호>.diff`, 사본은 지운다. 합친 `.py` 가 문법이 깨지면 모두 되돌린다. 사본에서 지운 파일은 원본에서 지우지 않는다.
- 다른 일이 같은 줄을 먼저 바꿨으면(겹침) 아무것도 넣지 않고 최신 원본에서 새 사본을 떠(`rebase`, 앞 사본·바뀐 줄은 `…/prev/`) 같은 일을 이어서 하게 줄에 다시 세운다(`followup` = `FIX_REBASE`). 두 번(`FIX_RETRY`) 넘게 겹치면 `failed`, 사본은 남긴다.
- 사본에서는 같은 구역도 동시에 고친다. 같은 대화와 앱 원본 빌드 자리(`plop:app`)는 순서를 지킨다. 사본을 만들지 못하면 해당 작업을 중단해 원본을 보호한다. 사본 기능을 끄면 `FIX_ZONES`로 겹치는 구역만 기다린다.
- 서버 코드(`tests/` 밖 `.py`)를 합쳤으면 일꾼이 스스로 다시 켠다(`다시 켜기: 필요` 를 안 써도).
- **이어받기** (`runlive.py`, 설정 `detach_runs` 기본 켬, `PLOP_DETACH=0` 이면 끔): 일(`role` work·review, 도구 full·read)을 하는 명령줄 AI(Claude·Codex·agy print)는 출력을 `data/run/live/<일 번호>/out.jsonl` 에 쓰게 새 세션으로 띄우고 plop 은 그 파일을 따라 읽는다(`meta.json` pid·시작 시각·엔진·모델, `rc` 종료 코드, `consumed` 다 읽음). plop 이 꺼져도 AI 는 계속 돈다.
- 다시 켜질 때 `store._recover` 가 살아 있거나 그사이 끝난 실행이 있는 일은 `running` 으로 두고(`kv adopt_runs`), 그 일의 확인 카드도 닫지 않는다. `worker._adopt` 가 같은 엔진·모델로 같은 파일을 처음부터 읽어 이어받는다(새로 띄우지 않음, 일 기록에 "끊지 않고 그대로 이어받았어요"). 그만둔 일의 AI 는 끈다. pid 는 시작 시각(ps lstart)까지 맞아야 같은 것으로 본다.
- approve.py 는 plop 이 다시 켜지는 동안(최대 2분) 확인 카드를 만들지 못해도 거절하지 않고 기다렸다 다시 묻는다.
- **다시 켜기는 기다리지 않는다**: `_restart_ok` — 하는 일이 모두 '파일로 도는 AI 를 기다리는 중'이면 몇 초(`PLOP_RESTART_GATHER`, 기본 8초: 나란히 끝난 고치기 일을 한 번에) 뒤 바로 다시 켠다. 결과를 정리하는 중인 일, 이어받을 수 없는 AI(대화형 Gemini ACP·로컬 모델)가 도는 일, 대화 답을 쓰는 중(최대 2분)이면 그것만 기다린다. 그동안 새 일 꺼내기 멈춤은 예전처럼 `DRAIN` 까지.
- 시험: `tests/fix_parallel_1203_test.py`(44). `tests/parallel_zone_test.py` 는 사본을 끈 때의 구역 나누기를 본다.

## plop 분배표: 일마다 모델·노력을 세밀하게 (alloc.py, 2026-12-03)

공식 기준(노력을 먼저 올리고, 그래도 모자라면 모델을 올림 / 조사·글은 노력을 더 줘도 같음 / 길게 이어지는 코드는 노력이 값을 함)을 바탕으로,
plop 이 아는 다섯 가지로 일마다 한 단계(모델+노력)를 고른다. 기준 값은 코드가 아니라 `cards.json` 의 `engines.<종류>.alloc`.

- 보는 것: 일의 모습(need·level·size, 새로 `feel` 손맛·`risk` 되돌리기 어려움) / 지난 결과(같은 종류·난이도·단계에서 다시 하게 된 비율) / 이 일을 다시 한 횟수 / 한도를 쓰는 빠르기 / 기다리는 사람이 있는가.
- Claude 단계(2026-12-23, 새 모델에 맞춤): 0 sonnet·medium, 1 sonnet·high, 2 opus·medium, 3 opus·high, 4 opus·xhigh, 5 opus·max. 쉬움 0, 보통 3, 어려움 4 에서 출발. 길게 이어지는 코드·판단은 +1, 조사·글·파일은 3 까지만, 5 는 어려운 일을 다시 할 때만(`top.redo`). Fable 은 사람이 고를 때만.
- 다른 AI 의 표도 같은 꼴이다. `quick` 은 바로 할 가벼운 부탁, `base_by_kind` 는 그 종류만 다른 출발 단계(`{"think": {"3": 2}}`). 어떤 AI 만 연결했든 제 표로 돈다(`tests/combo_1224_test.py`).
- 표가 고른 모델이 그대로 일을 맡는다. 그 모델이 없거나 한도로 쉬면 가까운 아래 단계로 간다(model_harness 는 못 쓰는 모델을 거르기만 한다). 모델 자리에 가족 이름("astra")만 적으면 지금 내놓는 첫 모델이다.
- 다시 하게 되면(`redo`·검토 `fix`·별로) 한 칸씩 위로. 먼저 노력, 그다음 모델.
- 한도 빠르기 `ok|tight|crit|reserve`: tight 면 맨 위 노력을 쉬고 비슷한 일은 다른 AI 로, crit 면 보통 일은 가벼운 모델로(같은 AI 안에서. 어렵거나, 크거나, 손맛이 걸린 일은 노력만 낮춘다), reserve(92%~) 면 일은 다른 AI 로. 위험한 일·다시 하는 일은 낮추지 않는다. 대화·나누기는 97% 까지 그대로. `route.save=quality` 면 한도를 보지 않는다.
- 새 항목: `jobs[].pick.alloc = {"step","base","trace":[{"k","t","d"}]}`, `jobs[].pick.how`(왜 이 모델·노력인지 한 줄, `pick.why` 뒤에도 붙음). 나누는 AI 의 답에 `feel`(bool)·`risk`("low"|"high")·`redo`(bool) 가 더해졌고 `jobs.uses` 에 `feel`,`risk` 낱말로 함께 적힌다.
- 사람이 글에서 AI 를 이름으로 정하면("분석은 Gemini로 하고 만들기는 Claude로") 나누는 AI 가 일과 미션마다 `who` 로 적고, 그것이 `jobs.want` 가 된다(걸음마다 정했으면 작은 일도 미션으로 나눈다). 받은 글에 그 이름이 없으면 믿지 않고, 화면에서 고른 AI 가 늘 이긴다. 시험 `tests/who_1223_test.py`.
- 기록: `marks.what` 에 `redo`(끝난 일을 다시 시킴)·`fix`(검토에서 고칠 것)·`pass`(검토 통과), `marks` 에 `model`·`step`·`lv`·`feel` 칸. 표의 `since`(그 표를 쓰기 시작한 날) 뒤에 남은 기록만 배운다: 표가 바뀌면 단계 번호의 뜻이 달라진다. AI 끼리 견줄 때(`route.learn_adj`)는 횟수가 아니라 비율로 보고, `fix` 는 `pass` 와 지우고 남은 만큼만 센다.
- 시험 `tests/alloc_1203_test.py`. 지난 일로 다시 돌려 보기 `/mnt/project-files/ai-system/plop-분배표/replay.py`.

## 1.16.16 결과 화면 단추를 결과에 맞게 (nextact.py, 2026-12-03)
끝난 일 창의 단추가 늘 [열어 보기 | 이어서 말하기] 였던 것을, 서버가 결과마다 골라 준다. 경우를 나열하지 않고 두 갈래를 점수로 합친다.
1) 결과의 모양: 열 수 있는 결과 파일(그림·화면·문서), 결과 말 속 링크 하나, 이 일 때문에 떠 있는 '새 판' 카드, 한도·오류 글뿐인 결과, '별로', 기획·설계를 끝낸 일, 이 일이 남긴 열린 내 할 일.
2) 일을 한 AI 가 끝에 적는 `다음: 단추 이름 | 맡길 말` (최대 두 줄, prompts/work.md). 줄이 아예 없으면 가벼운 모델(report_gate 의 모델)이 보고를 읽고 한 번 정해 jobs.report.next 에 둔다(켤 때 최근 30개도).

- `state.done[].next`, `GET /jobs/:id` 의 `job.next`(끝난 일·멈춘 일), `state.jobs[].next`(멈춘 일만)
  = `[{"id", "label", "do", "place": "dock"|"row", "primary"?: true, ...}]` 중요한 순서. dock 은 아래 단추(최대 둘, primary 가 오른쪽 진한 단추), row 는 몸 아래 한 줄 단추.
- do 와 할 일:
  - `open` 결과 파일 열기(done.file) · `share` 결과 파일 다른 앱으로 보내기 · `link` `url` 열기
  - `follow` `text` 를 이 일에 이어서 맡김 → `POST /jobs/:id/followup {text}`
  - `write` 이어서 말하기 작성칸 열기 (웹은 작성칸이 늘 보여 쓰지 않음)
  - `reply` 묻는 카드에 답 → `POST /msg/:msg/reply {option}` (지금은 새 판 넣기 카드, option 0 = 지금 넣기)
  - `rerun` 알아서 고른 AI 로 다시 → `POST /jobs/:id/config {rerun:true}` · `retry` 멈춘 일 다시 → `POST /jobs/:id/retry` · `cancel` 그만두기 → `POST /jobs/:id/cancel`
  - `redo` 모델·노력 바꿔 다시 하기 창 · `mine` 내 할 일 창(`mine` = state.mine[].id)
- 화면은 모르는 do 를 건너뛴다. next 가 없으면(옛 서버, 설정 `next_actions.off`) 예전 단추.
- 설정 `next_actions`: `off`(싣지 않음), `fill_off`(모델로 채우기 안 함), `backfill_off`(켤 때 옛 결과 채우기 안 함).
- 시험 tests/nextact_test.py (AI 안 부름).
- plain-1203: 결과 대신 한도·오류 안내 글만 온 일은 문지기(outgate.gate)가 모델 없이 우리말 한 줄("사용량 한도에 닿아 결과를 받지 못했어요." 또는 "AI 쪽 오류로 결과를 받지 못했어요.")로 head·said·summary 를 쓰고 report.broken=true. '요약:' 줄이 있는 보고는 보지 않는다. 켤 때 옛 요약(최근 400개)도 같은 식으로 고치고, 그 밖에 영어로 남은 요약은 Sonnet 으로 한 번 옮긴다(설정 next_actions.plain_off 로 끔).

## 넘김 파일과 일 AI 시작 환경 (handoff-1203·harness-1203, 2026-12-03)
- 일이 끝까지 못 가고 끊기면(한도·rate_limit 거절·Gemini quota 안내·빈 결과·끝 줄 없이 죽음·시간 초과·엔진 오류) `data/handoff/<일번호>.md` 에 넘김 파일을 차례 1, 2… 로 적는다(handoff.py, AI 안 부름). 원문·남은 단계·바뀐 파일(고치기 사본이면 사본 기준)·마지막 도구 호출·생각·글, 비밀값은 가림.
- 다음 AI(다른 엔진이든 같은 Claude 의 다른 모델이든)는 새 세션으로 시작하고 prompt 맨 앞에 `[넘겨받은 일] …` + 넘김 파일을 받는다. 같은 엔진·같은 모델이 한도가 풀린 뒤 잇는 때만 `--resume`. 빈 결과로 끊긴 세션(dead_sid)은 이어 시키기가 와도 잇지 않는다.
- 끝남 판정은 engines/base.settle 하나: 한도 안내뿐이면 fail=limit, 빈 결과면 fail=down·subtype=empty(다음 AI 로 넘김). 끝 줄 없이 죽은 실행(no_result)은 fail=down.
- `state.jobs[].handoff`, `state.done[].handoff`, `GET /jobs/:id` 의 `job.handoff` = `{"n": 차례 수, "from": "Claude", "to": "Gemini …", "fail": "limit|empty|down|timeout|other", "file": "data/handoff/N.md"}`. 일 기록 줄: "Claude 한도가 다 돼서 Gemini가 이어서 하고 있어요."
- Claude 일(tools=full)은 켜 둔 플러그인 가운데 일에 맞는 것만 켜고(`--settings` enabledPlugins, kit.py RULES: 앱=swift-lsp·swiftui-pro, 웹=impeccable·modern-web-guidance, hwp=kordoc, 법=korean-law, 코드=security-guidance), 캘린더·메일·드라이브 일이 아니면 claude.ai 커넥터를 빼고(ENABLE_CLAUDEAI_MCP_SERVERS=false) 시작한다. 대화·나누기·검토는 talkfast-1203 lean_args.
- Claude 일·검토는 `--json-schema` 로 끝맺는 칸을 받아(kit.WORK·REVIEW) 예전 `요약:/바뀐 것:/근거:/파일:/다음:/못 한 것:/내가 할 일:`(검토는 `판정:/고칠 것:/요약:/파일:`) 줄로 바꿔 글 끝에 붙인다. 읽는 곳(outgate·nextact·worker)은 그대로. 틀을 못 받으면 글의 줄로 읽는다.
- 설정 `job_kit`: `{"off": false, "schema": true, "plugins": {"이름": "정규식"}, "always": [], "claudeai": "auto|on|off"}`. 시험 tests/handoff_1203_test.py (AI 안 부름).

## 고치기 일 샌드박스 (jobsbox.py, sandbox-1203, 2026-12-03)
자세한 까닭과 규칙은 `jobsbox.py` 맨 위 설명. 여기는 줄임.
- 대상: 사본에서 도는 plop 고치기 일(`fix_workspace` 켬, Claude Code 엔진, 검토 제외). Claude 를 사본 상자 `projects/plop-고치기사본/<번호>` 에서 띄우고 `--settings` 로 macOS 샌드박스(Seatbelt)를 켠다. Bash 와 그 자식 프로그램은 아래 자리 밖에 쓰지 못한다(읽기는 어디든, 비밀 파일 막기는 사용자 설정 그대로). 인터넷·127.0.0.1 은 열려 있음. 샌드박스 전에 ~/Work 에서 시작한 대화를 잇는 일은 예전대로(표시 `data/sandbox/<번호>.json` 으로 가름).
- 설정 `data/config.json` 의 `"job_sandbox": {"fix": true, "off": false, "out_ok": [...], "write": [...], "excluded": [...]}`
  - `out_ok`: 밖에서 다시 돌려도 되는 프로그램 더하기 · `write`: 쓸 수 있는 자리 더하기 · `excluded`: 늘 샌드박스 밖에서 도는 명령 꼴 더하기(기본 `xcrun *`·`xcodebuild *`·`node *`·`swift *`·`open *`·`sips *`)
- 끄기: `"job_sandbox": {"off": true}` 또는 환경 변수 `PLOP_JOB_SANDBOX=0` → 다음 일부터 예전처럼 ~/Work 에서 샌드박스 없이. 샌드박스를 못 켜는 환경이면(`failIfUnavailable: false`) 저절로 없이 돈다.
- 쓸 수 있는 자리: 사본 `<상자>/plop` 와 상자(단 `base`·`prev`·`meta.json` 은 막음) · `drafts/플롭-<번호>`, `drafts/플롭-<번호>-*` · 정리대기 · `$TMPDIR`, `~/.cache`, `~/Library/Caches`, `~/.npm` · 앱(아이폰) 일만 `plop-ios` 원본과 `~/Library/Developer`. 그리고 `write` 로 더한 자리.
- Edit·Write 도구는 샌드박스 밖이라 plop 원본(`projects/plop/**`) 고치기를 `--settings` 의 deny 로 막는다. `~/Work/.claude/settings.json` 의 허락·막기 규칙은 `--settings` 에 옮겨 싣는다.
- 밖에서 다시 돌리기 거르기: AI 가 `dangerouslyDisableSandbox` 로 다시 돌리려 하면 approve.py 가 `jobsbox.escape_ok()` 로 먼저 본다. 통과 조건 = 정해 둔 프로그램(`OUT_OK`: xcrun·simctl·xcodebuild·swift·devicectl·node·open·sips·screencapture·ffmpeg 등 + `out_ok`)이 하나 이상 있고, 나머지는 읽기·흐름 명령(cd·grep·head·ls·jq 등)뿐이고, `>` 쓰기는 쓸 수 있는 자리나 /dev/null 로만. `$(…)`·백틱, rm·mv·cp·python·bash·git·curl·kill 등이 들면, `node -e` 면 거른다. 통과하면 plop 의 보통 허락 길(카드)로, 아니면 묻지 않고 거절하고 까닭(`refuse_text`)을 AI 에 돌려준다.
- 시험 `tests/sandbox_1203_test.py`.

## Claude 사용량 새로 받기 (usagefix-1203, 2026-12-03)
- 까닭: `rate_limit_event` 는 plop 이 Claude 를 돌릴 때만 오고, 지금 Claude Code(2.1.333)는 가장 빠듯한 창(이번 주) 하나만 담는다. 그래서 plop 이 쉬는 동안·다른 곳에서 쓴 몫이 늦게 들어오고 5시간·모델별 한도는 보이지 않았다. 또 다시 켤 때 돌던 AI 의 옛 출력을 다시 읽으며 지난 안내가 줄줄이 들어와 이번 주 % 가 26→38→26… 으로 뒤로 갔다(limit_log 07:49~13:38).
- 이제: `aiusage.refresh`(화면이 상태를 물을 때 5분마다)가 `claude -p --output-format json --strict-mcp-config` 에 `/usage` 를 넣어 공식 사용량 글을 읽는다(모델 안 부름, 토큰 0, 1초쯤). `usage.note_usage_text` → kv `limit_week`·`limit_five`·`limit_week_<모델>`(예 `limit_week_fable`), `usage_cmd_kinds`, `usage_cmd_at`. 글에 없는 창은 지움.
- `rate_limit_event` 는 그대로 받되, 같은 창 안에서 낮아지는 값과 이미 끝난(또는 앞) 창의 안내는 버린다. `/usage` 값은 낮아져도 믿는다.
- `state.usage.plans` 의 Claude 칸: `at`(받은 때), 30분 넘으면 `est`, 모델별 주간 창 `{"name":"이번 주","group":"Fable","pct":68,"reset":…}`.
- 시험 `tests/usagefix_1203_test.py`. 사본 `usage.py.bak-usagefix-1203`, `aiusage.py.bak-usagefix-1203`.

## 일마다 사용량 기록 (meter-1203, 2026-12-03)

plop 이 띄우는 Claude Code 에 OpenTelemetry 를 켜고(`CLAUDE_CODE_ENABLE_TELEMETRY=1`, OTLP http/json), plop 안의 작은 수집기(`otel.py`, 표준 라이브러리만)가 127.0.0.1 의 빈 포트로 받아 `data/meter.db` 에 쌓는다. 켤 때마다 새 열쇠 머리글(`x-plop-meter`)이 맞아야 받는다. 말·답·도구 내용, 메일·계정 번호는 남기지 않는다. 30일 지난 것은 지운다(`meter.keep_days`).

어느 일인지는 자원 속성으로: `plop.job`(대화는 없음), `plop.role`(work·review·talk…), `plop.mcp=plop`(허락 중계 approve.py 를 단 실행).

- `GET /jobs/:id` → `job.meter` (없으면 빠짐). 프로젝트는 딸린 미션까지.
- `GET /jobs/:id/meter` → `{job, meter, collector}`
- `GET /usage/meter?hours=24` (1~720) → `{meter}`: 아래 + `hours, since, jobs, top[{id,title,cost,calls}], collector{on,port,got,bad,err}`
- `state.usage.meter` → 오늘(자정부터) `{cost, calls, jobs, hub_share, asked, denied, errors, since, sub}` (60초 묶음). 기록이 없으면 빠짐.

meter 꼴:
```
{cost, calls, tokens{in,out,cache_read,cache_write}, api_ms,
 models[{model,calls,cost}], roles[{role,calls,cost}],
 tools{n, fail, ms, top[{name,n,fail,ms}]},
 asks{auto(설정·훅이 허용), plop(plop 허락 중계가 허용=user_temporary), kept(늘 허용 기억=user_permanent), denied, by{source|reject:source: n}},
 errors, retries, refusals, hooks_ms, hub_calls, hub_share, first, last,
 lines[화면에 그대로 쓸 줄], say(lines[0])}
```
cost 는 API 값으로 친 것(구독 한도에서 나감). runs 의 cost 와 같은 출처지만 meter 는 요청 하나하나·모델별(하위 AI·가벼운 모델 포함)로 나뉜다.

끄기: `data/config.json` 의 `"meter": {"off": true}` 또는 환경 `PLOP_METER=0`(다시 켜야 적용). 시험 `tests/otel_1203_test.py`. 화면: 웹 끝난 일 창의 "쓴 양" 접기, 사용량 화면의 "오늘 plop 이 쓴 Claude" 줄. 앱은 앱 담당 스레드에 넘김.

## 줄 하나 = 목표 하나 (flow-1203, flow.py)

명세 ai-system/일흐름-정돈/명세.md 2~7절. 옛 칸(state·now·now_ai)은 그대로 두고 더한다.

- `GET /threads`, `GET /threads/:id`, `/projects/cards` 의 줄에 `phase`(me|run|paused|new|done. paused 는 남은 일이 모두 사람이 멈춘 것, state.paused_jobs 와 같은 목록), `need`, `steps`, `sub`, `title_by`(auto|user).
  - `need = {"kind": "ask|pick|ship|stuck", "text", "note"?, "acts": [{"id","label","call"?: {"path","body"}, "open"?: "compose"}], "ref", "step", "open"?: "drafts"}`. 끝난 일을 봐 달라는 것(check)은 답이 없어도 되므로 need 가 아니다: phase 는 new 이고, 결과 카드의 `lines` 에 id `look` 한 줄로 온다(목록정돈-1225).
    단추는 `call` 이 있으면 그 path 로 POST(body 그대로), `open: "compose"` 면 줄 작성칸으로, pick 은 시안 고르기 창(`open: "drafts"`, ref "job:N").
  - `steps = [{"t", "s": "d|r|w|m", "job"?}]` d 끝남 · r 하는 중 · w 기다림 · m 내 차례. 12개까지(앞은 "N걸음 끝남").
  - `sub`: 줄 행 밑글 한 줄(me: need.text · run: 지금 단계 · new·done: 결과 한 줄).
- `POST /threads/:id/seen` 줄을 열면 부른다. seen_at = 지금, 끝낸 일 '확인'(done.fresh)도 내림. 옛 `/jobs/:id/seen` 도 그 줄의 마지막 일이면 줄을 본 것으로.
- `POST /threads/:id/rename` 은 title_by=user(그 뒤 자동으로 바꾸지 않음).
- `GET /inbox` → `{"count": 내 차례 카드 수, "me": [줄], "new": [줄], "news": [{"kind": "msg|due", ...}]}`. 줄은 /threads 와 같은 모양.
- `GET /workbench`는 `{"version": 1, "items": [...]}` 형태로 숨김·보관을 제외한 대화를 한 번씩 돌려준다. 각 항목에 `id, title, project, pinned, phase, sub, updated, engine, model, draft, rev`가 있다. 고정 우선, 상태 순서(me, run·paused, new, done, later), 최근순이다. 엔진·모델이 확인되지 않으면 빈 문자열로 돌려준다. `updated`는 대화, 실행, 초안 중 마지막 활동의 Unix 시각이다. 조회만으로 읽음 상태는 바뀌지 않는다.
- `POST /workbench/:id/draft`에 `{"text": "이어서 쓸 글", "rev": 0}`을 보낸다. 최초 버전은 0, 본문은 최대 4,000 유니코드 스칼라다. 성공하면 `text, rev, at`을 돌려준다. 같은 내용의 재시도는 버전을 올리지 않는다. 공백만 보내면 비운다. 다른 기기에서 먼저 변경한 경우 409, 숨김·보관·존재하지 않는 대화는 404, 형식 오류는 400이다. 전송·승인·메모를 건드리지 않는다. 본문은 같은 plop 에 접근할 수 있는 기기에 공유된다.
- `POST /threads/:id/pin`과 기존 대화 상세·보내기 경로를 재사용한다. 초안은 보내기와 별개로 보관한다.
- `state.inbox = {"count", "new", "pending"}` 배지·위젯·실시간 현황의 "답할 것" 은 이 count. 푸시 배지도 이 값.
- `state.mine[].kind`: check(plop 이 넣은 확인 부탁, 그 줄의 결과 카드에 한 줄로 보임, 내 차례가 아님).
- GET /appfix 는 설치 전 요청의 job, file, at, thread, title, job_title, stage, status를 반환한다. 완료된 실행은 phase=done, pending_app=true이며 작업실에서만 반영 대기로 분류한다. 대화 상세의 delivery에는 각 작업의 단계, 실제 시각과 문구를 보낸다.
- POST /appfix/:job 에 state=progress, at=요청 시각, stage=apply·build·test·install·blocked, 선택 사항 note를 보낸다. 요청서가 바뀌면 409를 반환한다.
- 두 기기의 확인을 마치고 POST /appfix/:job 에 state=in, at, build, summary를 보내면 대기에서 빠지고 설치 이력이 남는다. 같은 완료 처리는 중복 알림을 만들지 않는다. 고친 줄이 설치된 맥 앱 원본에 있고 아이폰에도 직접 설치나 TestFlight 판으로 들어갔으면 서버가 스스로 완료로 바꾼다. 여러 건을 함께 넣을 때는 마지막 건을 제외하고 notify=false를 지원한다.
- 각 일의 apple 사본은 설치한 판의 Swift와 Metal만 포함한다. 사본에서 바꾼 줄은 요청서 옆에 판 번호와 해시가 붙은 패치로 남는다. 요청서 작성만으로 설치되지는 않는다.
- 푸시: 내 차례(등급 1, kind ask 또는 turn, `open: "thread:N"` 또는 옛 ask:N, payload.thread) · 새 결과(등급 4, 제목은 줄 제목, payload.thread). 줄이 이어지는 가운데 걸음의 끝남은 보내지 않는다.
- 제목: plan.md 의 `line_title`(새 줄은 목표로, 잇는 일은 목표가 바뀔 때만), 처음 켤 때 한 번 최근 10일 줄 제목을 목표로 다시 짓기(kv flow_retitle, `flow.retitle_undo` 로 되돌림).
- 일 AI 가 "확인할 것: 이름 | 설명" 줄을 쓰면 kind=check 할 일로 들어간다. 처음 켤 때 남은 AI 할 일을 check·mine·drop 으로 한 번 가른다(kv flow_minesort).

## 직접 돌려 보는 검토 (verify-1203, 2026-12-03)

코드 일과 시작 전 통과 기준이 정해진 일은 끝난 뒤 다른 대화의 AI(Claude·Gemini·Codex)가 macOS 샌드박스 안에서 관련 근거를 직접 확인해 기준마다 판정한다(코드는 못 고침).
안 됨이 있으면 결과를 만든 AI 의 같은 대화로 한 번 고치게 하고 다시 돌려 본다. API 모양은 그대로이고 아래 값만 더해진다.

- 계획: 코드·큰 일·고위험·어려움·주관 판단이 큰 일은 나누기 AI 가 `checks`(통과 기준 1~4개)를 만든다. 다른 계획 검토가 붙으면 그 AI 가 시작 전에 기준을 확정하고, 작성 AI 와 마지막 평가 AI 에 같은 기준을 전달해 `data/verify/<일 번호>.json` {checks, by:"plan", at} 에 남긴다.
- 끝난 뒤: 같은 파일에 `last` {at, ok, who, fixed, checks:[{result:"통과"|"안 됨"|"확인 못 함", criterion, how}], shot, notes}, `rounds` [...]
- jobs[].result_text 끝: `검토: <AI> 직접 돌려 봄 · 통과 (기준 N개 중 통과 M)`, `검토 확인: <결과> · <기준> (<무엇을 돌려 봤나>)` (찍은 사진 경로는 data/verify 의 last.shot 에만)
- 요약(summary) 끝: ` · 직접 돌려 본 검토 통과` 또는 ` · 직접 돌려 본 검토 반영함`. 남은 것이 있으면 ` · 못 한 것: 직접 돌려 본 검토에서 …`
- runs.kind = "verify" (비용·시간 따로)
- 큰 일의 검토(kind review)도 Claude 가 맡으면 같은 판정 줄(확인:/판정:/고칠 것:)
- 설정 data/config.json `verify` {off, who:"code"|"all"|"off", model, effort, rounds, timeout}

## 결과를 요약으로 깔끔하게 (readable-1203, 2026-12-03, readable.py)

사용자: "파일 주소 등은 내가 물어보면 그때야 말하고, 그 외에는 자연어와 요약 등만", "html 을 굳이 들어가서 봐야 되고, 샵 이런 게 그대로 나오고". 명세 ai-system/일흐름-정돈/명세.md 11·12절.

화면으로 나가는 글 (DB 의 글은 그대로, 다음 AI 는 원래 글을 읽는다)
- 마크다운 기호(#, **, 표 |, 백틱, >, 코드 울타리)를 걷는다. 목록은 "· " 줄, 표는 "칸 · 칸" 줄.
- 파일 이름·폴더 위치는 쉬운 말로(.md 글 · .html 화면 · 그림 · 영상 · 문서 · 표 · 코드 · 설정 · 폴더), 조사는 받침에 맞춘다. 인터넷 주소(https)는 그대로.
- 거는 자리: state.talk[].text·event: talk, GET /threads/:id 의 plop 말, state.mine[].title·note, 메신저 글(plop·update·servers 는 위치까지, 바깥 에이전트 글은 기호만), 바깥 알림 제목·글, 끝난 일 보고(head·changes·evidence·missed·said·mine).
- 바로 앞 사용자 말이 위치를 물으면("파일 어디 있어", "위치 알려 줘", "파일 이름 뭐야") 그 답은 위치를 그대로 둔다. 보고 수준이 고급자(pro)면 보고도 위치를 둔다.
- 글 결과의 작은 미리 보기 그림(/done/:id/thumb)도 기호를 걷은 글로 찍는다.

결과 창
- `state.done[].report.more` / `GET /jobs/:id` 의 `job.report.more`: 더 알아둘 것, 3줄까지(일 AI 의 "더 알아둘 것:" 줄).
- `state.done[].show` / `job.show`: 창 안에 바로 보일 것, 차례대로 6개까지.
  `{"kind": "page", "url", "thumb"}` 화면 결과물(찍은 그림이 먼저, 누르면 실제 화면) · `{"kind": "image"|"video"|"pdf", "url"}` ·
  `{"kind": "doc", "url"}` 결과물이 글인 일(url 은 아래 다듬은 글) · `{"kind": "pair", "name", "before", "after"}` 고친 앱의 전후 화면 · 설명 그림은 `{"kind": "image", "caption": "한눈에 보기"}`. caption 은 있을 때만.
  일 AI 가 "보여 줄 것: 경로 | 설명" 줄로 고른다. 줄이 없는 옛 일은 결과 파일 종류로(html·그림·영상은 창에, 글은 제목이 글 만들기일 때만 창에).
- `state.done[].log` / `job.log`: 작업 기록(결과 글) 주소. "과정 보기" 안에서만 연다.
- 옛 칸(file·thumb·explain·shots·path·summary)은 그대로 둔다(옛 앱). 새 화면은 파일 이름·위치 줄, "문서 열기" 단추를 그리지 않는다.

다듬은 글
- `GET /done/:id/doc` → `{"title", "blocks": [...]}` 결과 글(작업 기록 또는 글 결과물). `?html=1` 이면 무채색 한 장짜리 페이지(밝음·어두움).
  blocks: `{"t": "h", "level": 1~3, "text"}` · `{"t": "p", "text"}` · `{"t": "li", "text", "depth": 0|1, "n"?}` · `{"t": "quote", "text"}` · `{"t": "code", "text"}` · `{"t": "table", "rows": [[칸]], "head": bool}` · `{"t": "img", "url", "alt"}`. 글자에는 기호가 없다.
- `GET /done/:id/show/:n` 보여 줄 것 n 번째 파일(html 은 결과 파일과 같은 보안 머리글), `/show/:n/thumb` 미리 보기 그림, `/show/:n/doc` 글이면 다듬은 덩이, `/done/:id/doc/img/:k`·`/show/:n/img/:k` 글 안의 그림.

말이 남는 세 자리 (12절)
- `state.talk[]` 의 plop 줄 가운데 일로 간 것: `kind` = "route"(새 줄을 연 말) | "join"(열린 줄에 이은 말) | "mine"(할 일로 적음), `line` = `{"id", "project", "title", "phase", "now", "result"?}` (phase 는 flow 의 줄 상태). 새 앱의 대화 기록은 이 줄을 글 대신 줄 딱지로 그리고, 상태는 그 자리에서 바뀐다. 옛 text·extra.trace 는 그대로.
- `GET /threads/:id` items 의 plop 말 가운데 중계 말("일로 맡겼어요 · …", "끝났어요 · …", "○○에 이었어요")은 `relay: true`. 새 앱은 그리지 않는다(걸음 카드가 대신). kind 는 옛 앱 때문에 "talk" 그대로.
- (일 799) `GET /threads/:id` items 의 plop 말이 쓰다가 끊겼으면 `failed: true`(state.talk·event: talk 와 같은 뜻). `done` 과 함께 "확인 중 · 답변 끝 · 도중에 멈춤"을 가른다.
- (일 799) 답은 끝났고 이어서 일로 넘어갔으면 그 답의 `extra.then.jobs: [{id}]`(말 자체가 일로 바뀐 `moved` 와 다르다). 지금 상태는 jobs·done 에서 같은 번호를 찾아 보인다.

일 지시문(prompts/work.md) 끝맺는 줄에 "더 알아둘 것:"·"보여 줄 것:" 이 더해지고, 요약·바뀐 것 등에는 파일 이름·위치·기호를 쓰지 않는다. 대화·가벼운 부탁 지시문도 기호·위치는 물을 때만.
끄기: data/config.json `readable` {"off": true} · 부분 {"talk": false} {"show": false} {"line": false}. 시험: tests/readable_1203_test.py.

### 3판(flow-1203, 명세 14절)
- 줄의 `need` 에 `sub`, `show[]`(report.show 틀), `where{how,label,url?}`. 확인 부탁 text 는 부탁하는 한 문장, 단추 "좋아요"/"고칠 곳 말하기". 볼 것도 갈 곳도 없으면 내 차례가 아니라 report.more.
- 줄에 `end{kind result|sofar, head, show, changes_n, job}`. sofar head 는 kv flow_sofar:<줄>.
- GET /threads/:id items 에 `opened`·`step`·`answer`·`moved`. state.talk 에 `kind:"news"`(kv flow_news), line 에 step_i·step_n·step_t.
- work.md "확인할 것: 무엇을 | 볼 것 | 어디서 | 어떻게" → mine.detail. 설정 flow.where_urls {"앱 이름": "주소"}.
- 내용 없이 거둬진 줄은 state='hidden'(kv flow_hidden, flow.unhide_empty 로 되돌림). 끄기: config flow {"hide_off": true, "sofar_off": true}.


## 줄·프로젝트 지우기 (trash-1203)
지우면 바로 목록에서 빠지고 30일 동안 '최근 삭제된 항목'에 남아 되살릴 수 있어요. 지운 줄의 도는 일·기다리는 일·멈춘 일은 함께 그만둬요.
지운 줄의 일과 지운 프로젝트 이름표만 남은 옛 일은 state 의 jobs·done·mine 에서 빠지고, 지운 줄의 말은 state.talk 에서도 빠져요.
- POST /threads/<id>/delete → {"ok", "id", "title", "stopped": [일], "until"}
- POST /threads/<id>/restore → {"ok", "id", "project"} (410: 30일 지남)
- GET  /threads/<id>/delete-info → {"id", "title", "running"}
- POST /projects/delete {"name"} → {"ok", "name", "threads", "stopped", "until"}
- POST /projects/restore {"name"} → {"ok", "name", "threads"}
- GET  /projects/delete-info?name= → {"name", "threads", "running", "exists"}
- GET  /trash → {"days": 30, "projects": [{name, about, threads, deleted_at, left_days}], "threads": [{id, title, project, deleted_at, left_days, project_gone}], "memos": [{id, title, kind, deleted_at, left_days}]}


## 덮어쓰기 지킴 (guard-1203, 2026-12-03)

내 차례 카드(need) 가운데 check·ship 에 더해지는 칸:
- `clash` {text, sub, ai[], live, overlap, at}: 같은 저장소의 다른 작업 폴더·가지가 이 일의 차례가 시작된 뒤 바뀌었을 때만. ai 는 색 점용 키(claude|gemini|codex), 이름은 쓰지 않는다.
- `press`: 큰 단추를 누르면 무엇을 하는지 한 문장(겹칠 때 보여 준다).
- `acts`: check = 좋아요 / 고칠 곳 말하기 / (겹치면) 보류 / 반영하지 않고 끝내기. ship = (겹치면) 맞춰 올리기 / 보류 / 반영하지 않고 끝내기, (아니면) 올리기 / 나중에 / 반영하지 않고 끝내기.
  `place: "more"` 인 단추는 작은 글 단추로(앞 둘은 알약).

- POST /guard/hold {"ref", "thread"?} 보류: 내 차례에서 내려 두고 다른 작업이 20분 조용해지면(길어도 12시간) 다시 내 차례 + 푸시.
- POST /guard/unhold {"ref"}
- POST /guard/skip {"ref", "thread"?} 반영하지 않고 끝내기: 올리기 카드는 거절, 확인 부탁은 지움, 그 일은 kv guard_skip 으로 다음 차례 AI 에게 합치지 말라고 알림, 결과 화면 '올리기' 단추도 뺌.
- POST /guard/ship/<ask> {"how": "rebase"} 맞춰 올리기: 올리기 허락 + 그 차례 AI 에게 최신 위에 다시 맞춰 올리라고 안내.
- GET /guard/line/<줄> 겹침 상태(새로 살핌)와 백업 목록. GET /guard/backups?job=N
- 차례가 시작될 때마다 그 줄이 다룬 저장소의 가지 끝을 data/guard/bak/<일>-<시각>-*.json 에 적고, 저장 안 한 바뀜은 refs/plop/backup/<일>-<시각> 커밋으로 묶는다(작업 폴더는 건드리지 않음, 14일 보관).
- Claude 로 도는 일에는 PreToolUse 훅(guard_hook.py): 강제 올리기 막기, 처음 만지는 저장소 백업, 다른 작업이 손보는 폴더에 처음 쓰려 하면 한 번 멈춤.
- 설정 data/config.json 의 guard: {"off": true} 끄기, {"hook_off": true} 훅만 끄기.


## 아이폰 일꾼 통로 (phone-1203, 2026-12-04)
일 AI 가 결과 끝에 `아이폰: op | {args} | 한 문장` 을 적으면 그 줄의 내 차례(need)가 됩니다. 앱은 사람이 단추를 누를 때만 실행해요.
- need = {"kind": "phone", "text", "sub", "acts": [{"id": "run", "label", "phone": {"op", "args", "back": {"path": "/phone/result"}}}, {"id": "skip", "label": "하지 않기", "call": {"path": "/phone/<n>/skip", "body": {}}}], "ref": "phone:<n>", "step"}
- POST /phone/result {"ref", "thread"?, "op", "ok", "data", "error"} → {"ok", "continued"}. 읽기(calendar.read·reminders.read·contacts.find·photos.find)가 되면 그 일에 결과를 붙여 이어서 시켜요(continued true). 쓰기는 일 기록에 한 줄 남겨요. 두 번 보내면 {"ok", "already"}.
- POST /phone/<n>/skip → {"ok"}
- GET /phone[?all=1] → {"items": [{id, job, op, args, text, label, status(pending|done|failed|skipped), need}], "ops"}
- op 와 args·data 는 앱 담당과 맞춘 약속 그대로: calendar.read/add, reminders.read/add/done, contacts.find, photos.find/album/delete, message.compose, mail.compose, shortcut.run. 막힌 것(받은 문자, 메일 앱, 메모 내용, 사파리 기록)은 없어요.
- 기록은 data 의 kv phone_asks (최근 300개).

## 줄 화면 그 자리 답·차례별 진행 줄 (talkreply-1204)
- 줄에서 이어 말해 일로 간 말도 바로 아래 plop 말풍선(`who: "plop"`, 중계 아님)이 "~할게요" 한 문장으로 온다. 대화 AI 가 바로 쓰거나, 아니면 1~5초 뒤 같은 talk id 의 글이 바뀐다(talk.extra.ack). 일이 끝나도 "끝났어요 · …" 로 덮이지 않는다. 첫 화면에서 보낸 말은 예전 그대로.
- `GET /threads/:id` 의 `kind: "step"` 은 일의 차례마다 하나: `round`(1부터), `s` d|r|w|m, `t`, `at`, `took`, `job`, `ai`, `failed`, `sum`(끝난 차례 결과 한 줄, 마지막 차례 빼고), `now`(하는 중이면 지금 하는 것). 차례를 맡긴 자리(첫 차례는 맡긴 말·답 뒤, 이어 시킨 차례는 그때 답 한 줄 뒤)에 오고 상태가 바뀌어도 자리는 그대로.
- `?steps=2` 를 붙여야 w(차례 기다림)·m(답을 기다림)도 온다(옛 앱은 r 아닌 것을 체크로 그려서).
- 끄기: config `talkreply` {"off": true} 또는 {"fill": false}·{"rounds": false}. 차례 기록 kv `talkreply_rounds`.

## 링크 분석·의도 파악·적용 제안·메모장 (plop-459, 2026-12-06)
유튜브·인스타그램·핀터레스트·웹 링크를 보내면 내용을 읽고 현재 진행 중인 프로그램 목록과 비교해 보낸 의도를 파악한 뒤, 어느 프로그램의 기능에 어떻게 적용할 수 있을지 1~3가지 구체적인 적용 제안을 먼저 건네고, 바로 적용할 항목은 프로그램 작업으로 연결하며 모든 분석 결과는 메모장에 저장해 필요할 때 꺼내 씁니다.
- `state.memos`: `{n, apply_n, recent_at}` (저장된 활성 메모 수, 아직 적용하지 않은 적용 제안 수, 최근 수정 시각)
- `state.talk[].extra.link_memo` 및 `GET /threads/:id` 의 `items[].link_memo`:
  `{id, title, kind, kind_label, url, intent, program, action("apply"|"memo"), apply_plan, proposals:[{program, idea, why?}], tags[], applied?}`
- `GET  /memos[?q=&kind=&program=&action=&archived=0|1&limit=60]` → `{items:[...], counts:{all,apply,youtube,instagram,pinterest,web,note,archived}, programs:[...]}`
- `GET  /memos/:id` → `{item:{..., proposals:[...], raw_notes?}}`
- `POST /memos` `{url?, text?, title?, summary?, intent?, program?, action?, apply_plan?, proposals?, tags?, pinned?, analyze?:bool}` → `{ok, item, updated?}` (또는 `analyze:true` 이면 `{ok, analyzing:true, capture}`)
- `POST /memos/:id` `{title?, summary?, intent?, program?, action?, apply_plan?, proposals?, tags?, pinned?, archived?}` → `{ok, item}`
- `POST /memos/:id/apply` `{program?, line?, note?, proposal_index?}` → `{ok, item, jobs:[...], say}` (선택한 적용 제안 번호 또는 지정 내용으로 현재 프로그램 적용 일을 맡기고 메모에 진행 상태 기록)
- `POST /memos/:id/archive` `{}` → `{ok, item}` (보관. 지우지 않음. `/fold` 와 같음)
- `POST /memos/:id/restore` `{}` → `{ok, item}` (다시 담기. `/unfold` 와 같음)
- 말로 바로 꺼내 쓰기(AI 호출 없음): "메모 보여 줘", "적용 제안 보여 줘", "메모에서 ○○ 찾아 줘", "3번 메모 보여 줘", "3번 메모 2번 제안 적용해 줘", "방금 링크 1번 제안 적용해 줘", "3번 메모 적용해 줘", "방금 링크 plop에 적용해 줘", "메모: 내용", "3번 메모 지워 줘", "메모 되돌려 줘".
- 대화·일 처리 시 질문과 관련된 저장 메모와 적용 제안이 `[저장해 둔 링크·메모]`로 자동 첨부됩니다.

## 한도·꺼짐 동안 온 말 받아 두기 (플롭-481, 2026-12-07, held.py)
한도로 못 답한 말은 실패 줄 대신 '받아 둔 말'(plop.db 표 `held`)에 넣고, 맡을 AI 가 돌아오면 90초 더 모은 뒤 한 번 정리해서 차례로 대화 길로 보낸다. 기획: `_AI작업실/drafts/플롭-481-한도대기-정리분배-기획.md`.
- 받을 때: 대화 답 줄은 `done=true, failed=false`, 글 "받아 뒀어요…", `talk[].extra.held = 받아 둔 말 번호`. 기다리는 말을 가리키는 뒤 말(10분 안, "이 영상"·"이거"·"아까 거"·"그거 말고" …)과 같은 링크를 다시 보낸 말은 AI 가 비어 있어도 같은 묶음으로 받아 둔다(`/capture` 답에 `held` 번호).
- 정리: 때 지난 말("10분 뒤 …")은 건너뜀, 같은 링크만 다시 보낸 말은 접음. 차례 = 앞으로 뺀 것 → 때가 걸린 것 → 짧은 물음 → 링크·자료 → 큰 일, 같은 차례는 먼저 쓴 말부터. 말이 2개 이상이면 정리 한 줄(`talk[].extra.held_batch`)을 남기고 바로 시작한다.
- 나누기: 묶음 하나씩 새 답 줄(`extra.held_send = 묶음 번호, retry_of`)로 대화 길에 보낸다. 또 한도면 그 줄을 지우고 순서 그대로 다시 기다림. 끝나면 원래 줄 끝에 "(기다렸다가 대화 아래쪽에 이어서 답했어요)".
- `state.held` = `{"wait": 기다리는 말 수, "items": [{id, grp, state, why, title, at, note}]}` (기다리는 말이 있을 때만). why: `limit`·`join`·`offline`·`restart`.
- `GET /held` → `{ok, wait, items}` (기다림·보내는 중, 하루 안에 건너뛴·뺀·실패한 것)
- `POST /held/<번호>` `{"act": "drop"}` 빼기 · `{"act": "first"}` 그 묶음을 맨 앞으로 · `{"act": "go"}` 건너뛴·뺀·실패한 말 다시 넣기 → `{ok, items}`
- `POST /capture/held`는 꺼져 있을 때 쓴 글을 최대 50개, 합계 2 MiB까지 받는다. `items`의 각 항목은 `text`, 작성 시각 `at`(초), 선택 번호 `rid`를 담는다. `src`의 기본값은 `phone`이다.
- 번호를 쓰면 모든 글에 서로 다른 번호가 필요하다. 글별 접수 기록은 위의 300건에 포함된다. 같은 글을 다시 보내면 처음 접수를 인정한다. 응답에는 `ok`, 접수를 확인한 수 `held`, 대기 중인 수 `wait`, 작성 순서대로 확인한 번호 목록 `accepted`가 들어간다. 일부만 처리된 뒤 연결이 끊겨도 같은 번호와 글, 시각, 출처로 재시도한다.
- 번호 없는 예전 요청은 한 글이면 기존 `/capture` 동작을 따르고 둘 이상이면 `ok`, `held`, `wait`를 돌려준다. 앱에서 대화·AI·참조를 지정한 글은 개별 `/capture`로 보낸다.
- 텔레그램: 켜진 뒤 받은 밀린 글 가운데 plop 이 켜지기 전에 쓴 것은 받아 둔다. 켜질 때 재시작으로 끊긴 대화("서버가 다시 켜져서 답이 끊겼어요")와 보내던 중이던 묶음도 다시 기다림으로.
- talkretry 는 `extra.held`·`held_send` 줄을 다시 하지 않는다(옛 실패 줄만 맡음). held 가 붙지 않으면 예전처럼 실패 줄 + talkretry.

## 일 카드 어림·쓴 양, 끝난 카드 거두기, 줄 닫기 지킴 (cardinfo-1210, 2026-12-10, cardinfo.py)
로드맵 1단계. 끄기: config `cardinfo` {"off": true}.
- 어림 `state.jobs[].estimate` (예전 그대로 + 바뀐 것): 일을 실제로 맡을 AI 가 정해지면(시작·이어서 시킴) 그 AI 기준으로 다시 적는다. 종량제 열쇠 AI(Claude API)는 한도 % 대신 `limit = {"money": {"min","max"}, "text": "종량제 $0.50~1.50"}`(`limit.five` 없음). 이어서 시킨 차례는 `basis` 가 "이어서 시킨 차례예요. …"로 시작.
  화면 한 줄: `estimate.text` (예 "10~20분 · 5시간 한도의 약 1%").
- 쓴 양 `state.done[].used`, `GET /jobs/:id` 의 `job.used`(끝난 일: 마지막 결과, 하는 중: 지금까지), `state.jobs[].used`(하는 중인 일만):
  `{"sec", "time": "12분", "cost": 셈 값($, 구독 AI 는 실제로 내는 돈 아님), "money"?: 종량제로 실제 낸 돈($), "five"?: 5시간 한도 %, "week"?: 이번 주 한도 %, "who": ["Claude"], "text": 한 줄, "so_far"?: true}`
  text 예: "12분 · 5시간 한도 약 2%" / "3분 · 종량제 $0.40" / "5분"(Gemini) / "지금까지 2분 · 5시간 한도 1% 안쪽". 결과가 여러 번 나온 일은 그 결과와 앞 결과 사이의 실행만 센다(딸린 미션 포함).
- 끝난 카드 거두기 `state.done[].closed` = `{"why": "newer"|"again", "text": "새 결과가 나왔어요"|"이어서 하는 중이에요"}`. closed 가 있으면 `next` 에는 보기 단추(open·share·link)만 남고 primary 가 없다. **화면 규칙 하나: closed 가 있으면 행동 단추(이어서 맡기기·다시 하기·새 판 넣기 등)를 그리지 않는다.**
- 줄 닫기 지킴: `POST /threads/:id/delete`, `POST /projects/delete` 는 AI 가 아직 도는(planning·queued·running) 일, 사람 답을 기다리는(막는 확인 카드) 일, 앱에 넣기를 기다리는 고침(flow appfix)이 있으면 **409** 와 까닭 한 줄("AI 가 아직 하는 일이 1개 있어 닫지 않았어요. 끝난 뒤 닫거나, 멈추고 닫을 수 있어요."). 그래도 닫으려면 몸에 `{"force": true, "why"?: "까닭"}`. 그러면 닫고 답에 `why`, 멈춘 일마다 기록 "줄을 닫아서 멈췄어요. …", `GET /trash` 의 `threads[].why`. 되살리면 why 를 지움.
  `GET /threads/:id/delete-info`·`GET /projects/delete-info` 에 `busy`(도는 일 수)·`waiting`(답 기다리는 일 수)·`can_close`·`why` 를 더 싣는다. 앱은 can_close 가 false 면 알림에 why 를 보이고 "멈추고 닫기"에서 force 를 보낸다.
- 분배(route.py·worker.py·cards.json): ① cards.json `engines.agy.first_if_alike: true` + `good.simple 0.5`. 어렵지 않고(보통 이하), 크지 않고, 손맛·위험·다시 고치기가 없는 일에서 점수가 비슷하면 Gemini 가 먼저(`pick.by = "alike"`, 까닭 "… 어느 AI 든 비슷해서 Gemini에게 먼저 맡겼어요."). 보통 난이도의 code·think 는 그대로 적힌 순서. 끄기: 설정 `engines.gemini.first_if_alike: false`. ② 한도·실패로 넘겨받은 AI 가 이어 해도 `pick.fell: true` 가 남아, 다음 이어 하기에서 이 일에 맞는 AI 를 다시 고른다(다른 AI 면 맡긴 말·이어서 시킨 말·앞 결과 끝부분·넘김 파일과 함께 새로 시작). 사람이 고르지 않았는데 종량제 AI 가 맡은 일도 같게 본다.
- 시험 `tests/cardinfo_1210_test.py`(44).

## 바깥 신호로 먼저 시작 (signals-1210)
- 서버 꺼짐(설정 signals.server.targets, 1분마다, 2번 잇달아 응답 없음)·GitHub Actions 실패(gh, 10분마다, 최근 14일 올린 저장소 10개)·곧 있는 일정·답이 필요한 새 메일(Claude 계정의 연결을 haiku 가 읽기 도구로만, 30분마다)·`POST /signal` 이 오면 plop 이 줄을 열고 내 차례로 묻는다.
- 줄의 `need.kind = "signal"`, `need.acts` = `go`(맡기기)·`skip`(괜찮아요)·`trust`(늘 맡기기, 목록 밖일 때만), `need.source`, `need.note`(목록 밖 설명). 서버가 다시 켜지면 카드는 저절로 내려가고 줄에 한 줄.
- `GET /signals` → `{"sources": [{id, label, on, do, every, last, error}], "allow": {소스: [믿는 곳]}, "recent": [...]}`. 캘린더·메일은 처음엔 꺼짐.
- `POST /signals/source/:id {"on": bool, "do": "ask"|"run"}` 켜고 끄기, run 은 목록에 있는 곳일 때만 묻지 않고 맡김.
- `POST /signals/allow {"source", "who", "add": bool}` 누가 시킬 수 있는지(메일 주소·"@도메인"·저장소 "owner/*"). GitHub 은 로그인한 계정 저장소가 저절로 믿는 곳.
- `POST /signal {"title", "text"?, "who"?, "project"?, "id"?}` 헤더 `X-Plop-Key`(단축어 열쇠). 같은 id 는 한 번만.
- `POST /signals/:n/go|skip|trust`. 맡길 때 바깥 글은 구분선 안 자료로만 넘기고 지시는 따르지 않게 한다. 신호 글은 예약으로 읽지 않고, 사람이 아닌 곳에서 생긴 예약은 멈춤으로 시작.
- `state.signals = {"on": [켜진 것], "new": 답 기다리는 신호 수}`. 시험 `tests/signals_1210_test.py`.


## 내 기능 (addons-1210)

사용자가 자기 일에 맞춰 붙이는 작은 에이전트. 틀만 plop 에 있고 기능은 `data/addons/<이름>/addon.json`(+ `prompt.md`)에 둔다.
자세한 모양은 addons.py 맨 위 설명과 docs/내-기능.md.

- `GET /addons` → `{"addons": [{"id","name","on","busy","when","ask","error","last": {"at","ok","note","did"}}], "dir"}`
- `POST /addons/<이름>` `{"on": bool}` 켜고 끄기 (kv addons_on, addon.json 보다 이김)
- `POST /addons/<이름>/run` 지금 한 번 (PLOP_MANUAL=1, 이미 한 것도). 도는 중이면 409
- `state.addons` 는 GET /addons 의 addons 와 같다.
- plop 에 기능의 ask 말이 든 짧은 부탁(한 줄·40자 안·물음 아님)을 쓰면 일 목록에 넣지 않고 그 기능을 지금 한 번 돌리고 대화에 "시작할게요"로 답한다.
- 명령(fetch·apply)은 화면·바깥에서 새로 적을 수 없다(남이 명령을 심지 못하게). Mac 의 자료 폴더에서만.


## 내 에이전트의 머리 (brain-1210)

내 스크립트·봇이 로컬 모델(LM Studio·Ollama)을 부르던 OpenAI 호환 주소를 `http://127.0.0.1:8787/v1` 로 바꾸면 plop 의 AI 가 대신 답한다.
이 Mac 안에서 온 부름만 받는다(터널로 온 것은 401). 자세히는 brain.py 맨 위 설명.

- `GET /v1/models` → `plop`, `plop-light`, `plop-deep` (+ config brain.alias)
- `POST /v1/chat/completions` messages·max_tokens·temperature·reasoning_effort·response_format → OpenAI 응답 모양(+ `plop.weight`, `plop.engine`). stream 은 아직 없음
- 부른 쪽은 `X-LLM-Client` 머리로 적어 `state.brains` = `[{"who","last","calls","fails","weight","engine","sec"}]`
- 끄기 config `brain: {"off": true}`

## 메모: 담기 → 곱씹기 → 꺼내 묻기 (memo-1210, memo.py)

링크만 보내거나 "메모: …"·"… 메모해 둬"라고 하면 바로 답하지 않고 조용히 담는다(말풍선은 "담아 뒀어요." 한 줄, `talk.extra.memo = {id, n}`).
"이거 뭐야"처럼 한마디라도 물었으면 예전처럼 바로 답하고, 그 링크는 메모에도 남는다. 답 끝의 긴 메모 안내와 적용 제안 단추는 없다.
뒤에서 가벼운 AI 가 읽고 생각을 적는다. 기준 넷(쓸 곳 분명·작고 되돌릴 수 있음·지금이 때·방해 아님)을 모두 넘은 것만 하루 하나, 닿는 프로젝트에 줄을 열어 '내 차례' 카드로 묻는다.
예전 링크 메모장(459)과 '찾아 둔 것'의 보관은 이 메모로 합쳤다(같은 memos 표. 보관하면 `origin: "found"` 메모가 생기고 "이렇게 적용해 볼까요?" 카드는 내지 않는다).

- `GET /memos[?state=kept|applied|folded|all][&q=찾을 말]` →
  `{items: [메모], groups: [{id, title, line, n}], out: 꺼낸 메모 id|null, seg: {kept, applied, folded, reading, out, fresh}, counts, programs, info}`
  items 차례: 꺼낸 것, 읽는 중, 새 생각이 달린 것, 그다음 최근 순. `state=kept` 는 reading·kept·out 을 함께 준다(화면의 "담아 둠").
- 메모 하나: `{id, kind: youtube|instagram|pinterest|web|note, origin: link|note|found, url, source, title, say(함께 적은 말·직접 적은 글),
  state: reading|kept|out|applied|folded, fresh(새 생각, 아직 안 봄), line(목록 한 줄 생각), gist(요지), where(쓸 곳), cost(드는 품), block(걸리는 것),
  step(해 본다면), group(묶음 id|null), log: [{day: "12월 9일", at, text}], files: [{n, kind: 사진|음성|문서|영상, name, view: image|pdf|text|audio|file, url: "/memos/<n>/files/<i>"}], created, updated}`
  꺼낸 것(out)은 `ask`(묻는 말)·`why`(지금인 까닭)·`thread_id`, 적용한 것은 `thread_id`·`thread`(줄 이름)가 더 온다. 예전 칸(summary, program, proposals …)도 그대로 온다.
- `POST /memos {text}` 담기(링크면 링크마다 하나, 최대 6) → `{ok, item, items, say, again}`. 같은 링크를 또 보내면 새로 만들지 않고 `again: true`.
- `GET /memos/<n>` → `{item}` · `POST /memos/<n>/seen` 새 생각 고리 끄기(메모를 열 때)
- `POST /memos/<n>/apply {note?, line?}` 적용하기: '해 본다면' 한 걸음을 일로 맡긴다. 꺼낸 것이면 그 줄에 붙는다 → `{ok, item, jobs, thread, say}`
- `POST /memos/<n>/later` 나중에(꺼낸 것만): 다시 담아 두고 사정이 바뀔 때까지 묻지 않는다. 꺼내며 연 줄은 거둔다. 아니면 409
- `POST /memos/<n>/fold` 보관 · `/unfold` 다시 담기(예전 `/archive`·`/restore` 도 같다). 적용했던 메모를 다시 담으면 적용함으로 돌아간다
- 메모 점검 1217(화면 낱말: 담아 둠 · 찾아 온 것 · 적용함 · 보관, 꺼낸 카드는 "plop 의 제안", 단추는 AI에게 맡기기 · 나중에 · 내일 알려 주기)
  - `POST /memos/<n>/apply {to: "remind"}` 내일 알려 주기(`when` 에 때를 주면 그때. "금요일", "2027-01-05 09:00"): 메모는 담아 둔 채(state kept) 알림만 건다. 메모에 `remind: {line, day, sched}` 가 붙고 두 번 누르면 `{ok: false, why}`
  - `POST /memos/<n>/unremind` 걸어 둔 알림 취소 · `POST /memos/<n>/unapply` 적용 되돌리기(아직 시작 안 한 일은 그만두고 담아 둠으로, 적용한 메모가 아니면 400)
  - `POST /memos/<n>/edit {title?, text?}` 글 고치기(text 는 직접 적은 메모의 글·링크 메모면 함께 적은 말. 글이 바뀌면 plop 이 다시 본다)
  - `POST /memos/<n>/delete` 삭제(최근 삭제된 항목으로, 30일) · `POST /memos/<n>/undelete` 되살리기 · `POST /memos/clear {state: "folded"}` 보관한 메모 한꺼번에 삭제 → `{ok, n, say}`
  - 지운 메모는 `GET /trash` 의 `memos: [{id, title, kind, deleted_at, left_days}]`, 완전히 지우기는 `POST /trash/purge {memo: id}`(`{all: true}` 에도 들어간다)
  - 찾아 온 것: `GET /suggest` 에 `hidden`(관심 없음으로 넘긴 것, 최근 20) · `POST /suggest/<id>/unhide` 관심 없음 되돌리기
  - 일정: `GET /days` 의 plop 일정은 `{title, sched, live, time?}`. `live` 면 `POST /schedule/<sched> {text?, when?}` 로 이름·때를 고치고 `/schedule/<sched>/cancel` 로 지운다
- `POST /memos/<n>/note {text}` 생각 덧붙이기(plop 이 그 말을 넣어 다시 본다) · `POST /memos/<n>/relook` 지금 다시 보게 하기
- 붙이기(플롭-526): `POST /memos` 와 `POST /memos/<n>/note` 에 `files: [{type, data(base64), name?}]`(/capture 와 같은 꼴·같은 크기 규칙). 대화창과 같은 `_AI작업실/첨부/날짜/` 에 저장하고 메모의 `files` 에 둔다. 글 없이 붙인 것만 보내도 된다(제목은 "사진 1장" 처럼). 받지 않는 형식은 415.
  `GET /memos/<n>/files/<i>` 붙인 것 하나(Range 됨). 자리는 표에서만 꺼내고 첨부 폴더 밖이면 404. 한글·워드처럼 볼 수 없는 문서는 내려받기로 준다.
- 줄의 `need.kind = "memo"`: `{text: 묻는 말, sub: 지금인 까닭, note: "쓸 곳 · 드는 품", memo: 메모 id, ref: "memo:<n>",
  acts: [{id: "apply", label: "AI에게 맡기기", call: {path: "/memos/<n>/apply", body: {to: "task"}}}, {id: "later", label: "나중에", call: {path: "/memos/<n>/later", body: {}}}, {id: "remind", label: "내일 알려 주기", call: {path: "/memos/<n>/apply", body: {to: "remind"}}}]}`
  (몸으로 하는 걸음이면 내일 알려 주기 · 나중에 둘. 단추를 둘만 그리는 화면도 앞의 둘로 고를 수 있게 이 차례로 준다)
  푸시는 내 차례 한 번(`nid: "memo-<n>"`, `open: "thread:<줄>"`).
- `state.memos = {n: 담아 둔 수, out: 꺼낸 메모 id|null, fresh: 새 생각 수, reading: 읽는 중 수, apply_n, recent_at}`
  서랍 '메모' 줄의 방울: out 이 있으면 가득, reading>0 이면 숨 쉼, fresh>0 이면 고리, 아니면 작은 점.
- 설정 `config.json` 의 `"memo"`: `{on, quiet(링크만 보내면 조용히 담기), per_hour 6, per_day 30, out_per_day 1, max_turns 3, fit 70, live_days 14, move_hours 48, rest_hours 3(담은 뒤 이만큼은 꺼내 묻지 않음)}`
  끄려면 `"memo": {"on": false}` (조용히 담기만 끄려면 `"quiet": false`). 뒤에서 읽는 일은 일꾼이 멈춰 있어도 돈다(대화 답과 같은 길). 적용한 일은 일꾼 차례를 기다린다.
- 넣는 법·되돌리기: `python3 tmp/memo-1210/apply_memo.py <plop 폴더>` (고치기 전 파일은 `*.bak-memo-1210`). 시험 `python3 tests/memo_1210_test.py`.


## 판단 한 줄 (judge-1210)
- 일 AI 가 끝맺는 줄에 `판단: 더 나은 길|득실|위험 | 한 문장` 을 적으면(뚜렷할 때만) 보고에 `judge {kind: better|trade|risk, label, text}`.
- 나오는 곳: `state.done[].report.judge`, `GET /jobs/:id` 의 `report.judge`. 결과 화면 맨 위(요약 위)에 한 줄로 보인다. 없으면 칸이 없다.
- 권하는 말·빈말·영어·요약과 같은 말은 버리고, 같은 말인 `report.more` 줄은 뺀다. 끄기 `config.judge.off`.

## 월요일 대청소 (tidyweek-1210)
- `GET /tidyweek` (이 Mac 안에서만): `{v, items:[{area: 안 쓰는 기능|겹치는 문구|합칠 코드|쌓인 찌꺼기, level: ok|look, text, suggest, detail?}], facts}`. 읽기만.
- 주소마다 하루 단위로 불린 횟수를 `data/route_hits.json` 에 센다(10분마다 저장). 14일 넘게 모이면 4주 동안 안 쓰인 기능 묶음을 알려 준다.
- 월요일 08:30 설정 점검(harness-check)이 이것과 같은 날 '이번 주 살펴볼 도구'를 한 보고서 "월요일 점검"으로 묶어 끝남 카드 한 장으로 낸다. 끄기 `config.tidyweek.off`, 앱 원본 자리 `config.tidyweek.app_dirs`.

## 기억 한 장·내 기능 표준 꼴 (2026-12-10, memsheet-1210)
- 기억의 원본은 마크다운 파일이다. `data/memory/나.md`(나를 기억하기, "- " 한 줄 = 기억 하나, `## 기준·답하는 방식·자리·나에 대해·그 밖` 칸이 종류, 줄 끝 `(고정)`) 와 `data/memory/프로젝트/<이름>.md`(그 프로젝트 일·대화에만 건네는 자유 글). Mac 편집기로 고쳐도 다음 대화부터 쓴다. `/me` 주소는 그대로이고 `src` 에 `sheet`(한 장에서 고침)가 더해졌다. `GET /me` 에 `sheet: {"id": "me", "skipped": [...]}`.
- `GET /memory` → `{"sheets": [{"id": "me"|"p-<10자>", "title", "kind": "me"|"project", "n", "updated", "old"?}], "dir"}` (나 + 켜진 프로젝트 + 이름이 바뀐 옛 한 장)
- `GET /memory/:id` → `{"id","title","kind","text","ver","n","updated","hint"}` · `POST /memory/:id {"text", "ver"?}` 한 장 통째로 저장. ver 가 지금 것과 다르면 409. 답에 `skipped: [{"line","why"}]`(비밀처럼 보여 뺀 줄).
- 대화 AI 는 프로젝트에서 온 말(줄의 프로젝트, 말 끝 "(프로젝트: 이름)")이면 그 한 장을 받고, 그 프로젝트에만 쓰일 사정은 `[기억 프로젝트] 문장` 으로 남긴다(답 끝 알림 "'이름' 기억에 적어 둘게요: …"). 일 AI 는 jobs.topic 의 한 장을 받는다.
- `GET /addons` 의 각 기능에 표준 꼴: `kind` "agent"|"tool", `made` "me"|"app"|"plop", `made_label`, `builtin`, `removable`, `job`, `use`(도구가 언제 쓰이는지), `input`, `output`, `perms: [{"id","label"}]`. 도구는 정한 때·지금 한 번·부를 말이 없고, 켜진 도구만 일 지시문 끝 `[붙여 둔 도구]` 에 들어간다. plop 코드에 딸린 도구(`addons_builtin/`, 지금 `newapp` 새 아이폰 앱 만들기)는 끄기만 된다(떼기 403).
- plop 이 새로 만든 도구는 Mac 안에서 `python3 addons.py tool --id … --name … --when … --cmd … [--doc --input --output --perms --job]` 으로 붙인다. 주소로는 도구를 만들 수 없다.


## 말로 기능 붙이기 (addonplan-1210)
- POST /addons/plan {"text", "wait"?} → {"plan"}. 기본은 바로 state "thinking" 으로 돌려주고 뒤에서 짬(wait true 면 다 짠 뒤).
- GET /addons/plan/<id> · GET /addons/plans
- POST /addons/plan/<id>/revise {"text"} · POST /addons/plan/<id>/attach {"as_new"?} → {"plan","note","addons"…} · POST /addons/plan/<id>/drop
- plan = {"id","state": thinking|draft|failed|attached|sent|dropped,"text","changes","fit": addon|same|mac|not,"view":{"name","about","when","when_label","input","output","perms":[{id,label}],"ask","links","needs","prompt","same"?},"why","check","mac_task","not_why","say","acts"(draft 일 때),"thread","addon","job","error"}
- 작성칸에서 온 안은 줄을 열고 need.kind "addon_plan"(acts 붙이기·그만두기 등), 대화 extra {"addon_plan": id}, 알림 nid "addonplan-<id>".

## 키 보관소와 키 빌려주기 (vault-1210, keybox.py·keylend.py·tools/keyhelper)

키는 Mac 열쇠고리에만 두고, 꺼내는 것은 서명된 도우미 `bin/plop-keyhelper` 하나뿐이에요. 도우미는 "launchd 가 띄운 이 plop 의 server.py" 가 부를 때만 값을 내줘요(만들 때 plop 자리와 서버 파이썬의 서명을 박음). AI 는 키 값을 받지 않고, 일마다 받은 표(`plop_vt_…`)로 plop 의 문을 거쳐 써요.

- `GET /keybox` → `keys[]`(`name`, `last4`, `hosts[]`, `auth` bearer|x-api-key|x-goog-api-key|query-key, `ask` once|job|always, `limit` 한 달 횟수, `month` {n,tin,tout}, `recent[]` {job,title,at,n}, `paused_until`), `old_waiting[]`, `old_left[]`, `plain[]`(이름·까닭만), `store`, `helper`, `locked`, `can_write`
- `POST /keybox` (Mac 안에서만, 바깥은 로그인 확인 enforce 때만)
  - `{"action":"put","name","value","hosts":[..],"auth","ask","limit"}` 맡기기(같은 이름이면 바꿈)
  - `{"action":"policy","name","hosts","auth","ask","limit"}` · `{"action":"remove","name"}`
  - `{"action":"migrate"}` 옛 키 파일(data/secrets/*, data/shortcut.key)을 같은 이름으로 옮김(옛 파일은 남김)
  - `{"action":"clean","confirm":"평문 사본 지우기","names":[..]}` 옮긴 평문 사본을 덮어쓴 뒤 지움(터널로는 안 됨)
- `GET /internal/keybox/page` 키 맡기는 Mac 화면(web/keys.html, 이 Mac 에서만)
- 일 AI 의 문: `$PLOP_VAULT_URL/<키 이름>/<원래 경로>` (127.0.0.1 만). 키 자리(Authorization Bearer·x-api-key·x-goog-api-key·api-key·X-Plop-Token·?key=)에 `$PLOP_VAULT_TICKET`. plop 이 갈 곳(hosts)·폰 허락(키 카드 kind "키", note once|always)·한 달 한도를 본 뒤 진짜 키를 붙여 보내고, 답에서 진짜 키는 가려요. 일이 끝나면 표는 못 써요. 다른 일의 표를 가진 프로그램이 보내면 403.
  - 환경 이름에 KEY·TOKEN 을 넣지 않은 까닭: Codex 등은 그런 이름의 환경 변수를 셸에 넘기지 않아요.
- `GET /jobs/:id` 의 `job.keys_used` {keys, count, line}
- 기록: `data/keybox.db`(tokens·grants·uses). 값(돈)은 meter.db 쪽, 여기엔 횟수·토큰만.
- 잔액 없음 답을 받으면 그 키는 6시간 쉬고 알림(open "keys").
- 막는 것(permissions 종류 keybox, 설정과 상관없이 막음): security 의 꺼내기·내보내기·풀기·접근 목록 바꾸기·넣기·지우기, 도우미 직접 부르기·바꾸기, 열쇠고리 파일 읽기, DYLD 끼워 넣기, 파일로 써서 돌리기도. 설치판(`protect_self`)은 일 AI 가 plop 코드 폴더를 고치는 것도 막음.
- 시험: `tests/keybox_test.py`(21), `tests/keylend_1210_test.py`(57), 진짜 열쇠고리 `bash tests/keyhelper_e2e.sh`(11).

## 남이 설치하는 길 (vault-1210, tools/install·tools/release)

- 꾸러미 만들기: `python3 tools/release/build_release.py [--out 폴더] [--zip]` → `plop-<판>/설치하기.command · 지우기.command · 읽어보기.txt · app/`. 개인 자료·기록·백업·시험·터널·이 Mac 전용 파일은 빼고, "사용자"은 "사용자"로. 집 경로·계정·키 모양이 남으면 멈춤.
- 받는 디스크 이미지: `build_release.py --app` → `plop-<판>.dmg`(tools/setup/dmg.py). 보이는 것은 plop.app 하나이고, 두 번 누르면 스스로 응용 프로그램 폴더에 들어감. plop.app(tools/setup, macOS 13 이상)이 창 하나에서 깔고·올리고·지우며, 설치 스크립트·서버·Mac 앱은 그 안 `Contents/Resources` 에 있음. 처음 설정이 끝나면 macOS 26 이상에서는 Mac 앱이 그 자리를 이어받고, 그 아래에서는 그 창이 그대로 plop 화면이 됨. 숨은 이름 "plop 설치.app" 은 1.17.1 까지의 plop 이 새 판을 받을 때 찾는 것이라 남겨 둠.
- 설치하기: 새 파일을 `~/Library/Application Support/plop/.new` 에 모두 갖춘 뒤에야 쓰던 plop 을 끄고 `{app,plop.app}` 을 바꿔 끼움 → 처음 설정(`first_config.py`, 깔린 claude·gemini·codex 로 역할, 작업 폴더 `~/plop/작업실`, self_restart 끔, protect_self 켬) → 키 보관소 도우미 → `~/Library/LaunchAgents/app.plop.server.plist`(PLOP_DATA·PLOP_SERVER_PORT) → 켜질 때까지 확인 → 화면 열기. 어디서 멈추든 쓰던 판과 등록 파일로 저절로 돌아감. 다시 열면 새 판으로 바꾸고 설정·기록은 그대로.
- 서버를 돌리는 묶음(`plop.app`, tools/runtime): 제 이름과 서명을 가진 실행기와 파이썬. 그래서 시스템 설정의 권한·로그인 항목 목록에 "plop" 으로 보이고, Apple 명령어 도구가 없어도 됨(코드 일을 맡길 때만 필요. 없는 Mac 에서 AI 가 git·python3 을 불러도 받기 창이 뜨지 않게 `tools/standin` 이 대신 받음, devkit.py). 새 판에서도 내용이 같으면 바꾸지 않음. 묶음이 없거나 안 도는 Mac(인텔)은 전처럼 명령어 도구의 파이썬을 씀.
- 창이 읽을 줄: `PLOP_PROGRESS=1` 이면 `@plop step files|backup|start|app`, `@plop fail tools|agents|space|copy|config|register|start`, `@plop done <포트>`.
- 시험: `tests/install_1222_test.py`(34, 흉내 낸 Mac), `tests/devkit_1222_test.py`(26), 진짜 설치 파일로는 `.github/scripts/mac-install.sh`(GitHub 의 깨끗한 Mac).
- 지우기: 끄고, 따로 돌던 AI 일도 멈추고, 휴지통으로. 설정·기록·열쇠고리의 키는 물어보고. 옮기지 못한 것이 있으면 알리고 실패로 끝남.
  - `POST /remove {keep}` 이 Mac 의 화면에서만(다른 기기·중계·AI 일은 403). 답을 준 뒤 지우기 스크립트가 따로 돌아 서버까지 끔. `keep` 이 참이면 자료는 그대로. 설치판이 아니면 409, 그때 `GET /update` 의 `remove` 도 false.

### 처음 만나는 화면 (welcome-1222, web/welcome)

- `GET /welcome/`: 인사 → 준비 → AI 연결 → Mac 권한 → 얼마나 알아서 → iPhone → 홈. plop.app 의 창과 브라우저가 같은 화면을 씀(앱은 파일을 바로 열고 서버에 묻는 말을 대신 전함). 브라우저로 열면 AI 연결부터, `/welcome/#ai` 는 AI 연결만, `/welcome/#remove` 는 지우기.
- 처음 설정을 마치지 않은 plop 의 첫 화면(`/`)은 여기로 옮겨 감. 설정 > 도움말의 "처음 안내 다시 보기"도 여기. 다시 볼 때는 바꾼 것만 저장.
- `GET /firstrun` · `POST /firstrun {folders, perm, awake}` 마침(`done_at`). `GET /state` 의 `firstrun {show, todo, no_ai?}`: `no_ai` 는 켠 뒤 한 번 찾아본 다음에도 쓸 수 있는 AI 가 없을 때만.
- `GET /internal/direct/access`(이 Mac 에서만): `files` 참·거짓·null(아직 안 물음), `folders [{id, name, ok}]`, `accessibility`, `screen`, `disk`, `automation`, `control {name, quick}`. `control` 은 앱을 대신 누르는 권한이 이 macOS 에서 불리는 이름과, 켜기 한 번으로 되는지. macOS 27.3 부터는 사람이 목록에 직접 더하고 암호를 넣어야 해서 `quick` 이 false 이고, 처음 설정에서 묻지 않음.
- `POST /internal/direct {action: "settings", pane}`: 아직 안 켠 권한이면 먼저 요청함. macOS 가 묻는 창을 띄우면 그 창의 단추가 시스템 설정으로 데려가므로 여기서는 열지 않고, 묻지 않으면 맞는 칸을 엶. `files` 는 처음에는 macOS 가 폴더마다 바로 물음.
- 시험: `tests/welcome_1222_test.py`, `tests/welcome_browser_test.cjs`(15), `tests/direct_test.py`(39).

## 시작 전 브리프 카드 (brief-523, brief.py)

- 새로 만들기 일(나누는 AI 의 `make`, 없으면 낱말 짐작) 가운데 물을 만한 것만 시작 직전에 확인 카드 하나를 올려요. 금방 끝날 일은 묻지 않고, 코드 일이거나 크거나 한도를 넘을 수 있거나 더 좋은 방법이 있을 때 물어요(brief._worth). 그림 한 장, 글 한 편은 바로 시작해요.
- 나누는 AI(prompts/plan.md) 항목에 `make`, `brief {goal, better, scope}` 를 더했어요. kv `brief:<일>` 에 적어 둠.
- `asks[]`: kind `"시작 전"`, `brief` [{k, v}] 는 알려 줄 것이 있는 줄만(끝나면 생기는 것·더 좋은 방법·만들 것·걸리는 시간), `yes_label` 은 하는 일의 이름("만들기", 모르면 "시작하기"), `no_label` "나중에". 옛 칸 say·does·if_yes·if_no 도 함께.
- 내 차례 카드(`need`)는 물음 하나("출석 앱을 만들까요?")와 짧은 `line` 이고, 만들 것은 `detail`("자세히")에 접어요. 바꿀 점은 카드에 쓰지 않고 그 스레드의 작성칸에 말해요(`/capture`). 그러면 바꿔서 바로 시작해요(brief.go).
- 답: `POST /ask/:id {"allow": true}` 시작, `false` 일을 그만두고 맡긴 말을 메모에 담음. 답이 없으면(ask_wait_min) 맡긴 말대로 시작해요.
- 줄의 `need.acts` label 도 yes_label·no_label 을 따름. 지난 답(items answer)도 같은 이름.
- 단추(모든 `need`): 늘 둘이에요. `acts` 의 첫째가 부탁한 일을 나아가게 하는 것(오른쪽, 검정), 둘째가 거절·미루기(왼쪽, 회색)이고 크기는 같아요. `grave: true` 면 잃는 것이 있는 일이라 `line` 을 또렷하게 그려요.
- 설정 `brief.on`(기본 true). 허락 설정의 모두 맡기기(allow_every)와 따로예요(권한이 아니라 시작 전 브레이크라서).
- (brief-514) `asks[].what` 에 줄을 줄바꿈으로 모두 실어요: `brief` 칸을 아직 모르는 앱은 what 만 보여 주기 때문이에요. 웹은 `brief` 가 있으면 what 을 쓰지 않아요.
- (brief-514) 서버가 다시 켜져도 이 카드는 닫지 않아요(store._recover). 메모·제안·기능 붙이기 카드에서 사람이 이미 고른 일은 `brief.skip` 으로 카드를 다시 내지 않아요.
- 시험: `tests/brief_523_test.py`, `tests/brief_514_test.py`.

## 깔린 AI 저절로 찾기 (detect-1210)

plop 은 AI 로그인을 직접 받지 않아요. 각 회사 앱·공식 도구가 로그인해 둔 것을 찾아 그대로 불러요. 켤 때와 한 시간마다(설정 `detect.every_min`), 로그인이 풀렸다는 결과가 왔을 때, 연결 단추를 누른 뒤에 다시 찾아요. 새로 '바로 씀'이 된 AI 는 세 역할(roles)에 모두 더해요. 예전 판이 일에만 넣어 둔 AI 는 대화와 나누기에도 한 번만 채워요. 한 번 더한 AI 는 사용자가 빼도 다시 넣지 않아요. `detect: {"roles": false}` 면 찾기만 해요.

- `GET /engines` 에 `connect: {at, note?, tools: [{id, name, type, state, say, via?, action?, busy?, note?, hide?, checked}]}`, 그리고 `engines[].link` (그 엔진의 state·say·action·via·busy·note). state.engines 에도 link 가 실려요.
  - `state`: `ready` 바로 씀 | `login` 로그인만 하면 됨 | `install` 깔면 씀(회사 앱은 있음) | `none` 없음. `hide: true` 면 칸을 숨겨요(로컬이 없을 때).
  - `action`: `{do: "install"|"login"|"open", label}` 단추 하나. 없으면 단추 없음.
  - `busy`: 단추를 누른 뒤 진행 중인 것(install|login|open). 끝나면 사라지고 state 가 바뀌어요.
- `POST /engines/connect {"id": "claude"|"codex"|"gemini", "do": "install"|"login"|"open"}` → connect 와 같은 꼴. 뒤에서 시작하고 바로 돌아와요. 터미널 창은 띄우지 않아요.
  - install: 공식 설치 한 줄(Claude Code `claude.ai/install.sh`, Antigravity `antigravity.google/cli/install.sh`)을 뒤에서 돌리고, 끝나면 로그인 창까지 이어서 열어요.
  - login: Claude·Gemini 는 공식 로그인 명령이 브라우저 로그인 창을 열어요. Codex 는 ChatGPT 앱을 열어요(앱에서 로그인하면 안의 Codex 도 로그인됨).
  - open: 회사 앱을 열어요(없으면 받는 곳).
  - 15초마다 다시 보고 15분 안에 바로 씀이 되면 끝나요.
- `POST /engines/scan` → 지금 다시 찾기(connect 와 같은 꼴).
- 찾는 곳: 터미널판(흔한 자리 8곳·nvm)이 먼저, 없으면 Claude 앱 안 Claude Code(가장 새 판), ChatGPT 앱 안 Codex. 로그인 확인은 공식 상태 명령(`claude auth status`, `codex login status`, `agy login --status`)만 써요. 로그인 정보 파일·열쇠고리는 열지 않아요.
- 다른 모듈도 `detect.find_bin(names, env_var)` 하나로 찾아요(engines/cli.py, tools/install/first_config.py, weekly.py, autotune.py, engines/agy.py).

<!-- cli-1211 -->
## 터미널 명령의 서버 몫 (cli.py, cli-1211)
- `GET /jobs/:id?wait=초` (최대 120): 끝남·실패·취소·내 답 필요가 될 때까지 붙잡았다가 기존 `GET /jobs/:id` 와 같은 답. `wait` 나 `need=1` 이면 `job.need` = `{kind: ask|pick, id?, text}` (끝난 일엔 없음).
- `GET /jobs/:id/log?from=바이트&filter=글` → `{lines, next, exists, status, running}` 일 AI 출력 기록(data/run/live/N/out.jsonl)을 읽기 좋은 줄로. Mac 안에서만(밖은 403).
- `POST /config/reload` → `{ok, restart_needed: [칸]}`. 파일이 틀리면 400 과 까닭, 적용하지 않음. `restart_needed` 는 켤 때만 읽는 칸(work_dir, link) 가운데 켠 뒤 바뀐 것.
- `GET /cli` · `POST /cli {on}` → `{installed, path, target, on_path, hint}`. `~/.local/bin/plop` 링크. 남의 파일이 있으면 409 로 건드리지 않음. Mac 안에서만.
- `GET /cli/where?job=N | ?path=폴더` → `{found, job, thread, project, title}` (폴더는 작업 자리 기록과 맡긴 글에서 찾음)
- 작업 자리 치우기는 worksite 의 `GET /site/space`(미리 보기)·`POST /site/clean {days}` 를 그대로 써요(`plop site clean --dry`·`--days N`).

<!-- gitpr-1211 -->
## gh 와 PR 의 한살이 (gitpr.py, gitpr-1211)
밖으로 나가는 일(PR 만들기·합치기·닫기·다시 열기·댓글·gh 설치·로그인)은 몸에 `confirm: true` 가 있어야 해요(없으면 400). 앱이 한 번 묻고 불러요.
- `GET /gh` → `{state: ready|login|install, user, rate}` · `POST /gh/setup {action: install|login, confirm}` → `{ok, started}` | `{ok, code, url}`
- `POST /site/:n/pr {confirm, title?, body?, draft?, to?: parent|fork, auto?}` → `{ok, url, made, number, prs: [{site, branch, ok, url, made, number?, error?, fix_job?, auto?}]}`
  포크면 409 `{ask: "원본 저장소로 낼까요?", fork, parent, choices}`. GitLab·Bitbucket 은 요청 만드는 주소만(made false). 올리기·만들기가 실패하면 그 출력을 붙여 같은 일에 '고쳐 줘'를 한 번만(fix_job). 규칙 pr never 면 409.
- `GET /site/:n/pr` → `{number, url, state: open|merged|closed|draft, checks: pass|fail|running|none, review: approved|changes|commented|none, mergeable, prs}`
- `POST /site/:n/pr/merge {method?, confirm, number?}`(number 는 보고 있던 PR 번호, 지금 것과 다르면 409) · `/close {confirm}` · `/reopen {confirm}` · `/ready` · `/rerun` (gh run rerun --failed) · `/edit {title?, body?, reviewers?, labels?}` · `/comment {body, path?, line?, confirm}` → `{ok, results}` (실패 409)
- `GET /site/:n/pr/comments` → `{comments: [{kind: comment|review|line, who, body, at, state?, path?, line?, site}]}`
- `GET /signals/log` → `{items: [{at, source, what, why}]}` (최근 200, 지켜보기에서 넘긴 까닭 포함)
- `state.tools.gh = {state, user}`, `state.done[].x.pr = {number, state, checks}`
- 지켜보기 카드는 신호 표(signals)의 줄: `need.kind = "signal"`, 검사 실패 acts 고쳐서 올리기(go)·다시 돌리기(/site/:n/pr/rerun)·괜찮아요, 리뷰 acts 반영해서 올리기(go)·괜찮아요. go 는 같은 일에 이어 맡기고, 끝나면 새 커밋을 PR 에 올려요. 그렇게 누르지 않은 새 커밋은 "새로 고친 것을 PR #N 에 올릴까요?" 카드(acts 올리기(go)·나중에)로 물어요.

<!-- diffx-1211 -->
## 바뀐 것 다루기 (diffx.py, diffx-1211)
되돌리기·이슈에 글 남기기·닫기는 몸에 `confirm: true` 가 있어야 해요(없으면 400).
- `GET /jobs/:n/diff` 에 더해짐: `files[].kind` (text|code|image|table|binary) · `files[].hard`·`say` (보기 어려운 파일) · `files[].test`·`gen` · `tree: [{site, dir, files, add, del}]` · `warn` (200개 넘으면)
- `state.done[].x` 에 더해짐: `test_add`, `gen_add`, `warn?`
- `POST /jobs/:n/explain {fresh?}` → `{text, at, cached}` (자리 없으면 404, 모델이 답 못 하면 502). `/capture {text: "무엇이 바뀌었는지 설명해 줘", thread}` → `{parts: [], talk: {id, reply_id}, explain: {job}, thread}`, 답 말풍선은 다 되면 채워짐
- `GET /site/blame?path=&line=(&repo=)` → `{job, engine, title, commit}` 또는 `null`
- `POST /site/:n/revert-file {path, confirm}` → `{ok, how: site|commit|plain|backup, path, commit?}` (못 하면 409, 이 일이 안 바꾼 파일 404)
- `GET /site/:n` 에 더해짐: `conflicts: [파일]` · `POST /site/:n/resolve {choice: mine|theirs|redo}` → `{ok, choice, result}` | `{ok, choice: "redo", job}`  (mine = 원본 쪽, theirs = 일 쪽)
- `POST /jobs/:n/notes {at: {kind: line|text|shot, path?, line?, quote?, x?, y?}, say}` → `{ok, note, notes}` · `GET` → `{notes}` · `DELETE` → `{ok, notes: []}` · `POST /jobs/:n/notes/send` → `{ok, job, notes}` (note.state open → sent → done)
- `POST /threads/:n/links {url, on?}` → `{ok, links}` · `GET /links?url=` → `{url, threads}` · `GET /threads/:n` 에 더해짐: `links`
- `POST /links/issue {url, act: comment|close, job?, signal?, confirm}` → `{ok, act}`. 이슈 카드는 신호 표의 줄(`need.kind = "signal"`, acts 결과 남기기·이슈 닫기·괜찮아요)
- 신호 소스 `github_issues` (기본 `on: false`, `do: ask`)

<!-- cli-log-1211 -->
- `GET /jobs/:n/log?from=&filter=&wait=` 은 term 의 `GET /term/job/:n` 과 같은 읽기(job_out)로 넘겨요. 답에 `alive`, `exit` 이 더해졌고, `plop logs N -f` 는 `wait=25` 로 새 줄을 기다려요.

<!-- aiops-1211 -->
## AI·모델·사용량 (aiops.py, aiops-1211)
- `GET /models` · `POST /models/refresh` → `{models: {엔진: [{id, label, old?, custom?}]}, at}`
  - Codex의 활성 목록과 순서는 `GET /engines?models=1`과 같은 30분 캐시를 사용한다. 조회에 실패하면 저장한 목록을 쓴다. `at`은 목록을 마지막으로 저장한 시각이다. 수동 새로 고침과 엔진 재검색은 캐시를 비우고 다시 읽는다.
- `POST /models/custom {engine, id, on?}` → 위 꼴 + `ok` (켤 때 한 번 불러 봄, 안 되면 400 까닭, 모르는 AI 404)
- `GET /engines/:name/diag` → `{engine, lines, text}`
- `GET /engines/:name/run` → `{cmd, args_extra, found}` · `POST /engines/:name/run {cmd?, args_extra?}` → 같은 꼴 (검사 실패 400)
- `POST /engines/:name/via {key, base_url?, on?}` → `{ok, via: {key, base_url} | null}` (Claude Code·Codex)
- `GET /jobs/:n/trace` 에 더해짐: `sub: [{id, name, did, started, finished, steps, result?}]`, `ctx: {used, limit, pct} | null` · `state.jobs[].ctx` (하는 중)
- `GET /usage/report?days=7|30|90` → `{days, total: {runs, tokens, cost}, by_day: [{day, …}], by_model: [{engine, model, …}], by_project: [{project, jobs, …}]}`
- `GET /import/sessions` → `{sessions: [{engine, id, title, at, folder}]}` · `POST /import/session {engine: claude|codex, id}` → `{job, thread, resume}`

<!-- workmore-1211 -->
## 예약·찾기·백업·기기·공유 넓히기 (workmore.py, b3b-1211)
- `POST /schedule` · `POST /schedule/:id` 에 더해 `{max_runs?, until?, thread?: true|줄번호|null}` → item 에 `max_runs, left, until, thread, thread_mode`
- `GET /schedule/:id/runs` → `{id, runs: [{at, jobs, note, manual}], count, max_runs?, until?, thread?}`
- `GET /find?where=talk|note&q=` → `{items, total, words, where, q}` · where=plop 답에 `talk`·`notes` (3개씩)
- `POST /backup/restore {name, confirm: true}` → `{ok, name, before, restored, restart: true, say}` · `GET /backup` 의 keep 은 7
- `GET /devices` → `{devices: [{id, kind: mac|phone|push, name, via, seen?, added?, me, can_forget}]}` · `POST /devices/:id/forget {confirm: true}` → `{ok, devices}`
- `POST /done/:n/share {on: true, confirm: true, days?}` → `{ok, url, until, how: relay|mac, say}` · `{on: false}` → `{ok, stopped}` · `GET /s/:표` 보기 쪽
- `GET /threads/:n/done_when` · `POST {text}` → `{thread, done_when}`
- `GET /calendar/free?days=1..14` → `{days, hours, free: [{day, weekday, from, to, minutes}], busy}` (캘린더 연결 없으면 409)
- `GET·POST /projects/:이름/folders {path, on?} | {url, into?}` → `{dir, dirs, all}`
- `GET /jobs/:n/diff/img?path=&side=before|after` → 그림
- `GET /site/log?repo=경로|프로젝트&n=` → `{repo, branch, items: [{sha, who, at, title, job?, thread?}]}`
- `GET /issues` → `{items: [{url, repo, number, title, tags: [assigned|opened], threads}]}`

<!-- reach-1211 -->
## 원격·Mac 목록·로그인 상태 (reach.py, b3c-1211)
- `GET /remote/:이름` · `POST {ssh?, dir?, on?, hide?}` → `{project, ssh, dir, on, hide, aliases, alias_known, forwards: [{port, remote_port, alive}]}`
- `POST /remote/:이름/forward {port, remote_port?, on}` → 같은 꼴 (포트 틀리면 400, 이미 잇는 중 409, ssh 가 바로 끝나면 502)
- `GET /macs` → `{macs: [{id, name, me, online, idle, running, queued?, via?}], pick, how, note?}`
- `GET /logins?fresh=1` → `{items: [{id: gh|claude|codex|gemini|google_<kind>, name, state, say, user?, via?}], at}` (5분 묶음)
- 바깥 꾸러미: `clients/plop.py`·`clients/plop.mjs` (submit·wait·result·follow), 예 `clients/examples/`, 설명 `docs/바깥에서-부르기.md`

### 앱 설치 확인과 차례별 결과 (12월 13일)

- `GET /state`의 `done[].id`는 기존 일 번호이며 `done_id`는 개별 완료 기록 번호다. 같은 일의 앞선 차례에는 이후에 작성된 보고서를 붙이지 않는다.
- 설치 내역에 요약이 있는 차례는 `done[].summary`, `report.head`, `GET /jobs/:id`의 `job.result.summary`와 대화에 설치 확인 요약을 쓴다. `app_delivery`의 `build`, `in_at`은 해당 차례 당시 판과 설치 시각이다. 기기의 현재 버전은 별도 확인이 필요하다.
- 설치 전의 미확인 사항은 상세 보고서의 `before_install`과 본문에 남긴다. 설치만으로 기기 시험이나 외부 배포가 끝났다는 뜻은 아니다. 원문과 파일은 유지한다.
- `GET /status.txt`와 현황 문서는 같은 날 같은 일을 여러 번 마치면 마지막 결과 아래에 이전 결과 개수를 표시한다. 차례별 결과는 대화에 보존한다.

### Mac 화면 보기 (`macview`, macview-1217)

폰 연결(QR, `link.py`)로 들어온 기기만 이 Mac 의 화면 공유(127.0.0.1:5900)를 보고 조종한다. 같은 Wi-Fi 와 Tailscale 로 곧바로 온 기기에만 연다. 중계로 온 기기에는 `"macview": {"relay": true}` 일 때만 연다. 서버는 바이트만 나르고 암호는 보관하지 않는다.

- `GET /macview/status` → `{ok, link, on, user?, relay}`. `relay` 중계로 온 기기에도 여나. `link` 폰 연결로 들어왔나, `on` 화면 공유가 켜졌나. `user` 는 폰 연결일 때만
- `POST /macview/open {}` → `{sid}`. 안 되면 `error`: `sharing-off`(화면 공유 꺼짐) · `busy`(동시에 셋까지) · `too-many`(기기마다 1분 12번) · `not-allowed`(이 기기는 화면 보기가 꺼져 있음). 중계로 왔으면 `code: "need-tailscale"` 이고 `error` 는 그대로 보여 줄 말
- `POST /internal/macview/relay {on}` 중계로 온 기기에도 열지(이 Mac 에서만). 끄면 열린 화면을 모두 닫는다
- `POST /internal/macview/allow {id, on}` 그 기기의 화면 보기를 켜고 끈다(이 Mac 에서만). 끄면 보고 있던 화면도 닫는다. 지금 값은 `GET /internal/link` 의 `devices[].screen`
- `GET /macview/stream?sid=` → 끝나지 않는 응답. 4바이트 길이(빅 엔디언)와 그만큼의 RFB 바이트가 되풀이. 길이 0 은 20초마다 오는 살아 있다는 표시
- `POST /macview/send {sid, n, d}` n 은 0부터 하나씩, d 는 base64. 순서가 바뀌어 와도 n 대로 넣는다. 몸통 64KB 까지
- `POST /macview/close {sid}` 이미 끝난 것이어도 `{ok: true}`
- `GET /macview/index.html` 웹 보는 화면(noVNC). `POST /internal/macview/settings` Mac 의 공유 설정 열기(이 Mac 에서만)
- 끄기: `config.json` 의 `"macview": {"off": true}`

### 알림 다시 짜기 (notif-1217)

알림 하나에 열쇠 하나(`notifkey.py`). 줄이 있으면 줄(`t:줄번호`), 없으면 보낸 곳 + 첫 줄 꼴(숫자·시각 뺌) + 날짜. 칸 나누기·묶기·푸시가 같은 열쇠를 쓴다. 저장된 글은 고치지 않고 읽을 때 묶는다.

- `GET /state` 의 `msgs[]` 에 더해진 것: `place`(`me` 답·단추가 있음 · `news` 스스로 도는 것의 글과 할 일 없는 경고 · `log` 조용한 보고·등급 5 · `none` 내가 보낸 말), `key`, `n`(묶인 수), `kids`(묶인 앞 글 `{id, day, at, text}` 최근 30개, 새것 먼저). 소식 칸 글만 묶고, 대표는 가장 새 글(그 `id`). 묶은 뒤 60줄
- `GET /state` 의 `done[].place`: `new` 또는 `log`(뒤처리 일)
- `GET /inbox` 에 더해진 것: `news[]` 의 `key·n·kids`, `new[]` 줄마다 `key·n·prev`, `new_loose`(줄 없는 결과를 열쇠로 묶은 것), `me_more`(답 기다리는 글·줄에 안 묶인 확인 카드·실패한 뒤처리 일). `count` 와 배지는 예전 그대로
- `GET /push/log?days=7`(1~30) → `{days: {날짜: {종류: {sent, skip}}}, why: {까닭: 수}, recent: [최근 50줄]}`. 보낸 푸시와 거른 푸시가 `data/push-log.jsonl` 에 한 줄씩(30일 지나면 지움, 기기 번호 없음)
- 설정(`POST /notify/settings`, `GET /state` 의 `notice`): `news_view`(`group` 기본 보낸 곳 × 날짜 한 줄 · `brief` 하루 정리 한 장만 소식 칸 · `off`), `fold`(`false` 면 묶지 않음, 되돌리기용). 소식 푸시를 고르던 `news`(away|always|off)는 그대로
- `config.json` 의 `notify.ring`: 소식 가운데 울릴 것 `[{agent, re}]`. 없으면 `mine/notify_ring.json`, 둘 다 없으면 소식은 울리지 않음
- 푸시 기준: 등급 1·2 는 그대로. 같은 줄의 내 차례·끝남은 같은 `apns-collapse-id`(줄 열쇠). 끝남은 같은 열쇠로 10분에 한 번, 같은 줄이 10분 안에 내 차례로 울렸으면 끝남은 안 울림. 할 일 없는 경고는 그날 그 열쇠로 처음만. 소식·보고(등급 4·6 글)는 `notify.ring` 에 적은 것과 `news: always` 의 등급 6 만. 밖 Claude·Codex 끝남은 끝남처럼 10분 한 번. 뒤처리 일 끝남은 울리지 않음. 소식 글의 thread-id 는 `news`
- 하루 정리 글에 `소식: 보낸 곳 N, …` 한 줄. `news_view: brief` 면 그 카드(`nid: brief-날짜`)가 그날의 소식 한 줄

## 빠르게, 맥락으로 알아듣기 (fast5-1223, 2026-12-23)

**받은 말이 지나는 길**: `/capture` → 대화 AI(`worker.front`) → 답, 또는 넘김 줄 → 나누는 AI → 일. 대화 AI 는 줄마다 아래 표시를 쓸 수 있고, 표시 줄은 화면에 보이지 않는다.

| 표시 | 뜻 |
| --- | --- |
| `[일로 넘김] 내용` | 일로. 줄마다 하나. 답 앞(넘기기만 할 때)이나 끝(답하고 넘길 때)에 |
| `[일로 넘김] [따로] 내용` | 지금 보고 있는 결과·스레드와 상관없는 일. 새 스레드로 |
| `[플롭 피드백] 내용` | plop 자체를 고치는 일 |
| `[적어 두기] 내용` | 사용자가 몸으로 할 일과 약속. 때가 있으면 일정, 없으면 메모로. `[적어 두기] 메모: 내용` 은 늘 메모로 |
| `[예약] 언제 \| 할 일` | 그때마다 plop 이 할 일. `알림: 알릴 말` 이면 알리기만 한다. `[예약] 3번 취소`(멈추기·다시 켜기·지금 하기), `[예약] 3번 \| 새 때 \| 새 할 일`(하나만 적어도 된다) |
| `[기억] 내용` | 계속 쓰일 사정과 기준. `[기억 3] 새 내용` 은 바꾸기, `[기억 3] 지우기` 는 잊기 |
| `[보여주기] 경로 \| 설명` | 파일을 답 아래에(`talk[].media`) |
| `[보여주기] 찾기: 낱말` | 이 Mac 에서 찾아 답 아래에(`extra.find`). 폴더 이름, 띄어쓰기가 다른 이름도 찾는다 |
| `[보여주기] 웹 사진: 대상 \| 장수` | 공개 사진. 사용자가 쓴 낱말만 밖으로 나간다 |
| `[보여주기] 그리기: 제목 \| 그릴 모습` | 그 자리에서 한 장을 그려 답 아래에(`talk[].media`, 이름은 `caption`). 끝에 `\| 앞 그림` 을 더하면 이 대화에서 방금 그린 그림을 고친다. 로그인한 Gemini 가 있을 때만 쓰고 15초에서 40초 걸린다. 그동안 `event: doing` 의 `say` 는 "그림 그리는 중"(`drawing.py`, 끄기 `talk_draw: false`) |
| ```` ```곳 ```` ```` ```카드 ```` ```` ```일정 ```` ```` ```비교 ```` ```` ```숫자 ```` ```` ```차트 ```` 블록 | 답을 그 모양으로(`talk[].blocks`, 아래) |

**답의 모양** (`richtalk.py`): `talk[].blocks` 의 덩이에 칸이 더해진다. 모르는 화면은 전처럼 `text` 나 `rows` 를 그리면 된다. 주소는 모두 서버 안의 길(`/talk/<번호>/media/<n>`)이거나 https 다.

- `{t: "cards", kind: place|thing|plan, look: big|list|flip|poster|plan, items: [{name, say, when?, url?, photo?, ratio?, src?, addr?, tel?, map?, lat?, lon?, no?}], map?: {light, dark, pins: [{no, name, x, y, lat, lon}]}, text}`: 카드. `look` 은 서버가 사진을 다 찾은 뒤 내용으로 고른다. `ratio` 는 너비 나누기 높이, `src` 는 사진이 있던 쪽, `map` 은 지도 앱으로 여는 주소, `x`·`y` 는 지도 그림 안의 자리(0~1). 지도 그림은 2:1.
- `{t: "table", rows, head, versus: [{name, photo?, ratio?, src?}]}`: 나란히 견주기. 첫 줄이 이름이다.
- `{t: "table", rows, head, chart: {style: line|bar, title, unit, labels, series: [{name, values}], hot?}}`: 차트. `hot` 은 짚어 보일 막대.
- `{t: "p", text, stat: [{value, name, say}]}`: 큰 숫자.
- `{t: "p"|"li", text, video: {url, id, title, by?, thumb?, solo?}}`: 유튜브. `solo` 면 글은 그리지 않는다. `{t: "p"|"li", text, link: {url, title, site}}`: 줄 전체가 링크 하나.
- 카드에 쓰인 사진은 `talk[].media` 에도 있고 `in: "cards"` 가 붙는다. 카드를 그리는 화면은 그것을 답 아래에 되풀이하지 않는다.
- 그림의 이름: `talk[].media` 의 `image` 에는 `name`(저장된 파일의 이름)이 없다. `title` 은 무엇인지 알려 주는 짧은 이름(크게 본 화면의 제목과 읽어 주기에), `caption` 은 서로 다른 그림이 여럿일 때만 오는 사진 아래의 글, `save` 는 저장할 때의 이름, `ratio` 는 너비 나누기 높이다. 넷 다 없을 수 있다. 나란히 놓을 때는 칸의 비율을 `ratio` 들의 가운데 값(0.75~1.4)으로 맞추고 채우되, 절반 가까이 잘리는 것은 통째로 보인다. 결과의 `show[]` 에도 `title`·`save`·`ratio` 가 온다(`name` 은 파일 목록과 맞춰 보는 데만 쓰고 그림 아래에 그리지 않는다).
- 사진과 자리는 답이 끝날 때 한 번 찾는다(1~2초, 늦어도 7초). 인터넷에는 사용자가 말했거나 방금 인터넷에서 찾은 이름만 보내고, 일정의 장소는 인터넷에서 찾은 것만 보낸다. 자리는 이 Mac 의 지도(MapKit)로 찾고 도구가 없으면 사진과 링크만 붙는다(`tools/places/look.swift`).

- 대화 AI 를 거치지 않고 바로 답하는 말은 글 전체가 정해진 꼴일 때뿐이다("예약 목록", "메모: …", "알림 소리 바꿔 줘", "뭘 기억하고 있어?", 링크만 보낸 말). 이때는 `pending` 이 아니라 처음부터 `to: "talk"` 로 온다. 다른 낱말이 하나라도 섞이면 대화 AI 가 읽는다(`plain.py`).
- `event: doing {reply_id, do, say}`: 답을 기다리는 동안 AI 가 지금 하는 일. `say` 를 그대로 보인다("생각하는 중", "‘내일 서울 날씨’ 검색 중", "사진 보는 중"). `do` 는 갈래(think, web, page, file, photo, video, sound, find, link, run, sort, hand, write). 저장하지 않고 흘려보내니, 못 받은 화면은 "생각하는 중"을 보이면 된다. 글 하나가 적어도 0.9초는 보이게 서버가 늦춰 보낸다(doing.py).
- `event: route {reply_id, to, jobs?, unsure?}`: `pending` 이던 말이 갈 곳을 정했을 때. `to: "talk"` 에 붙는 `unsure: false` 는 옛 앱을 위한 것이다. `/capture` 의 답에 일이 없어도 나중에 이 알림의 `jobs` 로 온다. 화면은 이것을 받고 움직인다. 저장하지 않는 소식이라, 끊겼다 다시 이어진 `/events` 에는 1분 안에 알린 것을 첫 상태 다음에 한 번 더 보낸다. 같은 `reply_id` 로 두 번 오면 두 번째는 넘긴다. 그림처럼 오래 걸리는 답은 만들기 전에 알리고, 만드는 동안 `event: doing` 을 2.5초마다 되풀이한다.
- '일로 맡기기' 권하기: 답이 끝난 뒤 맡아서 해 둘 일이 남았으면 대화 줄에 `extra.offer: "task"` 가 붙는다(`event: talk` 와 `state.talk`). 화면은 이것이 있을 때만 단추를 띄우고, 누르면 `POST /reroute {talk, to: "task"}`. 답이 끝나고 1~5초 뒤에 오며, 없으면 권하지 않는 것이다. 사용자가 그 사이 다음 말을 했으면 오지 않는다(`offer.py`).
- 첫 화면에서 온 말이 일로만 가면 `to: "task"`, 말풍선 글은 "일로 맡겼어요 · 제목", AI 가 쓴 한 문장은 `extra.say`. 스레드 안에서는 `to: "talk"` 에 `extra.then.jobs`, 글은 그 한 문장이다.
- `/capture` 에 실어 보낸 것(AI·모델, 여러 AI, 어디서, 붙일 도구, 파일)은 대화 AI 가 일로 넘길 때 그 일에 붙는다. 끝난 일에 "이건 제미나이로 다시 해 줘"처럼 AI 를 짚어 이어 말하면 그 일도 그 AI 가 잇는다.
- `entries.text` 는 늘 사용자가 쓴 그대로다. AI 가 앞 맥락을 풀어 적은 것은 `entries.sense` 에 따로 두고, 나누는 AI 와 일하는 AI 에게 함께 준다. 허락 없이 보내도 되는지 같은 판단에는 `text` 만 쓴다.

**말에 나온 폴더** (`workfolders.py`): 이름만으로 폴더를 찾다가 말을 막지 않는다. `/capture` 는 폴더 때문에 409 를 주지 않는다(사용자가 고른 폴더가 사라졌을 때만).

- `POST /workfolders {text, project?, thread?}` → `state: "found"` 는 하나로 분명할 때만. `auto` 가 까닭이다(`path` 말에 적힌 경로, `room` 그 프로젝트가 써 온 폴더, `name` 말에 나온 이름). 나머지는 `state: "none"` 이고, 볼 만한 곳이 있으면 `maybe: [{path, stamp, kind, via, at}]` 와 `names`, 이어 둔 폴더를 열 수 없으면 `lost: 경로`. `state: "pick"` 은 사용자가 고르는 창(`browse: true`)에만 온다.
- 이름은 자리나 대상으로 말했을 때만 본다. "설정 화면 디자인"처럼 흔한 낱말이 폴더 이름과 같은 것, "X 처럼 만들어 줘", 주소와 메일 속의 낱말은 보지 않는다.
- 여러 곳이 맞으면 대화 AI 와 일하는 AI 가 그 목록을 받아 말과 앞뒤를 보고 고른다.
- 대화 AI 가 넘긴 일은 그 줄에 적힌 대상으로 저마다 폴더를 찾는다. `GET /jobs/:id` 의 `job.requestContext` 가 그 일의 폴더다. 하던 대화는 폴더가 나와도 끊기지 않고, 같은 폴더는 한 번만 알린다.

**한 대화에 보내는 글** (`talkctx.py`): 지시문은 대화를 열 때 한 번, 현황은 달라진 줄만, 기억과 안내는 아직 보내지 않은 줄만 보낸다. 문맥이 크게 불어나면 다음 말은 새 대화로 열고 방금까지 나눈 말을 건넨다.

**켜 둔 자리** (`engines/warm.py`): Claude 와 Gemini 는 대화마다 프로그램을 켜 둔 채 이어 묻는다. 한 번 묻고 닫는 일(나누기, 보고 다듬기)은 말이 왔을 때 켜기 시작한 자리로 간다. 남은 램에 따라 1~3 자리, 15% 아래면 닫는다.

**모델 고르기**: `by_kind`·`by_role`·`by_level`·`alloc.lines` 의 모델 자리에 목록을 적으면 지금 고를 수 있는 첫 모델을 쓴다. 대화와 나누기는 `by_role` 이 먼저다(찾아야 답할 수 있는 말도 가벼운 모델이 바로 찾아 답한다).

**긴 일**: Claude 는 문맥 20만, Codex 는 16만 토큰에서 앞부분을 요약해 접는다. 차례마다 다시 읽는 양이 그만큼 준다. Claude 는 그래서 이어 하기에서 늘 앞 대화를 잇는다(이어 시킨 말이 쌓이거나 모델이 바뀌어도). 다른 AI 는 이어 하기가 `baton_split_after` 번 쌓이면 바통 한 장만 들고 새로 시작한다.

**읽기 주소**: DB 를 읽은 답은 그 표가 바뀔 때까지 다시 묻지 않는다(`dbmemo.py`, 끄기 환경 `PLOP_DBMEMO=0`). `/state` 는 58ms 에서 11ms(같은 자료 사본, M 시리즈 Mac). 포트·프로세스는 macOS 에 직접 묻는다(`macproc.py`, lsof·ps 를 부르지 않는다).

**맡긴 일이 부를 수 있는 주소** (`localpeer.py`): 맡긴 일(plop 이 시킨 AI)이 이 Mac 에서 보내는 바꾸기 요청은 제 확인 카드(`/internal/asks`), 고르는 카드(`/internal/choice`), plop 도구(`/internal/plop/*`), 빌린 키(`/keybox/use/*`), 새 부탁(`/capture`) 같은 정해진 곳만 받고 나머지는 403 이다. 폰 짝짓기와 계정(`/internal/link`, `/internal/account`)은 보기도 403.

- 맡긴 일의 `/capture` 는 새 부탁만 된다. `thread`·`room`·`about`·`mac`·`to` 를 넣으면 403(다른 스레드에 물을 것은 plop 도구 `plop_ask_thread`).
- `/capture` 의 `ai: true` 는 사용자가 한 말이 아니라는 표시. 고르는 카드가 열려 있어도 그 답으로 치지 않는다.
- 검토하는 AI 가 올린 확인 카드는 2분만 기다린다. 답이 없으면 그 확인만 건너뛰고 결과에 "확인 못 함"으로 적는다. 기다린 시간은 검토 시간에 넣지 않는다.
- 빌려준 키의 허락은 그 차례까지다. 끝난 일에 이어 시키면 다시 묻는다.

없어진 것: `prompts/plan_fast.md`(나누기는 `plan.md` 한 벌), 답하면서 한꺼번에 나누던 길(`talk_onepass`).
시험: `tests/{front,plain,talkctx,warm,feed,dbmemo,macproc,find,longjob,routefind}_1223_test.py`.

## 내 차례 카드와 결과 카드 (turn-1223, 2026-12-23)

화면은 카드 두 가지만 그린다: 답할 것은 `need`(turncard.py), 끝난 것은 `result`(onecard.py). 말과 단추는 서버가 정하고 화면은 온 차례대로 그린다. 새 칸은 모두 없을 수 있고, 옛 화면이 읽던 칸은 그대로다.

**내 차례 카드** `need`. `state.asks[].card` 와 `inbox.me_more[]` 의 `card` 도 같은 모양이다. 한 스레드에 둘 이상이면 첫 장은 그 스레드의 `need`, 나머지는 `me_more[]`.
- `text` 물음, `line` 누르면 생기는 일 한 줄, `detail`·`detail_label` 접어 둘 원래 명령. 명령을 쉬운 말로 바꾸는 곳은 `plainask.py`.
- `acts[]` 단추는 둘: 첫째가 나아가는 것(오른쪽, 검정), 둘째가 거절·미루기(왼쪽). 하나뿐이면 왼쪽은 `close`("넘어가기"). `place: "more"` 와 셋째부터는 단추 아래 작은 글, `place: "after"` 는 그리지 않는다(옛 앱의 "이번만"). 밖으로 나가거나 잃는 일은 단추 이름이 그 일이다(올리기, 지우기, 덮어쓰기). 고르기는 `form: "choose"` 에 `sub`(설명)·`rec`(추천, 맨 위 검정).
- 허용은 기억한다. 새로 기억했으면 답(또는 5초 기다리는 것은 `hold`)에 `once {path, body}` 가 오고, 화면은 그 자리에 "허용했어요. 다음부터 묻지 않아요"와 "이번만으로"를 8초쯤 보인다. `POST /ask/N/once` 는 방금 기억한 것만 지운다(없으면 409).
- `write {path, body, key, hint}` 카드 안에서 한 줄로 답하기. `until` 답을 기다리는 마지막 때. `batch` 모두 허용에 드는 카드(기억하지 않음, `POST /asks/selected`, 밖으로 보내는 것은 빠짐).
- `close {path, body, undo}` × 를 누르면 부를 것. `POST /threads/N/need/close {ref, undo?}`·`POST /msg/N/close {undo?}`. 닫은 뒤 같은 까닭이 새로 생기면 다시 뜬다.
- 밖으로 보내는 허용은 `call.body.after`(5초)를 싣는다. 답에 `hold {left, until, text, undo}` 가 오고 그동안 `POST /ask/N/undo` 로 취소한다. `text` 의 `{n}` 은 남은 초.
- `form: "last"` 다 끝난 뒤의 마지막 확인. `items[] {id, text, line, detail, needs[], skip}` 는 접어 둔 것을 펼치면 한 덩이씩(우리말 한 줄, 아래 명령). 둘 이상이면 `skip` 인 것을 하나씩 뺄 수 있고 `needs` 로 기대는 것도 함께 빠진다. 허용하는 단추는 뺀 id 를 `skip` 으로 늘 함께 보낸다(없으면 `[]`). `acts[].write` 인 단추는 부르지 않고 `write` 칸을 연다. `open: true` 면 펼친 채로 보인다. 담긴 것이 바뀌거나 409 가 오면 뺀 표시를 지운다. `self` 는 직접 하실 일, `chose` 는 알아서 정한 것.
- `kind: "missed"` 답이 없어 건너뛴 일(하루 동안). `POST /ask/N/again` 이 바로 그 동작만 한 번 허락하고 일을 잇는다.
- `kind: "merge"` 원본에 못 들어간 일(landed.py). 단추는 아래 `lines` 와 같다.
- `later {path, options[{label, until}]}` 미룰 때 고르기. 고른 `until` 을 `path` 에 `{until}` 로 POST 하면 답에 `undo` 가 온다. 때가 지나면 스스로 지나가는 카드(`until`·`hold`)에는 없다.
- 단추를 누른 답에 `say`(보일 한마디)와 `undo {path, body}` 가 올 수 있다. `ok: false` 면 카드를 그대로 둔다.

**결과 카드** `GET /threads/N?steps=3&cards=3` 이면 답에 `cards: 3` 이 있고 `items` 는 talk·answer·step·result·moved 다섯뿐이다. 내 말은 한 번, 그 아래 결과 하나.
- `result {job, round, latest, head, missed, show, files, preview, lines, next, more, foot, process, checking, failed}`. `next` 는 바로 누르는 단추(셋까지), `more` 는 … 안에 둘 것, `foot` 은 "4분 · Claude", `process` 는 펼쳐 보는 과정.
- `lines[] {id: merge|skipped|pr, state: in|held|run|off, text, line?, acts}` 결과 아래 한 줄. 같은 까닭의 내 차례 카드가 떠 있는 동안에는 오지 않는다.
- `step.waits` 답을 기다리는 중. 하는 중인 것만 온다. `GET /jobs/N?cards=3` 의 `job.card` 가 같은 카드다.
- `GET /done/N/log` 그 일의 기록 한 장(`process.log.url`).

**원본에 들어갔나** `POST /site/N/both`(둘 다 살려 합치기) · `/more`(검토에서 안 된 것 마저 고치기) · `/merge` · `/drop {undo?}` · `/undo` · `/redo`. 원본이 바뀌면 1분마다 다시 해 보고, 그사이 다른 길로 들어갔으면 저절로 정리한다.

**되돌아가기** `POST /threads/N/rewind` 에 `ask: 일 번호`(일에만 적힌 내 말)가 더해졌다. 결과의 내 말에 `from_job` 이 있으면 이것으로 부른다. 뒤에 다른 일이 더 있는 결과에는 `more[]` 에 `{id: "rewind", do: "post", url, body: {job}, ask}` 가 온다(누르면 `ask` 로 한 번 묻는다). 고쳐서 다시 하기는 되돌린 뒤 고친 글을 `/capture`, 갈라 보기는 `POST /threads/N/fork {text, job}`.

시험: `tests/{turncard,landed,onecard}_1223_test.py`(지어낸 책방 자료, `tests/_shop.py`).

## 완주와 멈추기 (2026-12-25)

**완주** 맡길 때 `effort: "finish"`(`/capture`, `/project/P/assign`, `/jobs/N/config`). 센 모델(`cards.json` 의 `finish`, `/engines?models=1` 의 `choices[].finish`)에만 되고, 보낸 말 하나에만 붙는다. 답 한 번으로 끝나는 말이면 높음으로 답한다. 이어 시키는 말에 노력을 적지 않으면 그 일의 완주가 그대로 간다.
- `jobs[].finish`·`GET /jobs/N` 의 `job.finish` = `{ok, all, round, do, end}`. `do` 는 지금 하는 것(plan make look fix words polish merge), `end` 는 끝(finish left stuck enough).
- `GET /jobs/N/finish` → `{state, say, sum, ok, all, round, ver, rows, acts, until}`. `state` 는 working(하는 중) paused(사용자가 멈춤) rest(풀리기를 기다림) you(할 일이 있음) done left(직접 볼 것만 남음) stuck(막힘) enough(지금 결과로 마침). `rows[]` `{n, text, mark: pass|fail|human|unknown, note, how, by[], shot}`. 글은 `text`·`note`·`how` 를 그대로 보인다.
- `GET /jobs/N/finish/shot/K` 기준 K 를 확인한 화면(그림).
- `POST /jobs/N/finish {act: "enough"}` 지금까지 가장 좋은 결과로 마친다 · `{act: "fine"}` 직접 볼 것을 봤고 좋다.
- 결과 카드(`cards=3`)에는 `fin` 으로 온다: `{state, say, sum, ok, all, rows, acts}`. 하는 중인 작은 카드(`step`)에는 `acts`(멈추기, 결과가 나온 뒤면 지금 결과로 마치기도)가 온다.
- 기록은 `finish_log(job_id, n, at, data)` 에 한 줄씩 쌓이고 고치지 않는다. 다음 할 일은 그 줄들로만 정한다(`loop.decide`). 다른 말로 옮길 때는 `tests/finish_cases.json` 의 84가지(줄마다 나와야 하는 답)로 맞춰 본다.

**멈추기와 이어서 하기** `POST /jobs/N/pause`·`/resume`. 멈추면 AI 를 끄고 `status` 는 `queued` 가 된다(앞에서는 `running` 인 채). `jobs[].hold`·`job.hold` = `{why, say, yours}`. `say` 는 보일 한 줄이다. `why` 가 user·still·broken 이면 `yours: true` 이고 이어서 하기를 눌러야 움직인다. limit·share·eyes·net·login·disk 면 풀리는 대로 저절로 잇는다.
- `state.paused_jobs` 눌러야 움직이는 일의 번호들(늘 옴). 카드에는 `lines[] {id: "hold", state: held|off, text, acts}` 로 온다. `acts[].main: true` 인 단추를 가장 눈에 띄게.
- 자꾸 같은 데서 멈춰 plop 이 세워 둔 일은 내 차례 카드 `need.kind: "stuck"` 로 온다.
- `POST /jobs/N/change {text}` 를 사용자가 멈춰 둔 일에 부르면 바뀐 말로 바로 이어 한다.

시험: `tests/finish_loop_test.py`(다음 할 일, `--cases` 는 정답 파일 다시 만들기) · `tests/finish_run_test.py`(가짜 AI 로 끝까지) · `tests/finish_card_test.py`(카드) · `tests/jobctl_1211_test.py`.
