#!/usr/bin/env python3
"""plopfix-319: 일 상세 화면의 단계별 상세 정보(step_details)와 통합 기록 검증."""
import json
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)

import store as store_mod
import worker as worker_mod


def test_single_job_and_limit():
    with tempfile.TemporaryDirectory() as td:
        st = store_mod.Store(os.path.join(td, "plop.db"))
        eid = st.add_entry("원문 테스트", "app")
        plan = [
            {"t": "원인 찾기", "who": "Claude", "s": "c"},
            {"t": "코드 고치기", "who": "Claude", "s": "w"},
            {"t": "확인하기", "who": "Claude", "s": "w"},
        ]
        jid = st.add_job(eid, "원문 테스트", "테스트 일", "작업실", plan)
        for i in range(60):
            st.note(jid, "1단계 기록 %d" % i, quiet=True)
        plan[0]["s"] = "d"
        plan[1]["s"] = "c"
        st.update_job(jid, quiet=True, plan=plan, status="running")
        st.note(jid, "2단계 파일 수정", quiet=True)
        j = st.job(jid)
        assert len(j["notes"]) == 61, "50건 이상 기록이 보존되어야 함: %d" % len(j["notes"])
        pub = st.job_public(j)
        details, merged = st.job_step_details(j, pub["plan"])
        assert len(details) == 3
        assert len(details[0]["notes"]) == 40, "단계별 최대 40건: %d" % len(details[0]["notes"])
        assert details[0]["notes"][-1]["t"] == "1단계 기록 59"
        assert len(details[1]["notes"]) == 1
        assert details[1]["notes"][0]["t"] == "2단계 파일 수정"
        assert len(details[2]["notes"]) == 0
        assert len(merged) == 61
        print("  통과  일반 일 단계별 기록 매핑 및 50건 초과 보존")


def test_project_single_mission_with_review():
    with tempfile.TemporaryDirectory() as td:
        st = store_mod.Store(os.path.join(td, "plop.db"))
        eid = st.add_entry("큰 일", "app")
        pid = st.add_job(eid, "큰 일", "프로젝트 일", "작업실", [], kind="project")
        kplan = [
            {"t": "분석", "who": "Claude", "s": "d"},
            {"t": "구현", "who": "Claude", "s": "c"},
        ]
        mid = st.add_job(eid, "큰 일", "프로젝트 일", "작업실", kplan, kind="mission", parent=pid)
        st.update_job(mid, quiet=True, status="running")
        st.note(mid, "구현 중 핵심 수정", quiet=True)
        # 0단계 기록 직접 주입
        m_row = st.job(mid)
        m_notes = [{"at": 100.0, "t": "기존 구조 분석 완료", "step": 0}] + m_row["notes"]
        st.x("UPDATE jobs SET notes=? WHERE id=?", (json.dumps(m_notes, ensure_ascii=False), mid))

        rid = st.add_job(eid, "검토", "다른 AI 의 검토", "작업실", [], kind="review", parent=pid)
        st.update_job(rid, quiet=True, status="done", summary="문제가 없어 통과했어요")
        st.note(rid, "검토 기준 3건 확인", quiet=True)

        p = st.job(pid)
        pub = st.job_public(p)
        details, merged = st.job_step_details(p, pub["plan"])
        assert len(details) == 3, "미션 2단계 + 검토 1단계 = 3: %d" % len(details)
        assert details[0]["notes"][0]["t"] == "기존 구조 분석 완료"
        assert details[1]["notes"][0]["t"] == "구현 중 핵심 수정"
        assert details[2]["summary"] == "문제가 없어 통과했어요"
        assert details[2]["notes"][0]["t"] == "검토 기준 3건 확인"
        assert len(merged) == 3
        print("  통과  단일 미션 + 검토 프로젝트 단계별 상세 매핑")


def test_project_multi_missions():
    with tempfile.TemporaryDirectory() as td:
        st = store_mod.Store(os.path.join(td, "plop.db"))
        eid = st.add_entry("다중 미션", "app")
        pid = st.add_job(eid, "다중 미션", "큰 프로젝트", "작업실", [], kind="project")
        m1 = st.add_job(eid, "다중 미션", "서버 고치기", "작업실", [{"t": "API 추가", "s": "d"}],
                        body="서버 응답에 단계별 상세 정보를 붙입니다.", kind="mission", parent=pid)
        st.update_job(m1, quiet=True, status="done", summary="서버 API 추가 완료")
        st.note(m1, "server.py 수정", quiet=True)

        m2 = st.add_job(eid, "다중 미션", "화면 고치기", "작업실", [{"t": "웹", "s": "d"}, {"t": "앱", "s": "c"}],
                        body="웹과 앱에서 단계를 펼치게 만듭니다.", kind="mission", parent=pid)
        st.update_job(m2, quiet=True, status="failed", error="빌드 중 오류")
        st.note(m2, "RJobSheet 수정", quiet=True)

        p = st.job(pid)
        pub = st.job_public(p)
        details, merged = st.job_step_details(p, pub["plan"])
        assert len(details) == 2
        assert details[0]["summary"] == "서버 API 추가 완료"
        assert "서버 응답" in details[0]["body"]
        assert details[0]["substeps"][0]["t"] == "API 추가"
        assert details[0]["notes"][0]["t"] == "server.py 수정"
        assert details[1]["error"] == "빌드 중 오류"
        assert len(details[1]["substeps"]) == 2
        assert details[1]["notes"][0]["t"] == "RJobSheet 수정"
        assert len(merged) == 2
        print("  통과  다중 미션 프로젝트 요약·설명·오류·세부 단계·기록 매핑")


def test_markers_note_capture():
    with tempfile.TemporaryDirectory() as td:
        st = store_mod.Store(os.path.join(td, "plop.db"))
        eid = st.add_entry("마커 테스트", "app")
        plan = [{"t": "1단계", "s": "c"}, {"t": "2단계", "s": "w"}]
        jid = st.add_job(eid, "마커 테스트", "마커 테스트", "작업실", plan)
        w = object.__new__(worker_mod.Worker)
        w.store = st
        w._markers(jid, "[단계 2]\n\n웹과 네이티브의 단계 펼침 패널을 구현합니다.")
        j = st.job(jid)
        assert j["plan"][0]["s"] == "d" and j["plan"][1]["s"] == "c"
        assert len(j["notes"]) == 1
        assert j["notes"][0]["step"] == 1
        assert "단계 펼침 패널" in j["notes"][0]["t"]
        print("  통과  [단계 N] 마커 뒤 짧은 안내 문구 단계별 기록 저장")


if __name__ == "__main__":
    print("step_detail_test 시작")
    test_single_job_and_limit()
    test_project_single_mission_with_review()
    test_project_multi_missions()
    test_markers_note_capture()
    print("step_detail_test 모두 통과")
