"""답에 붙는 그림의 이름: 저장된 파일의 이름은 화면에 나가지 않고, 짧은 이름과 저장할 이름만 나간다."""
import json, os, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _tools import Check
import mediaout

check = Check(stop=False)
word = mediaout._pic_word
for got, want in [("eef3728fa91c0b2d44aa.jpg", ""), ("IMG_7043.png", ""), ("IMG7043.HEIC", ""), ("subject-1.jpg", ""), ("photo.jpg", ""), ("KakaoTalk_20251225_101010.jpg", ""),
                  ("플롭-914-고양이_우산.png", "고양이 우산"), ("판다 (2).jpg", "판다"), ("스크린샷 2025-12-25 오후 3.12.11.png", "스크린샷"), ("달빛온실", "달빛온실"),
                  ("달빛온실 산책하기 좋은 길과 코스 추천 : 어느 블로그", "달빛온실 산책하기 좋은 길과 코스 추천"), ("", ""), (None, "")]:
    check("이름 %r" % (got,), word(got) == want, word(got))

look = lambda p: (p, "file" if p.endswith(".hwp") else "image", "image/jpeg")
pics = lambda *caps: {"media_files": [{"path": "/x/%012x.jpg" % (n + 1), "name": "%012x.jpg" % (n + 1), "kind": "image", **({"caption": c} if c else {})} for n, c in enumerate(caps)]}
two = mediaout.public_items(7, pics("달빛온실", "별빛 전망대"), look)
check("서로 다르면 짧은 이름", [m["caption"] for m in two] == ["달빛온실", "별빛 전망대"] and [m["save"] for m in two] == ["달빛온실.jpg", "별빛 전망대.jpg"], two)
check("파일 이름은 안 나감", all("name" not in m for m in two) and "00000" not in json.dumps(two), two)
one = mediaout.public_items(7, pics("달빛온실"), look)
check("하나면 아래에 안 씀, 크게 본 화면에는 있음", "caption" not in one[0] and one[0]["title"] == "달빛온실" and one[0]["save"] == "달빛온실.jpg", one)
same = mediaout.public_items(7, pics("판다", "판다", ""), look)
check("같은 것 여럿은 번호로 저장", [m["save"] for m in same] == ["판다 1.jpg", "판다 2.jpg", "사진.jpg"] and not any("caption" in m for m in same), same)
check("저장할 이름에 못 쓰는 글자 없음", mediaout.pic_names([{"caption": "앞/뒤: 모습", "path": "a.jpeg"}])[0][2] == "앞 뒤 모습.jpg", mediaout.pic_names([{"caption": "앞/뒤: 모습", "path": "a.jpeg"}]))
doc = mediaout.public_items(7, {"media_files": [{"path": "/x/신청서.hwp", "name": "신청서.hwp", "kind": "file"}]}, look)
check("문서는 이름 그대로", doc[0]["name"] == "신청서.hwp" and "save" not in doc[0], doc)
found = mediaout.public_items(7, {"find": {"items": [{"kind": "image", "url": "/found/k", "name": "IMG_7043.png", "where": "다운로드"}]}}, look)
check("Mac 에서 찾은 사진은 있던 곳만", found == [{"kind": "image", "url": "/found/k", "save": "사진.png", "caption": "다운로드"}], found)


class S:
    def q(self, *a):
        return [{"extra": json.dumps(pics("달빛온실", "별빛 전망대"))}]


check("내려받는 이름도 같음", mediaout._save_name(S(), 7, 1, "/x/a.jpg") == "별빛 전망대.jpg")
with tempfile.TemporaryDirectory() as room:
    def pic(name, data):
        with open(os.path.join(room, name), "wb") as f:
            f.write(data)
        return mediaout.pic_ratio(f.name)

    n = lambda v, k: v.to_bytes(k, "big")
    frame = b"\xff\xc0" + n(17, 2) + b"\x08" + n(300, 2) + n(400, 2) + b"\x03" + bytes(9)
    exif = b"Exif\0\0MM\0*" + n(8, 4) + n(1, 2) + n(0x112, 2) + n(3, 2) + n(1, 4) + n(6, 2) + bytes(6)
    check("너비 나누기 높이", pic("a.png", b"\x89PNG\r\n\x1a\n" + bytes(8) + n(300, 4) + n(200, 4)) == 1.5 and pic("a.jpg", b"\xff\xd8" + frame) == 1.333)
    check("돌려서 보는 사진", pic("b.jpg", b"\xff\xd8\xff\xe1" + n(len(exif) + 2, 2) + exif + frame) == 0.75)
    check("모르면 없음", pic("c.webp", b"RIFF") is None and mediaout.pic_ratio("/없음") is None)
print("실패 %d" % len(check.bad))
sys.exit(bool(check.bad))
