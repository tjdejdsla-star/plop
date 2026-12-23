"""대화 답장과 끝난 일에서 같은 전달 목록을 보존하는지 확인한다."""
import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

with tempfile.TemporaryDirectory() as tmp:
    os.environ.update(PLOP_DATA=tmp + "/state", PLOP_WORK_DIR=tmp)
    import mediaout
    import readable
    import roundlog
    from server import H

    folder = Path(tmp, "_AI작업실", "drafts")
    folder.mkdir(parents=True)
    paths = [folder / name for name in ("기록.hwp", "도안.pdf", "재료.xlsx", "기록.hwpx")]
    for path in paths:
        path.write_bytes(b"attachment transport fixture")
    tags = "\n".join("보여 줄 것: %s | 모임 자료" % path for path in paths)
    clean, files = mediaout.extract("보냈어요.\n" + tags, H._media_file)
    assert clean == "보냈어요." and [f["name"] for f in files] == [p.name for p in paths]
    print("통과  요청한 네 파일을 답장에 순서대로 연결")
    rep = readable.extra(tags)
    show, _ = readable.show_for({"id": 9}, rep, H)
    assert roundlog._card_show(show) == show and len(show) == 4
    print("통과  완료된 일의 대화 카드에 네 파일 표시")
    job = {"report": json.dumps(rep), "status": "done", "path": str(paths[0])}
    completed = mediaout.completed_files([job, job], [], H._media_file)
    assert [f["path"] for f in completed] == [str(p.resolve()) for p in paths]
    assert not mediaout.completed_files([dict(job, status="failed")], [], H._media_file)
    print("통과  성공한 일의 결과만 중복 없이 기존 말풍선에 연결")
    public = mediaout.public_items(7, {"media_files": completed}, H._media_file)
    assert [f["url"] for f in public] == ["/talk/7/media/%d" % i for i in range(4)]
    assert tmp not in json.dumps(public)
    print("통과  각 파일 주소에 내부 경로 숨김")
    for path in (folder / "빈.hwp", folder / "secret" / "자료.xlsx", Path(tmp, "state", "자료.docx")):
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(b"" if path.name == "빈.hwp" else b"private")
        assert not H._media_file(str(path))
    print("통과  빈 파일과 비밀 자료 제외")
    from types import SimpleNamespace
    import server, store, talkroute
    server.STORE = st = store.Store(str(Path(tmp, "qa.db")))
    worker = SimpleNamespace(capture=lambda *args: None, _choose=lambda *args: None)
    talkroute.install(st, worker, [], server.Bad)
    mediaout.install(server)
    entry = st.add_entry("자료 요청", "hub")
    jid = st.add_job(entry, "자료 만들기", "자료 만들기", "작업실", [], status="running")
    tid = worker.route_trace([{"id": jid, "title": "자료 만들기"}])
    st.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps(rep), jid))
    st.finish_job(jid, "자료를 준비했어요.", str(paths[0]), "완료")
    st.changed()
    reply = next(item for item in st.talk_list() if item["id"] == tid)
    assert [f["name"] for f in reply["media"]] == [p.name for p in paths]
    assert str(folder) not in json.dumps(reply, ensure_ascii=False)
    print("통과  실제 완료 알림 뒤 처음 맡긴 대화에서 원본 네 개 수신")
print("총 6개 통과")
