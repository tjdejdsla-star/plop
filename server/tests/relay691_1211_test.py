"""중계 켜기·끄기 시험(691). 진짜 중계에 붙지 않는다(시작 안 한 Link). python3 tests/relay691_1211_test.py"""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = tempfile.mkdtemp(prefix="relay691-")
os.environ["PLOP_DATA"] = T
sys.path.insert(0, HERE)
import config  # noqa
import link  # noqa
OK, BAD = 0, []
def check(n, c, i=""):
    global OK
    if c: OK += 1
    else: BAD.append(n); print("실패:", n, i)
saved = {}
config.get = lambda: {"link": dict(saved.get("link") or {"relay": "https://relay.example"})}
config.save = lambda patch: saved.update(patch)
lk = link.Link(T, lambda: 8787, "t", conf={"relay": "https://relay.example"})
check("기본 켬", lk.status()["relay_on"] is True and "Wi-Fi" in lk.status()["relay_say"])
st = lk.set_relay(False)
check("끄기", st["relay_on"] is False and lk.relay_stop.is_set() and st["relay_error"] == "off")
check("설정에 남음(주소 그대로)", saved["link"] == {"relay": "https://relay.example", "relay_on": False}, saved)
st = lk.set_relay(True)
check("켜기", st["relay_on"] is True and not lk.relay_stop.is_set() and lk.relay_thread is None, (st, lk.relay_thread))
check("시작 안 한 plop 은 중계에 안 붙음", lk.relay_thread is None)
lk2 = link.Link(T, lambda: 8787, "t", conf={"relay": "https://relay.example", "relay_on": False})
lk2.copy_of = None
lk2.conf["lan"] = False
lk2.start()
check("꺼진 설정이면 start 해도 안 붙음", lk2.relay_thread is None and lk2.relay_error == "off")
lk2.shutdown()
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
