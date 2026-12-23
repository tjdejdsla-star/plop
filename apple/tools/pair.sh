#!/bin/sh
# 시뮬레이터의 앱을 연습용 plop 과 정말로 짝짓는다. 진짜 plop, 진짜 중계, 진짜 폰과는 만나지 않는다.
# 연습용 plop 은 이 Mac 안(127.0.0.1)에서만 문을 열고 중계에는 붙지 않는다. 그래서 "같은 Wi-Fi" 길로만 이어진다.
#   tools/pair.sh open            켜져 있는 연습용 plop(tools/demo.sh)이 짝지을 문을 연다
#   tools/pair.sh relay           이 Mac 안에서만 도는 시험용 중계를 켜고(끄려면 Ctrl-C) 연습용 plop 을 거기에 붙인다. open 다음에
#   tools/pair.sh ticket          새 QR 의 주소를 말한다. 10분 동안 한 번 쓴다
#   tools/pair.sh phones          이어 둔 폰들
#   tools/pair.sh forget <번호>   컴퓨터에서 그 폰을 끊는다
# 보기: PLOP_LINK_RELAY=http://127.0.0.1:1 tools/demo.sh start --speed 0 && tools/pair.sh open
#       SIGN=YES tools/build.sh phone          열쇠고리를 쓰므로 서명해서 짓는다
#       APP="build/dd/…/plop phone.app" EXTRA="-link YES -join YES -ticket $(tools/pair.sh ticket)" WAIT=12 tools/shot.sh phone home
cd "$(dirname "$0")/.." || exit 1
port=$(tools/demo.sh port)
[ -z "$port" ] && { echo "연습용 plop 이 꺼져 있어요: tools/demo.sh start" >&2; exit 1; }
door=${DOOR:-47931}
here="build/demo-${NAME:-main}/data/data"

ask() { # 주소 [보낼것]
    curl -s -m 10 ${2:+-X POST -H "content-type: application/json" -d "$2"} "http://127.0.0.1:$port/internal/link$1"
}

case "$1" in
open)
    python3 - "$here/config.json" "$door" <<'PY'
import json, os, sys
path, door = sys.argv[1], int(sys.argv[2])
kept = json.load(open(path)) if os.path.exists(path) else {}
kept["link"] = {"relay_on": False, "relay": "http://127.0.0.1:1", "lan": True, "lan_port": door, "lan_bind": "127.0.0.1", "bonjour": False, "name": "연습용 Mac"}
json.dump(kept, open(path, "w"), ensure_ascii=False)
PY
    ;;
relay)
    exec python3 -B - "$here/config.json" "${RELAY:-8871}" <<'PY'
import base64, hashlib, json, sys, threading, types
# 시험용 중계는 잠그는 모듈에서 글자로 바꾸는 것과 방 이름만 쓴다. 꾸러미가 없는 Mac 에서도 돌게 그것만 내준다
less = types.ModuleType("linkcrypto")
less.b64u = lambda raw: base64.urlsafe_b64encode(raw).decode().rstrip("=")
less.unb64u = lambda text: base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))
less.room_of = lambda key: base64.b32encode(hashlib.sha256(b"plop-room/1" + key).digest()).decode().lower()[:26]
sys.modules["linkcrypto"] = less
sys.path[:0] = ["../link/tests", "../server"]
from fake_relay import FakeRelay
path, port = sys.argv[1], int(sys.argv[2])
FakeRelay(port).start()
kept = json.load(open(path))
kept["link"].update(relay_on=True, relay=f"http://127.0.0.1:{port}")
json.dump(kept, open(path, "w"), ensure_ascii=False)
print("중계", port, flush=True)
threading.Event().wait()
PY
    ;;
ticket)
    ask /pair '{}' | python3 -c '
import json, re, sys
print(re.sub(r"&l=[^&]*|$", "&l=127.0.0.1%3A'"$door"'", json.load(sys.stdin)["pairing"]["qr"], count=1))'
    ;;
phones) ask "" | python3 -c '
import json, sys
for one in json.load(sys.stdin)["devices"]: print(one["id"], one.get("name"), one.get("via"), "알림" if one.get("push") else "")' ;;
forget) ask /forget "{\"id\":\"$2\"}" && echo ;;
*) sed -n '2,13p' "$0" ;;
esac
