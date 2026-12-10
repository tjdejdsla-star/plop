# -*- coding: utf-8 -*-
"""plop 서버에 붙는 조각(기능 모듈) 목록과 붙이는 순서.

조각 하나 = 파이썬 파일 하나. 서버가 켜질 때 이 목록 차례대로 install 을 부른다.
조각이 없거나 붙다가 실패해도 plop 은 그대로 돈다(server.log 에 한 줄, GET /internal/hooks 의 failed).
차례가 중요하다: 뒤에 붙는 조각이 앞 조각의 결과를 다듬는다(끼울 자리 차례는 hooks.py).

새 조각 넣기: 파일을 만들고 아래 목록 알맞은 자리에 한 줄. server.py 는 고치지 않는다.
끄기: 대부분의 조각은 data/config.json 에 자기 칸 {"off": true} 를 둔다(docs/설정.md).

부르는 꼴(how)
  srv     install(server 모듈)                     — 새 조각은 이 꼴로
  sr      install(STORE, ROUTES, Bad)
  swr     install(STORE, WORKER, ROUTES, Bad)
  그 밖   아래 _CALL 에 적은 꼴
"""
import importlib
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
    ("duedone", "srv", "마감 끝냄"),                  # 학교 마감 끝냄 표시 POST /due/done
    ("haksa", "srv", "학사일정"),                     # 플롭-537 학사일정과 여러 날 보기 GET /days·/school
    ("shipgate", "srv", "올리기"),                   # 고친 것을 올리기까지, 못 올렸으면 카드
    ("replylog", "srv", "누른 기록"),                 # 쓰기 요청마다 시각·기기·고른 것
    ("limitwatch", "srv", "한도"),                   # 한도 주의 한 줄·재작업 목록
    ("held", "srv", "받아 둔 말"),                    # 한도·꺼짐 동안 온 말 받아 두기
    ("playground", "swr", "만져서 고치기"),            # /playground
    ("autotune", "swr", "저절로 다듬기"),             # /tune
    ("readable", "srv", "읽기 좋은 글"),              # 결과를 요약으로 깔끔하게. flow 보다 앞에
    ("flow", "srv", "줄 흐름"),                      # 줄 하나 = 목표 하나. 상태 넷·내 차례·/inbox
    ("guard", "srv", "덮어쓰기 지킴이"),               # flow 뒤에
    ("worksite", "srv", "각자 자리"),                 # 코드 일은 그 일만의 자리에서. guard 뒤에
    ("expert", "srv", "전문가 모드"),                 # x-1210 바뀐 파일·과정·PR (보는 쪽만 다름). worksite 뒤에
    ("phone", "srv", "아이폰 일꾼 통로"),              # need.kind phone. flow 뒤에
    ("talkreply", "srv", "그 자리 답"),               # 줄에서 이어 말하면 답 한 줄과 진행 줄
    ("roundlog", "srv", "결과 기록"),                 # 차례별 결과 카드. talkreply 뒤에
    ("mediaout", "srv", "미디어 출력"),               # 소리·영상·그림 출력
    ("skillrefine", "sr", "스킬 설명 정제"),           # GET/POST /skills
    ("cardinfo", "srv", "일 카드 쓴 양·닫기 지킴"),     # state.done[].used, closed
    ("signals", "srv", "바깥 신호"),                  # 서버 꺼짐·빌드 실패·일정·메일 → 줄 열기. flow 뒤에
    ("addons", "srv", "내 기능"),                    # 사용자가 붙이는 작은 에이전트. 예약 말·신호 뒤에
    ("addonplan", "srv", "말로 기능 붙이기"),
    ("memsheet", "srv", "기억 한 장"),                # GET/POST /memory
    ("brain", "srv", "에이전트 머리"),                # plop AI 를 OpenAI 호환 /v1 으로 (이 Mac 안에서만)
    ("memo", "srv", "메모"),                         # 담기 → 곱씹기 → 꺼내 묻기. linkmemo·suggest·flow 뒤에
    ("judge", "srv", "판단 한 줄"),                   # memo 뒤에
    ("capture", "srv", "화면 찍기 영상"),              # readable·flow 뒤에
    ("detect", "srv", "깔린 AI 찾기"),                # detect-1210 켤 때·한 시간마다 Claude·Codex·Gemini·로컬을 찾아 역할에 더함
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
    sys.stderr.write("[hub] %s 조각을 붙이지 못함: %s %s\n" % (label, type(e).__name__, str(e)[:160]))


def load(server, phase):
    """phase: "early" | "late". server: server 모듈(STORE·WORKER·ROUTES·Bad 가 채워진 뒤)."""
    for name, how, label in (EARLY if phase == "early" else LATE):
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
