# -*- coding: utf-8 -*-
"""plop 서버에 붙는 조각(기능 모듈) 목록과 붙이는 순서.

조각 하나 = 파이썬 파일 하나. 서버가 켜질 때 이 목록 차례대로 install 을 부른다.
조각이 없거나 붙다가 실패해도 plop 은 그대로 돈다(server.log 에 한 줄, GET /internal/hooks 의 failed).
차례가 중요하다: 뒤에 붙는 조각이 앞 조각의 결과를 다듬는다(끼울 자리 차례는 hooks.py).

새 조각 넣기: 파일을 만들고 아래 목록 알맞은 자리에 한 줄. server.py 는 고치지 않는다.
끄기: 대부분의 조각은 data/config.json 에 자기 칸 {"off": true} 를 둔다(docs/설정.md).
내 것만 더하기: plop 폴더에 mine/pieces.py (LATE 목록)와 mine/<이름>.py 를 두면 맨 뒤에 붙는다. 배포판에는 mine/ 이 없다.

부르는 꼴(how)
  srv     install(server 모듈)                     — 새 조각은 이 꼴로
  sr      install(STORE, ROUTES, Bad)
  swr     install(STORE, WORKER, ROUTES, Bad)
  그 밖   아래 _CALL 에 적은 꼴
"""
import importlib
import os
import sys

# 일꾼(WORKER)을 켜기 전에 붙는 것
EARLY = [
    ("oops", "srv", "넘긴 오류"),                       # c1-1210 말없이 넘기던 오류를 자리마다 한 줄씩 (GET /internal/oops)
    ("i18n", "srv", "언어"),                          # i18n-1210 밖으로 나가는 글을 사용자 언어로. 맨 앞(다른 조각의 답·알림도 거침)
    ("livepush", "swr", "다이내믹 아일랜드"),          # 12-03 앱이 닫혀도 APNs 로 갱신·종료 (POST /push/live)
    ("otel", "otel", "사용량 기록"),                  # meter-1203 Claude Code OpenTelemetry → data/meter.db
    ("notifseen", "sr", "알림 읽음"),                 # 12-03 통합 알림 읽음 기록을 아이폰·맥이 함께
    ("presence", "sr", "보고 있음"),                  # b2-1210 앱을 보고 있으면 푸시 대신 앱 안 알림만 (POST /presence)
]

# 일꾼을 켠 뒤에 붙는 것 (차례 그대로)
LATE = [
    ("account", "account", "plop 계정"),
    ("link", "link", "폰 연결"),                    # 로그인 없는 QR 짝짓기·잠긴 중계·같은 Wi-Fi (link-1210)              # 로그인·내 Mac 연결. 열쇠 파일이 없으면 아무것도 안 함
    ("macview", "srv", "Mac 화면 보기"),              # macview-1217 폰 연결 위로 이 Mac 화면 보고 조종. link 뒤에
    ("keylend", "keylend", "키 빌려주기"),            # vault-1210 (data/keybox.db)
    ("macask_push", "r", "Mac 허용 창 알림"),          # mac-screen 1.4 가 부름
    ("talkabout", "talkabout", "끝난 일로 대화"),      # 예약·말 나누기보다 안쪽에서 감싼다
    ("dispatch", "swr", "한 줄 나누기"),              # 프로젝트 카드와 줄, GET /threads
    ("projectname", "sr", "프로젝트 이름"),            # POST /projects/rename
    ("trash", "swr", "지우기"),                      # 지우면 30일 동안 최근 삭제된 항목
    ("schedule", "schedule", "예약"),                # 예약·반복 + 하루 정리(daily) + 제안(suggest)
    ("linkmemo", "swr", "링크 메모"),                 # plop-459 링크 분석·메모장
    ("outgate", "sr", "보고"),                       # 1.15.1 보고 수준 (/report/level)
    ("talkroute", "swr", "말 나누기"),               # v1.14 갈 곳 알리기·옮기기 (예약보다 바깥에서 감싼다)
    ("drafts", "srv", "시안"),                       # 1.16 만들기 부탁은 시안 여러 개로
    ("nextact", "srv", "결과 단추"),                  # 1.16.16 결과 화면 단추를 결과에 맞게
    ("appupdate", "srv", "새 판"),                   # 고친 뒤 앱 새 판 넣기
    ("days", "srv", "여러 날 보기"),                   # GET /days, 하루 자료에 plop 일정을 더함
    ("shipgate", "srv", "올리기"),                   # 고친 것을 올리기까지, 못 올렸으면 카드
    ("replylog", "srv", "누른 기록"),                 # 쓰기 요청마다 시각·기기·고른 것
    ("limitwatch", "srv", "한도"),                   # 한도 주의 한 줄·재작업 목록
    ("held", "srv", "받아 둔 말"),                    # 한도·꺼짐 동안 온 말 받아 두기
    ("readable", "srv", "읽기 좋은 글"),              # 결과를 요약으로 깔끔하게. flow 보다 앞에
    ("flow", "srv", "줄 흐름"),                      # 줄 하나 = 목표 하나. 상태 넷·내 차례·/inbox
    ("guard", "srv", "덮어쓰기 지킴이"),               # flow 뒤에
    ("worksite", "srv", "각자 자리"),                 # 코드 일은 그 일만의 자리에서. guard 뒤에
    ("expert", "srv", "전문가 모드"),                 # x-1210 바뀐 파일·과정·PR (보는 쪽만 다름). worksite 뒤에
    ("gitpr", "srv", "gh·PR"),                       # gitpr-1211 gh 상태·PR 한살이·지켜보기. expert 뒤에
    ("prmore", "srv", "PR 더 하기"),                 # improve2-1225 실패한 까닭·댓글 반영·켜 두는 것 둘·되돌리기. gitpr 뒤에
    ("diffx", "srv", "바뀐 것 다루기"),                # diffx-1211 설명·되돌리기·겹침·메모·이슈 링크·필요한 키. gitpr 뒤에
    ("aiops", "srv", "AI·모델·사용량"),                # aiops-1211 모델 목록·맞춤 모델·AI 진단·실행 덮어쓰기·다른 키·하위 에이전트·맥락·사용량 분석·밖 세션
    ("workmore", "srv", "예약·찾기·백업·기기·공유 넓히기"),  # b3b-1211 예약 횟수·끝·기록, 대화·메모 찾기, 매일 백업·되살리기, 기기, 공유, 끝 기준, 폴더, 그림 전후, 저장소 기록, 이슈
    ("reach", "srv", "원격 SSH·Mac 목록·로그인 상태"),  # b3c-1211 프로젝트 SSH 대상(기본 꺼짐)·포트 잇기·/macs·/logins
    ("phone", "srv", "아이폰 일꾼 통로"),              # need.kind phone. flow 뒤에
    ("choice", "srv", "고르는 카드"),                 # choice-1210 일 AI 가 작업 중간에 내는 고르기. flow·phone·shipgate 뒤에
    ("talkreply", "srv", "그 자리 답"),               # 줄에서 이어 말하면 답 한 줄과 진행 줄
    ("roundlog", "srv", "결과 기록"),                 # 차례별 결과 카드. talkreply 뒤에
    ("mediaout", "srv", "미디어 출력"),               # 소리·영상·그림 출력
    ("skillrefine", "sr", "스킬 설명 정제"),           # GET/POST /skills
    ("cardinfo", "srv", "일 카드 쓴 양·닫기 지킴"),     # state.done[].used, closed
    ("signals", "srv", "지켜보기"),                  # 서버 꺼짐·빌드 실패·일정·메일 → 줄 열기. flow 뒤에
    ("addons", "srv", "내 기능"),                    # 사용자가 붙이는 작은 에이전트. 예약 말·신호 뒤에
    ("addonplan", "srv", "말로 기능 붙이기"),
    ("memsheet", "srv", "기억 한 장"),                # GET/POST /memory
    ("brain", "srv", "에이전트 머리"),                # plop AI 를 OpenAI 호환 /v1 으로 (이 Mac 안에서만)
    ("memo", "srv", "메모"),                         # 담기 → 곱씹기 → 꺼내 묻기. linkmemo·suggest·flow 뒤에
    ("keep", "srv", "일정·메모로 간직하기"),           # 때가 있는 말은 일정, 없는 말은 메모. memo·schedule 뒤에
    ("judge", "srv", "판단 한 줄"),                   # memo 뒤에
    ("capture", "srv", "화면 찍기 영상"),              # readable·flow 뒤에
    ("detect", "srv", "깔린 AI 찾기"),                # detect-1210 켤 때·한 시간마다 Claude·Codex·Gemini·로컬을 찾아 역할에 더함
    ("backup", "srv", "통째 백업"),                 # backup-1211 내 자료 통째 내려받기·새 판 전 백업
    ("share", "srv", "결과를 링크로"),             # share-1211(238) 기한 있는 보기 전용 링크(중계에 잠근 채)
    ("aimore", "srv", "AI 더 붙이기"),            # ai3-1211(254·256·257·258·251) 깔린 ACP AI 찾아 붙이기·보내기 전 막힘
    ("aiaccounts", "srv", "Claude 계정 여러 개"),   # ai3-1211(270·401·807) 계정 더하기·로그인·차례
    ("presets", "srv", "맡기기 묶음"),             # ai3-1211(263) AI·모델·노력·권한 이름으로 저장
    ("chats", "srv", "다른 곳에서 한 AI 대화"),   # chats-1211(옛 이름 sessions 는 v1.12 세션 현황 파일이라 바꿈)(226·301·351·352·619) 터미널 Claude·Codex 대화 찾아 이어 맡기기
    ("compose", "srv", "작성칸 손질"),            # compose2-1211(277·278·283·289·290·297·331·350) @·/·자주 쓰는 부탁·보내기 방식·갈래
    ("lineopt", "srv", "줄 손질"),                # lines2-1211(205·190·212·192) 고정·보관·메모·여러 줄 한꺼번에
    ("jobctl", "srv", "줄·일 다루기"),
    ("finish", "srv", "완주"),
    ("aiflow", "srv", "일 AI 가 청하는 것"),
    ("peers", "srv", "여러 Mac"),                 # peers-1211(709·702) 다른 Mac 의 plop 을 link 로 붙여 한 목록·그 Mac 에서 돌리기
    ("selfupdate", "srv", "plop 새 판 받기"),        # update-1211(937) 새 판 확인·받기·되돌리기 (받은 판만)
    ("diag", "srv", "문제 한 줄·진단 묶음"),         # diag-1211 깨진 파일·통로 실패·로그인 풀림·AI 새 판
    ("perffield", "srv", "앱 끊김 기록"),              # 플롭-817 TestFlight 앱이 화면별 빠진 장 수만 보냄 (POST/GET /perf/hitch)
    ("firstrun", "srv", "첫 실행"),                 # firstrun-1211 첫 실행 한 장 GET/POST /firstrun, state.firstrun, done[].took. detect 뒤에
    ("awake", "srv", "Mac 깨워 두기"),             # firstrun-1211 일하는 동안만 caffeinate (GET/POST /awake)
    ("cli", "srv", "터미널 명령"),                  # cli-1211 tools/plop 의 서버 몫: /jobs/N?wait, /config/reload, /cli, /cli/where
    ("term", "srv", "터미널"),                      # term-1211 pty 터미널·일 출력·plop 이 띄운 프로세스 (workwhere.py)
    ("files", "srv", "파일"),                       # files-1211 트리·보기·고쳐 저장·찾기·휴지통·zip (workwhere.py)
    ("siteopts", "srv", "작업 자리 옵션"),          # site-1211 맡길 때 자리 고르기·가지 이름·프로젝트 규칙 한 곳. worksite 뒤에
    ("projhome", "srv", "프로젝트 폴더·꾸미기"),   # proj2-1211(160·196·197·214·219·221·225) 규칙 한 곳(siteopts)에 칸만 더함
    ("room", "srv", "프로젝트 대화방"),           # room-1217 프로젝트마다 메인 대화: 있는 기록을 모아 보여 줌(새 저장 없음). projhome 뒤에
    ("anyfile", "srv", "어떤 파일이든 받기"),         # anyfile-1225 POST /upload 큰 파일 나눠 올리기, 모르는 형식 살피기
    ("ports", "srv", "포트·스크립트"),             # ports-1211 빈 포트·듣는 포트·거쳐 보기·프로젝트 스크립트. term 뒤에
    ("quick", "srv", "빠른 말"),                    # quick-1211 자주 맡기는 말
    ("preview", "srv", "미리보기·브라우저"),         # shot-1211 폰·넓은 화면 두 장, 콘솔 오류, 마지막 화면, 전용 브라우저, 확장 보기 창
    ("extend", "srv", "붙는 것 한 목록"),           # extend-1211 GET /extend 내 기능·꾸러미·스킬·MCP·사전·AI 한 목록, 바깥 것 붙이기·새 판·끼울 자리
    ("direct", "srv", "Mac과 Google 직접 연결"),
    ("plopcall", "srv", "plop 도구"),               # extend-1211 일 AI 가 쓰는 plop MCP (/internal/plop/*). extend 뒤에
    ("bridges", "srv", "바깥 통로·가져오기"),         # extend-1211 텔레그램·Slack 잇기, 이슈 출처, /import, 좁은 키. extend 뒤에
    ("prefs", "srv", "설정 더하기"),               # set2-1211(766·814·815·822·838) 설정 찾기·작성칸에서 설정 열기·프록시·작업 폴더·디스크
    ("cardrole", "srv", "과정·결과 카드 나눔"),        # cardrole-1218 결과 줄·결과 화면·대화방에 process·missed·card 를 더함. 앞 조각들이 감싼 길을 다시 감싸므로 뒤쪽에
    ("landed", "srv", "원본에 들어갔나"),              # merge-1223 결과 카드의 "원본에 들어갔어요" 한 줄, 못 들어간 까닭과 단추. worksite 뒤에
    ("onecard", "srv", "결과 카드 하나"),              # card-1223 스레드에는 내 말과 결과 카드 하나만(cards=3). cardrole·landed 뒤에
    ("lastask", "srv", "마지막 확인 한 장"),            # super-end-1225 Super 는 하는 동안 묻지 않고 끝에 한 번만. 올리기·고르기·합치기 뒤, turncard 앞에
    ("turncard", "srv", "내 차례 카드"),              # turn-1223 어디서 보든 같은 카드·닫기·5초 안에 취소·다시 하기. 카드를 내는 조각(flow·choice·signals·memo·extend) 모두 뒤에
    ("tidyweek", "tidyweek", "대청소"),               # 꼭 맨 뒤에(그때까지 붙은 주소를 셈)
]

LOADED = []    # 붙은 조각 이름
FAILED = {}    # 이름 → 까닭


def _schedule(mod, s):
    import daily
    sch = mod.install(s.STORE, s.WORKER, s.ROUTES, s.Bad)
    daily.install(s.STORE, sch, s.ROUTES, s.Bad)
    try:   # v1.16 제안: 원할 만한 자료를 알아서 찾아 프로젝트 > 제안에 (예약에 붙는다)
        import suggest
        suggest.install(s.STORE, s.WORKER, sch, s.ROUTES, s.Bad)
        LOADED.append("suggest")
    except Exception as e:
        _fail("suggest", "제안", e)


def _keylend(mod, s):
    mod.install(s.STORE, s.ROUTES, s.Bad)


def _tidyweek(mod, s):
    mod.install_routes(s)
    mod.install(s)


_CALL = {
    "srv": lambda m, s: m.install(s),
    "sr": lambda m, s: m.install(s.STORE, s.ROUTES, s.Bad),
    "swr": lambda m, s: m.install(s.STORE, s.WORKER, s.ROUTES, s.Bad),
    "r": lambda m, s: m.install(s.ROUTES, s.Bad),
    "otel": lambda m, s: m.install(s.STORE, s.ROUTES, s.Bad, s.DATA),
    "account": lambda m, s: m.install(s.ROUTES, s.Bad, data_dir=s.DATA, port_fn=s.current_port, version=s.VERSION),
    "link": lambda m, s: m.install(s.ROUTES, s.Bad, data_dir=s.DATA, port_fn=s.current_port, version=s.VERSION),
    "talkabout": lambda m, s: m.install(s.STORE, s.WORKER, s.ROUTES, s.Bad, max_upload=s.MAX_UPLOAD),
    "schedule": _schedule,
    "keylend": _keylend,
    "tidyweek": _tidyweek,
}


def _fail(name, label, e):
    FAILED[name] = "%s %s" % (type(e).__name__, str(e)[:160])
    sys.stderr.write("[plop] %s 조각을 붙이지 못함: %s %s\n" % (label, type(e).__name__, str(e)[:160]))


def _mine():
    """내 plop 에만 있는 조각 목록(mine/pieces.py). 폴더가 없으면 빈 목록."""
    folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mine")
    if not os.path.isfile(os.path.join(folder, "pieces.py")):
        return []
    if folder not in sys.path:
        sys.path.append(folder)   # 뒤에 둔다: 이름이 같으면 plop 조각이 먼저
    try:
        return list(importlib.import_module("pieces").LATE)
    except Exception as e:
        _fail("mine", "내 조각", e)
        return []


def pages():
    """내 조각이 설정 화면에 걸어 둘 화면 [(이름, 주소)] (mine/pieces.py PAGES). 없으면 빈 목록."""
    return list(getattr(sys.modules.get("pieces"), "PAGES", []))


def load(server, phase):
    """phase: "early" | "late". server: server 모듈(STORE·WORKER·ROUTES·Bad 가 채워진 뒤)."""
    for name, how, label in (EARLY if phase == "early" else LATE + _mine()):
        if how == "keylend" and getattr(server, "keylend", None) is None:
            continue   # server.py 가 처음에 못 불렀으면(열쇠고리 도우미 없음) 건너뜀
        try:
            mod = importlib.import_module(name)
            _CALL[how](mod, server)
            LOADED.append(name)
        except Exception as e:
            _fail(name, label, e)


def listing():
    return {"loaded": list(LOADED), "failed": dict(FAILED),
            "order": [n for n, _, _ in EARLY + LATE]}
