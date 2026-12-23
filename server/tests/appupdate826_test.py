"""플롭-826 (12-17): plop 아이폰 앱 자동 넣기가 '넣지 못했어요'를 되풀이한 일.
1) 열쇠가 키 보관소로 옮겨져 data/shortcut.key 가 없으면, plop 서버가 보관소 값을 임시 폴더로 넘기고(PLOP_DATA) 끝나면 치운다.
2) 앱 원본 판이 이미 들어간 판보다 낮으면 넣지 않고, 그 까닭을 짧게 알린다(옛 0.6.2 원본이 2.0.1 맥 앱을 덮은 일).
3) 실패 알림은 실제 까닭을 짧게: 열쇠 없음·Apple 거절을 '고친 코드에 맞지 않는 곳'으로 적지 않는다.
4) 넣은 뒤 알림에 실제 판 번호가 남는다.
가짜 앱 폴더·가짜 설치 파일·가짜 키 보관소로 돌린다(진짜 아이폰·맥·열쇠고리는 건드리지 않음)."""
import os, plistlib, stat, sys, tempfile
_BOX = tempfile.TemporaryDirectory()   # 진짜 data/keybox.json·열쇠고리를 건드리지 않게 import 전에 자리를 돌린다
os.environ["PLOP_DATA"] = os.path.join(_BOX.name, "plopdata")
os.environ["PLOP_KEYBOX_STORE"] = os.path.join(_BOX.name, "box")
os.makedirs(os.environ["PLOP_DATA"])
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from store import Store
import appupdate
appupdate.QUIET = 0

# 3. 08:52 실제 기록과 같은 글 → 짧은 실제 까닭, 코드 탓 아님
KEY_TXT = ("plop 아이폰 앱 설치  2026-12-17 08:52\n\n열쇠 파일이 없어요: /x/plop/data/shortcut.key\n"
           "plop 열쇠를 넣지 못했어요. plop 폴더(../plop/data)에 열쇠 파일이 있는지 봐 주세요.\n\n"
           "여기서 멈췄어요. 위 안내대로 한 뒤 이 파일을 다시 두 번 눌러 주세요.\n")
TF_TXT = ("plop TestFlight 올리기  2026-12-17 08:52  빌드 202612170852\n올리기가 안 됐어요. build/tf/export.log\n"
          "error: exportArchive Invalid Pre-Release Train. The train version '0.6.2' is closed for new build submissions. n/a\n"
          "error: exportArchive This bundle does not support one or more of the devices supported by the previous app version. x\n"
          "error: exportArchive This bundle is invalid. The value for key CFBundleShortVersionString [0.6.2] in the Info.plist file "
          "must contain a higher version than that of the previously approved version [2.0].\n")
k, tf = appupdate.reason(KEY_TXT), appupdate.reason(TF_TXT)
assert k == "plop 열쇠를 찾지 못했어요.", k
assert tf == "판 번호(0.6.2)가 이미 올린 판보다 낮아 Apple 이 받지 않았어요. 이전 판과 지원 기기가 달라 Apple 이 받지 않았어요.", tf
both = "바로 넣기: %s\nTestFlight: %s" % (k, tf)
assert "고친 코드" not in appupdate.plain(both) and not appupdate.code_error(both), appupdate.plain(both)
other = appupdate.reason("plop TestFlight 올리기\n올리기가 안 됐어요. build/tf/export.log\nerror: exportArchive No signing certificate found.\n")
assert other.startswith("Apple 이 받지 않았어요: No signing") and not appupdate.code_error("TestFlight: " + other), other
# 진짜 컴파일 오류는 예전처럼 코드 탓
assert appupdate.code_error(appupdate.reason("앱을 만들다 멈췄어요. 이유:\n  - type 'MacActions' has no member 'find'\n"))


def msgs(s):
    return [r for r in s.q("SELECT * FROM msgs WHERE agent='update' AND dir='in' ORDER BY id")]


with tempfile.TemporaryDirectory() as d:
    s = Store(os.path.join(d, "data", "plop.db"))
    app = os.path.join(d, "app"); os.makedirs(app)
    pbx = os.path.join(d, "project.pbxproj")
    plist = os.path.join(d, "Info.plist")
    res = os.path.join(d, "result.txt")

    def src(v):
        with open(pbx, "w") as f:
            f.write("MARKETING_VERSION = %s;\nMARKETING_VERSION = %s;\n" % (v, v))

    def installed(v, b):
        with open(plist, "wb") as f:
            plistlib.dump({"CFBundleShortVersionString": v, "CFBundleVersion": b}, f)

    ok_sh = os.path.join(d, "ok.sh")
    with open(ok_sh, "w") as f:
        f.write('echo "넣었어요: /Applications/plop.app" > "%s"\n' % res)
    T = [{"key": "m", "name": "가짜 맥 앱", "dirs": [app], "cmd": ["/bin/bash", ok_sh], "result": res, "ok": "넣었어요: ",
          "ver_src": pbx, "ver_app": [plist], "ver_group": "plop", "ver_show": True}]
    up = appupdate.Updater(s, None, targets=T, wait=600)

    # 2. 원본 0.6.2, 이 Mac 의 앱 2.0.1 → 넣지 않고 까닭, '다시 해 보기' 없이 원본이 맞춰지면 저절로
    src("0.6.2"); installed("2.0.1", "202612151954")
    up.busy = "m"; up._run("m")
    m = msgs(s)[-1]
    assert "앱 원본 판(0.6.2)이 이미 들어간 판(2.0.1)보다 낮아 넣지 않았어요." in m["text"] and "원본이 최신 판으로 맞춰지면 저절로 넣어요." in m["text"], m["text"]
    assert "고친 코드" not in m["text"] and "다시 해 보기" not in (m["options"] or ""), m
    assert not os.path.exists(res), "옛 원본으로는 설치 파일을 돌리지 않음"
    assert any(x["when"] == "fixed" and "m" in x["keys"] for x in up.st()["later"])

    # 4. 원본이 2.0.1 로 맞춰짐 → 넣고, 알림에 실제로 들어간 판 번호가 남고, 넣은 판을 기억한다
    src("2.0.1"); installed("2.0.1", "202612170941")
    up.busy = "m"; up._run("m")
    m = msgs(s)[-1]
    assert "새 판을 넣었어요" in m["text"] or "가짜 맥 앱" in m["text"], m["text"]
    assert "[2.0.1 · 202612170941]" in m["text"], m["text"]
    assert up.st()["ver_top"]["plop"] == "2.0.1"
    # 이 Mac 의 앱이 낮아도(지워졌거나 옛 판) plop 이 넣은 판보다 낮은 원본은 막는다
    src("0.6.2"); installed("0.6.2", "1")
    assert up._too_old(T[0]).startswith("앱 원본 판(0.6.2)이 이미 들어간 판(2.0.1)"), up._too_old(T[0])

    # 1. 열쇠: data/shortcut.key 가 없고 보관소에 있으면 임시 폴더로 넘기고, 끝나면 치운다
    data = appupdate.config.DATA
    assert data.startswith(_BOX.name)
    with open(os.path.join(data, "access-token.txt"), "w") as f:
        f.write("cf-access-client-id: a\ncf-access-client-secret: b\n")
    import keybox
    assert appupdate.key_dir(data) is None, "보관소에 없으면 넘기지 않음"
    keybox.put("shortcut.key", "TEST-KEY-VALUE")
    kd = appupdate.key_dir(data)
    assert kd and os.path.dirname(kd) == os.path.join(data, "run")
    assert stat.S_IMODE(os.stat(kd).st_mode) == 0o700 and stat.S_IMODE(os.stat(os.path.join(kd, "shortcut.key")).st_mode) == 0o600
    assert open(os.path.join(kd, "shortcut.key")).read() == "TEST-KEY-VALUE"
    assert os.path.islink(os.path.join(kd, "access-token.txt")), "다른 열쇠는 복사하지 않고 원래 파일을 가리킴"
    appupdate.drop_keys(kd)
    assert not os.path.exists(kd), "넣기가 끝나면 임시 열쇠 폴더를 치움"
    # 옛 평문 파일이 있으면 그것을 그대로 쓴다
    with open(os.path.join(data, "shortcut.key"), "w") as f:
        f.write("x")
    assert appupdate.key_dir(data) is None
    os.replace(os.path.join(data, "shortcut.key"), os.path.join(d, "moved.key"))

    # _run 이 설치 파일에 PLOP_DATA 로 넘기고 끝나면 치운다(설치 파일은 열쇠 값이 아니라 있는지만 적음)
    if True:
        kres = os.path.join(d, "k.txt")
        k_sh = os.path.join(d, "k.sh")
        with open(k_sh, "w") as f:
            f.write('if [ -f "$PLOP_DATA/shortcut.key" ] && [ -f "$PLOP_DATA/access-token.txt" ]; then echo "4/4 아이폰에 넣었어요 $PLOP_DATA" > "%s"; '
                    'else echo "plop 열쇠를 넣지 못했어요." > "%s"; fi\n' % (kres, kres))
        up2 = appupdate.Updater(s, None, targets=[{"key": "p", "name": "가짜 아이폰 앱", "phone": True, "dirs": [app],
                                                    "cmd": ["/bin/bash", k_sh], "result": kres, "ok": "4/4 아이폰에 넣었어요", "plop_keys": True}])
        up2.busy = "p"; up2._run("p")
        text = open(kres).read()
        assert "4/4 아이폰에 넣었어요" in text, text
        used = text.split()[-1]
        assert not os.path.exists(used), "넣은 뒤 임시 열쇠 폴더가 남지 않음"
        assert "TEST-KEY-VALUE" not in "".join(r["text"] for r in msgs(s)), "열쇠 값이 알림에 나오지 않음"

_BOX.cleanup()
print("appupdate826_test ok")
