# plop 서버 판 기록

판 번호는 server.py 의 VERSION. 새 판은 맨 위에 적어요.

## 1.17.0 (2026-12-10)

- 판 기록을 이 파일로 옮김, 저장 도우미 safefile, 시험 빈 포트, 일 상태 낱말 고정, 넘김 파일 칸 셋, 서버 글 낱말 맞춤

## 1.17.0 이전 (server.py 한 줄 기록에서 옮김)

- 1.16.17: 대화 답 빠르게(talkfast-1203) - 대화·나누기는 Mac 플러그인·훅·스킬 없이 켜기(claude_code.lean_args, 설정 engines.claude.lean), 대화는 켜 둔 Claude 로 이어 묻기(engines/claudewarm.py, 설정 talk_warm·engines.claude.warm·warm_turns·warm_life_sec·warm_recycle_sec, 램 15% 아래면 끔), 대화 둘까지 동시에(talk_parallel), 현황 글 한 번만.
- 1.16.16: 결과 화면 단추를 결과에 맞게(nextact.py) - state.done[].next·GET /jobs/:id 의 job.next·멈춘 일 jobs[].next, 일 지시문 끝 "다음:" 줄(없으면 가벼운 모델이 한 번 채움).
- 1.16.15: 만져서 고치기(/playground, 화면 값을 슬라이더로 만지면 고칠 지시로 맡김)·저절로 다듬기(/tune, 점수를 재며 고치고 나빠지면 되돌리기를 사본에서 되풀이).
- 1.16.14:
- 1.16.14: 줄의 지금 단계 한 줄(now-1203) - GET /threads·/threads/:id·/projects/cards 의 줄에 now(하는 중이면 그 일의 jobs[].now, 답을 기다리면 "답을 기다려요", 차례면 "차례를 기다려요", 끝난 줄은 빈 글)와 now_ai(지금 단계 AI 갈래), 앞 일이 하는 중이면 줄도 하는 중.
- 1.16.13:
- 1.16.13: 같은 대상은 한 프로젝트 - 이름 끝의 하는 일의 종류(고치기·디자인·작업…)를 떼고 견줘 같은 프로젝트로("플롭 고치기" = "플롭"), 새 프로젝트는 대상 이름으로, 갈라져 있던 것은 켤 때 하나로 합침.
- 1.16.12: 바로잡는 말과 붙은 사진 - "(프로젝트: 이름)"은 쓴 자리일 뿐 대상으로 프로젝트를 고름, 붙은 사진은 대상일 수도 예시일 수도(화면 캡처 표시), 앞 일을 잘못 알아들었다고 바로잡으면 새 일로 따로 하지 않고 앞 일을 멈춘 뒤 새 일이 한 줄에서 이어받음(줄은 바로잡은 프로젝트로), 미션으로 나눈 일도 앞 일 목록에.
- 1.16.11: 한 줄 나누기(dispatch.py) - 프로젝트 카드(목적·최근 줄), 줄(한 갈래의 대화와 일), 나누는 AI 가 프로젝트·줄을 함께 고름(plan.md line·topic_about), 한 번짜리는 후보로 두었다 두 번째에 프로젝트로, 대화도 뒤에서 줄에 묶음, 줄 안 단계별 AI(runs), GET /threads·/threads/:id·/projects/cards, POST /threads/:id/move·rename.
- 1.16.9: 습관 맞춰 알아듣기 - 답할지 넘길지는 말의 꼴이 아니라 바라는 것으로(되어 있기를 바라면 일, 사람에게 방법을 떠넘기지 않음, 짧은 대답은 앞 맥락의 일로), 앱이 붙이는 "(프로젝트: 이름)"은 가를 때 떼고 일·대화엔 붙임, 주소나 다른 일이 함께인 "자료 찾아줘"는 Mac 파일 찾기가 아니라 일로, 시키는 말과 한 글의 "…도 알려 줘"는 그 일의 보고로, "직접 하라고" 같은 다시 시키는 말은 일로.
- 1.16.8: Gemini 대화 빠르게 - 인터넷이 필요할 때만 도구(시키지 않아도 웹·파일을 뒤져 30~70초 걸리던 것), agy 를 켜 둔 채 이어 묻기(engines/agy.py WarmRun, 설정 engines.gemini.warm·warm_keep_sec·warm_turns), 대화 모델 Hydrogen Low(조사·영상·긴 글은 그 모델).
- 1.16.7: AI 나눠 쓰기 - 대화의 빠른 길(Claude Sonnet)은 짧은 물음·현황·Mac·코드만, 조사·글·생각·추천·영상 이야기는 카드대로(대개 Gemini, 대화 모델 Neon Medium, by_role), 첫 글자가 40초 없으면 다음 AI 가 이어받음(talk_first_wait), 대화 기본은 다시 Sonnet.
- 1.16.6: 하네스 손보기 - 일 지시문은 사용자 원문이 기준(나누기 AI 의 정리는 참고), 맡기기 직전 대화를 일·나누기 AI 에게 함께, 대화는 Opus(보통 노력)가 먼저, Claude 노력 한 칸 올림(보통 일 high), 시키는 말 끝의 "알려줘"는 일로, 대화 AI 가 확인 못 할 것은 일로 넘김.
- 1.16.4: 핀터레스트 주소 읽기(pinterest.py, 로그인 없이 공개 페이지만) - 핀·보드·pin.it 을 플롭이 미리 읽고 그림을 받아 두어(작업실/첨부/핀터레스트/) AI 가 직접 봄, 움직이는 그림·영상 핀은 장면 몇 장(gifshot.swift·videoshot.swift), "보낸 핀터레스트 자료"는 최근 48시간 보낸 핀(drop.pinterest=false 로 끔).
- 1.16.3: 일 카드에 쓸 모델과 노력(pick.model_label·effort_label·effort_step·effort_of).
- 1.16.2: 물음표 든 말은 대화로, 이미 한 일은 내 할 일 아님, 일 난이도에 맞춘 Claude 노력(--effort)과 Gemini 모델, 하던 대화는 그 AI 가 잇기.
- 1.16.1: 내 할 일의 기간(AI 가 남긴 할 일은 저절로, 사람은 POST /mine/:id/due 로 정하기, state.mine[].due.by).
- 1.16.0: 시안 고르기(drafts.py) - 만들기 부탁은 서로 다른 시안 여러 개, 고르면(POST /jobs/:id/pick) 그 안으로 이어서 마무리, 다시 만들기, 글로 고르기.
- 1.15.1:
- 1.15.1: 끝난 일 보고 문지기(outgate.py) - 한국어만·세 문장·Flop→플롭·내 할 일 거르기, 걸리면 가벼운 모델로 한 번 고쳐 쓰기, 끝남 카드는 전과 후(state.done[].report), 열어 보기는 근거·AI 마지막 말(/jobs/:id 의 report), 보고 수준 초급자·중급자·고급자(report_level, /report/level).
- 1.15.0: 말 나누기 정확도(rules.py 규칙, tests/route_eval.py 정답 세트), 내 할 일의 때(state.mine[].due), 이번 주 맞힌 비율(state.route.week, /route/week), 대화 답은 빠른 AI 로(talk_fast).
- 1.14.0:
- 1.14.0: 말 나누기(talkroute.py) - 받은 말이 대화·일·내 할 일 중 어디로 갔는지 한 번만 알림(/capture 의 route, event: route), 옮기기(/reroute)와 기억, 미리 보기(/guess), 일·내 할 일로 간 말도 대화 기록에(extra.trace).
- 1.13.3:
- 1.13.3: 영상 볼 때 제목·채널·길이도 넘김.
- 1.13.2: 유튜브는 내려받아(yt-dlp, 화면·소리 따로) Gemini 가 파일로 보고 바로 지움, API 안 씀(drop.youtube=download, drop.dl).
- 1.13.2: 유튜브는 내려받아(yt-dlp, 화면·소리 따로) Gemini 가 파일로 보고 바로 지움, API 안 씀(drop.youtube=download, drop.dl).
- 1.13.1: 유튜브는 Gemini API 로 직접 봄(drop.youtube, drop.api, 보내는 것은 주소와 보는 방법뿐).
- 1.13: 나를 기억하기(aboutme.py, /me, state.me), 링크·파일을 던지면 알아서(dropin.py, 유튜브는 영상을 받을 수 있는 AI 가 직접 봄, 문서 첨부와 글 뽑기).
- 1.12: 찾기 알아듣기(Mac 파일·사진·플롭 기록은 AI 없이 바로, 인터넷은 대화로), 가벼운 부탁은 대화로 바로 답(jobs.kind=quick), 세션 현황(state.sessions, /sessions)과 메모리 알림, 최근 스크린샷 붙이기, /find·/found·/wanted, 첨부 10개.
- 1.11.6: 플롭 밖 AI 세션(Claude Code·Codex)의 허락 요청도 카드로(tools/ai_hook.py, asks[].src).
- 1.11.5: 플롭 자체를 고쳐 달라는 말을 적어만 두지 않고 바로 '플롭 고치기' 일로 돌림(feedback_mode, 한 일에서 한 번 허락하면 그 일의 플롭 코드 고치기는 묻지 않음, 서버 코드를 고쳤으면 일이 없을 때 스스로 다시 켬). Claude 모델을 일의 난이도로 고르고(by_level) Fable 처럼 모델만의 한도가 차면 다음 모델로(ladder, engines[].models_cool).
- 1.11.4: 램 문지기(ramgate.py). 램이 모자라면 한 번에 하나씩, 거의 없으면 새 일을 기다리게 하고 state.ram 으로 알림.
- 1.11.3: 확인 카드에 어느 일에서·무엇을 하려는지·허용하면 어떻게 되는지(asks[].job·say·does·if_yes·if_no·detail).
- 1.10.1: 카드 처음 값을 모델별 조사 자료로 채움(근거 함께), 특기에 정도(1·0.5), 같은 AI 안에서 일에 맞는 모델 고르기(by_kind, pick.model).
- 1.10: AI 능력 카드(cards.json·스스로 알아내기·설정에서 고치기)와 부탁에 필요한 것을 맞춰 고르고, 결과(실패·좋아요·별로)로 배움.
- 1.9: 부탁마다 가장 잘할 AI 고르기, 고른 까닭 한 줄(pick.why).
- 1.9.1: 웹 읽기 반복문·case 에 카드가 뜨던 것 고침·asks[].can_always
