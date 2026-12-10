#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-499 Skill++ 새 스킬·프로젝트 이름·설명 자동 차별화 규칙 시험.
python3 tests/skillrefine_499_test.py"""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubskillpp-"))
os.environ["HUB_DATA"] = tmp + "/unit_data"
os.makedirs(tmp + "/unit_data", exist_ok=True)
sys.path.insert(0, HUB)

import dispatch as D
import skillrefine as SR
import store

ok_n = 0


def check(name, cond, detail=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if detail is not None:
            print("    상세:", detail, flush=True)
        raise SystemExit(1)
    ok_n += 1


print("1. 핵심 정제 파이프라인(스킬: 설명 차별화 · 맡지 않는 일 · 이름 명확화)")
st = store.Store(os.path.join(tmp, "unit_data", "hub.db"))
SR.ensure(st)

# 첫 스킬: 기존 항목이 없으므로 이름·설명 그대로
s1 = SR.register_skill(
    st,
    "논문 작성",
    "학술 논문을 작성하고 정리한다",
    "AI 모델 실험 설계, 벤치마크 표 정리, 컴퓨터과학 관련 연구와 아키텍처 비교를 작성한다.",
)
check("첫 스킬은 이름·설명 그대로", s1["name"] == "논문 작성" and s1["desc"] == "학술 논문을 작성하고 정리한다" and not s1["collided"], s1)

# 둘째 스킬: 이름·겉설명이 똑같지만 본문은 생물학 논문
s2 = SR.register_skill(
    st,
    "논문 작성",
    "학술 논문을 작성하고 정리한다",
    "생물학 실험 논문과 세포 표본 분석, 유전자 실험 방법론 섹션을 작성한다.",
)
check("동명 스킬은 본문 근거 한정어 부착", s2["collided"] and s2["name"] == "논문 작성 (생물학)" and s2["qualifier"] == "생물학", s2)
check("가장 가까운 기존 스킬과 비교해 설명 차별화", s2["closest"] == "논문 작성" and "생물학" in s2["core"] and ("구분" in s2["core"]), s2)
check("새 설명에 '맡지 않는 일' 자동 포함", "맡지 않는 일:" in s2["desc"] and ("AI" in s2["exclude_text"] or "벤치마크" in s2["exclude_text"]), s2)
check("제외 구문에 겹치는 머리 낱말('논문')을 그대로 반복하지 않음", "논문" not in s2["exclude_text"], s2)

# 기존 첫 스킬은 전혀 수정되지 않아야 함(안정성)
row1 = st.q("SELECT name, desc, raw_name, raw_desc FROM skills WHERE name='논문 작성'")[0]
check("기존 스킬 이름·설명은 수정되지 않음", row1["name"] == "논문 작성" and row1["desc"] == "학술 논문을 작성하고 정리한다", dict(row1))

# 셋째 스킬: 이름은 안 겹치지만 기존 '논문 작성'과 관련된 분야 -> 이름 그대로, 설명 차별화 + 맡지 않는 일 자동 포함
s3 = SR.register_skill(
    st,
    "초록 요약",
    "학술 논문 초록과 핵심 결론을 요약한다",
    "학술 논문 초록에서 연구 질문, 실험 결론, 기여도를 세 줄로 요약한다.",
)
check("이름이 안 겹치면 원래 이름 그대로", not s3["collided"] and s3["qualifier"] is None and s3["name"] == "초록 요약", s3)
check("안 겹치는 관련 스킬은 설명 차별화·'맡지 않는 일' 자동 포함", "구분" in s3["core"] and "맡지 않는 일:" in s3["desc"], s3)

# 완전히 무관한 스킬은 억지 차별화·맡지 않는 일을 붙이지 않음(검토 2 반영)
s_unrel = SR.register_skill(
    st,
    "식단표 관리",
    "주간 식단과 장보기 목록을 정리한다",
    "일주일 아침·점심·저녁 급식 식단표와 재료별 마트 장보기 목록을 만든다.",
)
check("유사도 낮은 무관 스킬은 이름·설명 그대로 유지",
      not s_unrel["collided"] and s_unrel["name"] == "식단표 관리" and s_unrel["closest"] is None and "맡지 않는 일:" not in s_unrel["desc"],
      s_unrel)

# 넷째 스킬: 동명 3번째(물리학) -> 원본 기록 H_{t-1} 만 읽어 2번째의 제외 구문이 오염되지 않음
s4 = SR.register_skill(
    st,
    "논문 작성",
    "학술 논문을 작성하고 정리한다",
    "물리학 양자역학 수식 유도와 입자 가속기 실험 논문 섹션을 작성한다.",
)
check("3번째 동명 스킬은 물리학 한정어", s4["collided"] and s4["name"] == "논문 작성 (물리학)", s4)
check("원본 기록 분리 저장: 2번째 스킬의 raw_desc 에 제외 구문이 없음",
      "맡지 않는 일" not in st.q("SELECT raw_desc FROM skills WHERE name='논문 작성 (생물학)'")[0]["raw_desc"])
check("3번째 스킬 제외 목록에 앞선 이웃(최대 3개) 반영", "맡지 않는 일:" in s4["desc"] and len(s4["excludes"]) <= 3 and len(s4["excludes"]) >= 2, s4)

print("2. 머리 낱말 충돌 규칙(한국어 2글자 이상 / 영문 4글자 이상)과 이중 한정어·길이 상한")
h_ko = [{"name": "수업 자료", "raw_name": "수업 자료", "raw_desc": "미술 감상 활동지와 명화 도판 제작", "body": "중학교 미술 감상 활동지와 모둠 토의 질문지를 제작한다."}]
r_head = SR.refine("수업 평가", "학생 수업 평가 기준을 만든다", "수행평가 채점 루브릭과 서술형 배점표를 작성한다.", existing=h_ko)
check("한국어 첫 낱말('수업') 충돌 시 한정어 부착", r_head["collided"] and r_head["name"].startswith("수업 평가 (") and r_head["qualifier"] in ("수행평가", "채점", "루브릭"), r_head)

r_already = SR.refine("수업 평가 (루브릭)", "서술형 배점표 작성", "수행평가 채점 루브릭 작성", existing=h_ko)
check("이미 괄호 한정어가 있고 동명이 아니면 이중 괄호 없음", r_already["name"] == "수업 평가 (루브릭)", r_already)

h_en = [
    {"name": "pdf-merge", "raw_name": "pdf-merge", "raw_desc": "Merge multiple PDF documents into one file", "body": "Combines PDF pages in order with bookmarks."},
    {"name": "paper-writing", "raw_name": "paper-writing", "raw_desc": "Draft academic papers", "body": "Computer vision benchmarks and neural network ablation tables."},
]
r_short_head = SR.refine("pdf-split", "Split PDF pages into separate files", "Extracts page ranges from PDF documents.", existing=h_en)
check("영문 3글자 이하 머리('pdf')는 머리 충돌 아님 -> 이름 그대로", not r_short_head["collided"] and r_short_head["name"] == "pdf-split", r_short_head)
check("영문 이름 스킬도 기본 '맡지 않는 일' 포함", "맡지 않는 일:" in r_short_head["desc"], r_short_head)

r_en_exact = SR.refine("paper-writing", "Draft academic papers", "Biology microscopy assay protocols and genome sequencing tables.", existing=h_en)
check("영문 slug 동명 충돌 시 하이픈 한정어 부착", r_en_exact["collided"] and r_en_exact["name"].startswith("paper-writing-"), r_en_exact)

# 이미 '맡지 않는 일:' 이 들어 있는 설명도 중복 표기되지 않음(유사도 있는 관련 스킬)
r_nodup = SR.refine("감상문 피드백", "미술 감상 활동지 피드백. 맡지 않는 일: 명화 도판 제작", "중학교 미술 감상문 첨삭과 표현 조언 작성", existing=h_ko)
check("'맡지 않는 일:' 중복 표기 없음", r_nodup["desc"].count("맡지 않는 일:") == 1, r_nodup)

# 검토 2: 영어 2글자 허사(is·or·in·as 등) 때문에 무관한 'morning' 이 붙지 않는지 확인
h_morning = [
    {"name": "morning", "raw_name": "morning", "raw_desc": "Morning briefing is or in as an overview of daily news", "body": "Summarize weather and news in the morning as a brief."},
    {"name": "setup-writing-style", "raw_name": "setup-writing-style", "raw_desc": "Configure tone and writing style", "body": "Adjust surface voice and sentence rhythm for essays."},
]
r_en_unrel = SR.refine("piano-chords", "Practice jazz piano voicings is or in as an arpeggio", "Learn seventh chords, inversions, and swing accompaniment on piano.", existing=h_morning)
check("영어 2글자 허사로 무관한 'morning' 오매칭 없음", r_en_unrel["closest"] is None and "morning" not in r_en_unrel["desc"] and "구분" not in r_en_unrel["desc"], r_en_unrel)

# 검토 3: 긴 이웃 이름에서도 낱말 중간 잘림·미닫힘 괄호 없음
h_long_nb = [
    {"name": "blender-environment-kits", "raw_name": "blender-environment-kits", "raw_desc": "Terrain heightmap foliage scattering in Blender", "body": "Procedural terrain, heightmap displacement, and foliage scattering for outdoor environments."},
    {"name": "blender-addon-development", "raw_name": "blender-addon-development", "raw_desc": "Extension manifest operator panel development in Blender", "body": "Build Blender 5.3 extension packages, operator classes, and UI panel registrations."},
]
r_long_nb = SR.refine("scene-camera-rig", "Camera rig tracking for Blender scenes", "Configure camera dolly paths and focal tracking in Blender scenes.", existing=h_long_nb)
check("긴 이웃 이름 제외 구문에 괄호 불균형·낱말 중간 잘림 없음",
      bool(r_long_nb["excludes"])
      and all(c.count("(") == c.count(")") for c in r_long_nb["excludes"])
      and not any("hei" in c and "heightmap" not in c for c in r_long_nb["excludes"])
      and all("in·" not in c and "or·" not in c for c in r_long_nb["excludes"]),
      r_long_nb)

# 길이 상한 298자 초과 시 핵심 설명은 유지하고 제외 구문만 뒤에서 줄임
long_hist = [
    {"name": "항목알파", "raw_name": "항목알파", "raw_desc": "델타 파이프라인 알파 검증 " + ("알파업무 " * 10), "body": "델타 파이프라인 알파전용 " * 15},
    {"name": "항목베타", "raw_name": "항목베타", "raw_desc": "델타 파이프라인 베타 검증 " + ("베타업무 " * 10), "body": "델타 파이프라인 베타전용 " * 15},
    {"name": "항목감마", "raw_name": "항목감마", "raw_desc": "델타 파이프라인 감마 검증 " + ("감마업무 " * 10), "body": "델타 파이프라인 감마전용 " * 15},
]
long_desc = "델타 파이프라인 특화 업무를 아주 자세하게 처리하고 검증하는 핵심 설명입니다 " + ("델타세부절차 " * 20)
r_cap = SR.refine("항목델타", long_desc, "델타전용 파이프라인 검증", existing=long_hist)
check("최종 설명 298자 상한 준수 및 핵심 설명 보존", len(r_cap["desc"]) <= 298 and len(r_cap["core"]) <= 220 and r_cap["desc"].startswith(r_cap["core"]), (len(r_cap["desc"]), r_cap))

print("3. SKILL.md 파일 정제 & CLI")
skdir = os.path.join(tmp, "skills")
os.makedirs(os.path.join(skdir, "paper-ai"), exist_ok=True)
os.makedirs(os.path.join(skdir, "paper-bio"), exist_ok=True)
old_md = "---\nname: 논문 작성\ndescription: 학술 논문을 작성한다\n---\n\n# AI 논문\nAI 모델 실험과 벤치마크 표를 작성한다.\n"
new_body = "\n# 생물학 논문\n세포 표본 분석과 유전자 실험 방법론을 작성한다.\n"
new_md = "---\nname: 논문 작성\ndescription: 학술 논문을 작성한다\n---\n" + new_body
p_old = os.path.join(skdir, "paper-ai", "SKILL.md")
p_new = os.path.join(skdir, "paper-bio", "SKILL.md")
open(p_old, "w", encoding="utf-8").write(old_md)
open(p_new, "w", encoding="utf-8").write(new_md)

proc = subprocess.run(
    [sys.executable, os.path.join(HUB, "skillrefine.py"), "apply", p_new, "--dirs", skdir],
    capture_output=True, text=True, check=True,
)
cli_res = json.loads(proc.stdout)
updated_new = open(p_new, encoding="utf-8").read()
meta_new, _, body_after = SR.parse_skill_md(updated_new)
check("CLI apply: 이름 한정어·설명 차별화·맡지 않는 일 반영",
      meta_new.get("name") == "논문 작성 (생물학)" and "구분" in meta_new.get("description", "") and "맡지 않는 일:" in meta_new.get("description", ""),
      (cli_res, meta_new))
check("CLI apply: 새 스킬 본문과 기존 스킬 파일은 한 글자도 안 바뀜",
      body_after == new_body and open(p_old, encoding="utf-8").read() == old_md)

print("4. dispatch.py 프로젝트 자동 정제")
D.ensure(st)
p1 = D.add_project(st, "MySite", "학생 작품 웹 전시 사이트 운영", body="학생 미술 작품 온라인 전시, 웹 갤러리, 교사 관리 페이지 운영")
check("첫 프로젝트는 이름·설명 그대로", p1["name"] == "MySite" and p1["about"] == "학생 작품 웹 전시 사이트 운영", p1)

p2 = D.add_project(st, "MySite", "학생 작품 전시 서비스", body="아이폰 카메라 촬영, 출품 QR 스캔, 모바일 현장 심사 앱")
check("동명 새 프로젝트는 본문 한정어 부착", p2["name"].startswith("MySite (") and p2["refinement"]["collided"], p2)
check("새 프로젝트 설명 차별화 + '맡지 않는 일' 자동 기재", "구분" in p2["about"] and "맡지 않는 일:" in p2["about"], p2)
check("기존 MySite 프로젝트는 원본 그대로 유지", st.q("SELECT about FROM projects WHERE name='MySite'")[0]["about"] == "학생 작품 웹 전시 사이트 운영")

p3 = D.add_project(st, "전시 도록", "학생 작품 전시 도록 PDF 제작", body="학생 미술 작품 사진과 캡션을 모아 전시 도록을 편집한다.")
check("이름이 안 겹치는 관련 새 프로젝트는 이름 그대로 + 차별화 + 맡지 않는 일",
      p3["name"] == "전시 도록" and not p3["refinement"]["collided"] and "구분" in p3["about"] and "맡지 않는 일:" in p3["about"], p3)

# 검토 1: touch_project 로 머리 낱말이 겹치는 새 프로젝트가 여러 번 들어와도 후보 1개만 생기고 두 번째 항목에서 승격 가능
D.add_project(st, "수업 자료", "미술 감상 활동지 제작", body="중학교 미술 감상 활동지와 명화 도판 카드 제작")
t_names = [
    D.touch_project(st, "수업 평가", state="maybe", about="학생 수업 평가 기준 만들기", body="수행평가 채점 루브릭과 서술형 등급 배점표 작성")
    for _ in range(4)
]
t_rows = [dict(r) for r in st.q("SELECT name, state, about, raw_name, raw_about FROM projects WHERE raw_name='수업 평가'")]
check("touch_project 4회 반복 호출에도 후보 1개만 유지(중복 생성 없음)",
      len(set(t_names)) == 1 and len(t_rows) == 1 and t_names[0].startswith("수업 평가 ("),
      (t_names, t_rows))
t_row = t_rows[0]
check("touch_project 로 새 프로젝트 생성 시에도 머리 충돌 한정어·차별화·맡지 않는 일 자동 적용",
      "구분" in t_row["about"] and "맡지 않는 일:" in t_row["about"] and t_row["raw_name"] == "수업 평가",
      t_row)
check("project_row 가 정제 전 이름(raw_name)으로도 기존 후보를 찾음",
      (D.project_row(st, "수업 평가") or {}).get("name") == t_names[0])
# 다른 entry 로 두 번째 일이 들어오면 후보 -> 정식 프로젝트 승격 확인
e1 = st.add_entry("수행평가 기준표 만들기", "hub")
j1 = st.add_job(e1, "수행평가 기준표 만들기", "수행평가 기준표 만들기", "글쓰기", [], body="수행평가 채점 루브릭 작성")
D.on_item(st, j1, {"topic": "수업 평가", "topic_about": "학생 수업 평가 기준"}, {"topic": "수업 평가", "title": "수행평가 기준표 만들기", "body": "수행평가 채점 루브릭 작성"}, {"id": e1})
e2 = st.add_entry("서술형 배점표 수정", "hub")
j2 = st.add_job(e2, "서술형 배점표 수정", "서술형 배점표 수정", "글쓰기", [], body="서술형 등급 배점표 수정")
D.on_item(st, j2, {"topic": "수업 평가", "topic_about": ""}, {"topic": "수업 평가", "title": "서술형 배점표 수정", "body": "서술형 등급 배점표 수정"}, {"id": e2})
promoted = st.q("SELECT name, state FROM projects WHERE name=?", (t_names[0],))[0]
check("같은 갈래가 두 번째로 오면 정제된 후보가 정식 프로젝트(on)로 승격", promoted["state"] == "on", dict(promoted))

print("5. 서버 API 통합 시험 (/skills, /skills/refine, /projects, /projects/cards)")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
os.makedirs(WORK + "/작업실", exist_ok=True)
os.makedirs(tmp + "/srv_data", exist_ok=True)
os.makedirs(tmp + "/sessions", exist_ok=True)
with open(tmp + "/srv_data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 1, "sian": {"auto": False}}, f)
env = dict(os.environ, HUB_DATA=tmp + "/srv_data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT),
           HUB_CLAUDE=tmp + "/none", HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none",
           HUB_CARDS=HUB + "/cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0")


def call(path, body=None):
    req = urllib.request.Request(
        BASE + path,
        data=json.dumps(body).encode("utf-8") if body is not None else None,
        headers={"Content-Type": "application/json"},
        method="POST" if body is not None else "GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/srv.err", "w"))
srv.stdout.readline()
time.sleep(0.4)
try:
    code, r1 = call("/skills", {"name": "번역 도우미", "desc": "문서를 한국어로 번역한다", "body": "영어 논문과 기술 문서를 자연스러운 한국어로 번역한다."})
    check("POST /skills 첫 스킬 등록", code == 200 and r1["ok"] and r1["skill"]["name"] == "번역 도우미", r1)

    code, prev = call("/skills/refine", {"name": "번역 도우미", "desc": "문서를 한국어로 번역한다", "body": "일본어 미술사 도록과 전시 해설 문장을 한국어로 번역한다."})
    check("POST /skills/refine 미리 보기(한정어·차별화·맡지 않는 일)",
          code == 200 and prev["result"]["name"] == "번역 도우미 (일본어)" and "구분" in prev["result"]["desc"] and "맡지 않는 일:" in prev["result"]["desc"],
          prev)

    code, r2 = call("/skills", {"name": "번역 도우미", "desc": "문서를 한국어로 번역한다", "body": "일본어 미술사 도록과 전시 해설 문장을 한국어로 번역한다."})
    check("POST /skills 동명 스킬 자동 정제 등록", code == 200 and r2["skill"]["name"] == "번역 도우미 (일본어)" and "맡지 않는 일:" in r2["skill"]["desc"], r2)

    code, r3 = call("/skills", {"name": "해설 다듬기", "desc": "전시 도록 문장을 한국어로 다듬는다", "body": "미술관 전시 해설과 도록 문장을 관람객이 읽기 쉬운 한국어로 교정한다."})
    check("POST /skills 비충돌 관련 스킬 이름 유지 + 차별화 + 맡지 않는 일",
          code == 200 and r3["skill"]["name"] == "해설 다듬기" and "구분" in r3["skill"]["desc"] and "맡지 않는 일:" in r3["skill"]["desc"], r3)

    code, lst = call("/skills")
    check("GET /skills 3건 조회", code == 200 and len(lst["skills"]) == 3, lst)

    code, pr1 = call("/projects", {"name": "MyNote", "about": "가정통신문과 세특 글쓰기 웹 도구", "body": "학교 가정통신문 초안 작성과 세특 문장 다듬기 웹 서비스"})
    code, pr2 = call("/projects", {"name": "MyNote", "about": "글쓰기 도구", "body": "학생 포트폴리오 PDF 조판과 인쇄 레이아웃 편집기"})
    code, pr3 = call("/projects", {"name": "임용 기본서", "about": "미술 임용 기본서 PDF 조판", "body": "B5 인쇄용 미술 교육론·서양미술사 서브노트 조판"})
    check("POST /projects 동명 한정어·비충돌 이름 유지·차별화·맡지 않는 일",
          code == 200
          and pr1["project"]["name"] == "MyNote"
          and pr2["project"]["name"].startswith("MyNote (")
          and "구분" in pr2["project"]["about"] and "맡지 않는 일:" in pr2["project"]["about"]
          and pr3["project"]["name"] == "임용 기본서" and "맡지 않는 일:" in pr3["project"]["about"],
          (pr1, pr2, pr3))

    code, cards = call("/projects/cards")
    card_map = {c["name"]: c for c in cards.get("projects") or []}
    check("GET /projects/cards 에 정제된 프로젝트 카드 반영",
          "MyNote" in card_map and pr2["project"]["name"] in card_map and "맡지 않는 일:" in card_map[pr2["project"]["name"]]["about"],
          card_map)

    err = open(tmp + "/srv.err", encoding="utf-8").read()
    check("서버 오류 없음(skillrefine)", "스킬 설명 정제 조각을 붙이지 못함" not in err and "Traceback" not in err, err)
finally:
    srv.terminate()
    try:
        srv.wait(timeout=5)
    except Exception:
        srv.kill()

print("6. 지시문 규칙 반영 확인")
plan_md = open(os.path.join(HUB, "prompts", "plan.md"), encoding="utf-8").read()
work_md = open(os.path.join(HUB, "prompts", "work.md"), encoding="utf-8").read()
check("plan.md 에 Skill++ 세 규칙(차별화·맡지 않는 일·겹칠 때만 한정어) 포함",
      "맡지 않는 일" in plan_md and "한정어" in plan_md and "차별화" in plan_md)
check("work.md 에 새 스킬 추가 시 Skill++ 규칙·도구 안내 포함",
      "맡지 않는 일" in work_md and "한정어" in work_md and "skillrefine.py" in work_md)

print("\n모두 통과: %d개" % ok_n)
