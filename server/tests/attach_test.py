#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""사진·음성 첨부 저장(server.save_files) 확인. 임시 폴더에만 씀.  python3 tests/attach_test.py"""
import base64, os, sys, tempfile
os.environ.setdefault("PLOP_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server  # noqa: E402

work = tempfile.mkdtemp(prefix="plopatt")
png = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"0" * 64).decode()
out = server.save_files([{"type": "image/png", "data": png},
                         {"type": "audio/webm;codecs=opus", "data": base64.b64encode(b"webm").decode(), "transcript": "내일  회의 \n 3시"}], work)
assert out.startswith(server.ATT_MARK), out
assert "사진: " + work in out and "음성: " + work in out, out
assert "받아쓴 글: 내일 회의 3시" in out, out
saved = [p for p in out.split() if p.startswith(work)]
assert len(saved) == 2 and all(os.path.isfile(p) for p in saved), saved

for bad, code in (([{"type": "text/html", "data": png}], 415), ([{"type": "image/png", "data": "@@@"}], 400),
                  ([{"type": "image/png", "data": png}] * 11, 400)):
    try:
        server.save_files(bad, work)
        raise AssertionError("막아야 함: %s" % code)
    except server.Bad as e:
        assert e.code == code, (e.code, code)

assert server.save_files(None, work) == ""

# 대화에 보낸 사진은 화면에 다시 보이게 /att/날짜/파일이름 으로 내준다 (플롭-72)
import store  # noqa: E402
pics = store.talk_pics("이거 봐" + out)
assert len(pics) == 1 and pics[0] == "/".join(saved[0].split(os.sep)[-2:]), pics
assert store.talk_pics("그냥 글") == [] and store.talk_pics("- 사진: /etc/passwd") == []
st = store.Store(os.path.join(work, "t.db"))
tid = st.add_talk("me", "이거 봐" + out)
row = [t for t in st.talk_list() if t["id"] == tid][0]
assert row["text"] == "이거 봐" and row["pics"] == ["/att/" + pics[0]], row
tid2 = st.add_talk("me", "글만")
assert "pics" not in [t for t in st.talk_list() if t["id"] == tid2][0]
assert server.ROUTES and [r for r in server.ROUTES if r[2] == server.H.r_att]
# 플롭-190: 대화에 붙인 문서(웹·앱 "파일에서 고르기")도 저장 경로는 숨기고 "파일 첨부" 한 줄로
doc = server.save_files([{"type": "application/octet-stream", "name": "안내.txt", "data": base64.b64encode("내일 3시".encode()).decode()}], work)
assert "- 문서: " + work in doc, doc
tid3 = st.add_talk("me", "이거 요약해 줘" + doc)
row3 = [t for t in st.talk_list() if t["id"] == tid3][0]
assert row3["text"] == "이거 요약해 줘" and row3["att"] == "파일 첨부", row3
# 저장된 사진 열이 없던 대화도 그 말에 붙은 자료만 되찾는다.
st.x("UPDATE talk SET pics=NULL WHERE id=?", (tid,))
restored = next(t for t in st.talk_list() if t["id"] == tid)
assert restored["pics"] == row["pics"] and "_att_raw" not in str(restored)
st.x("UPDATE talk SET extra=NULL, text=? WHERE id=?", ("옛 대화" + out, tid))
restored = next(t for t in st.talk_list() if t["id"] == tid)
assert restored["pics"] == row["pics"] and restored["text"] == "옛 대화"
assert work not in str(restored)

# 영상은 재생 파일과 장면을 함께 보관한다. 잘못된 영상은 기존처럼 거절한다.
import config, io, re
config.work_dir = lambda: work
server.worker_mod.WORK_DIR = work
pat = next(p for p, method, fn in server.ROUTES if fn == server.H.r_att)
for bad in ("../secret.jpg", "123456-1-영상기록.md", "123456-1-frame-9.jpg", "123456-1.txt"):
    assert not re.fullmatch(pat, "/att/2026-12-15/" + bad)
mov = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sample.mov")
if os.path.isfile(mov) and os.path.isfile("/usr/bin/swift"):
    with open(mov, "rb") as fh:
        vid = server.save_files([{"type": "video/quicktime", "data": base64.b64encode(fh.read()).decode()}], work)
    assert "- 영상 기록 " + work in vid and "장면 4장" in vid, vid
    rec = vid.split("기록 ", 1)[1].split()[0]
    assert os.path.isfile(rec) and "재생 파일" in open(rec, encoding="utf-8").read()
    folder = os.path.dirname(rec)
    assert os.path.isfile(rec.replace("-영상기록.md", ".mov"))
    tid4 = st.add_talk("me", "이 영상 뭐야" + vid)
    message = st.talk_list()[-1]
    video = message["videos"][0]
    assert message["att"] == "영상 첨부" and len(video["frames"]) == 4
    assert work not in str(message) and video["url"].endswith(".mov")
    handler = object.__new__(server.H)
    handler.headers = {"Range": "bytes=2-11"}
    headers = {}
    handler.send_response = lambda code: headers.update(status=code)
    handler.send_header = headers.__setitem__
    handler.end_headers = lambda: None
    handler.wfile = io.BytesIO()
    handler.r_att({}, *re.fullmatch(pat, video["url"]).groups())
    assert headers["status"] == 206 and headers["Content-Type"] == "video/quicktime"
    assert handler.wfile.getvalue() == open(mov, "rb").read()[2:12]
    handler.headers, handler.wfile = {}, io.BytesIO()
    handler.r_att({}, *re.fullmatch(pat, video["frames"][0]).groups())
    assert headers["status"] == 200 and handler.wfile.getvalue().startswith(b"\xff\xd8")
    old_rec = os.path.join(folder, "000000-43-2-영상기록.md")
    os.link(rec.replace("-영상기록.md", "-장면-2.jpg"), old_rec.replace("-영상기록.md", "-장면-2.jpg"))
    old = server.ATT_MARK + "- 영상 (원본은 받은 즉시 지움): 기록 " + old_rec
    st.add_talk("me", old)
    legacy = st.talk_list()[-1]["videos"][0]
    assert legacy["url"] is None and legacy["frames"][0].endswith("/000000-43-2-frame-2.jpg")
else:
    print("영상 시험 건너뜀 (sample.mov 또는 swift 없음)")
before = sorted(os.listdir(os.path.dirname(rec))) if os.path.isfile(mov) else None
try:
    server.save_files([{"type": "video/mp4", "data": base64.b64encode(b"not a video").decode()}], work)
    raise AssertionError("열 수 없는 영상은 막아야 함")
except server.Bad as e:
    assert e.code == 415, e.code
if before is not None:
    assert sorted(os.listdir(os.path.dirname(rec))) == before, "실패한 영상이 남음"
print("첨부 시험 통과")
