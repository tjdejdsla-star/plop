#!/bin/sh
# 연습용 plop. 지어낸 자료와 가짜 AI 로 도는 진짜 본체를 이 자리만의 빈 폴더에 켠다. 지금 쓰는 plop 과는 만나지 않는다.
#   tools/demo.sh start [인자…]   켜고 문 번호를 말한다. 이미 켜져 있으면 끄고 새로. 인자는 windows/core/examples/README.md
#   tools/demo.sh stop            끄고 자료를 지운다
#   tools/demo.sh port            켜져 있으면 문 번호
# 보기: tools/demo.sh start --speed 0 --clock "2026-10-15 14:20"
# PLOP_DEMO 에 미리 지은 것의 자리를 주면 새로 짓지 않는다. NAME=둘째 로 하나 더 켤 수 있다.
cd "$(dirname "$0")/.." || exit 1
here="$PWD/build/demo-${NAME:-main}"

running() { [ -f "$here/pid" ] && kill -0 "$(cat "$here/pid")" 2>/dev/null; }
stop() {
    running && kill "$(cat "$here/pid")" 2>/dev/null
    while running; do sleep 0.1; done
    rm -rf "$here"
}
free() { # 비어 있는 문 하나. 8787 은 진짜 plop 의 것이라 고르지 않는다
    python3 -c '
import socket
for port in range(8900, 9000):
    with socket.socket() as s:
        if s.connect_ex(("127.0.0.1", port)):
            print(port)
            break'
}

case "$1" in
start)
    shift
    stop
    demo="${PLOP_DEMO:-${CARGO_TARGET_DIR:-../windows/target}/debug/examples/demo}"
    if [ -z "$PLOP_DEMO" ]; then
        cargo build --quiet --manifest-path ../windows/Cargo.toml -p plop-core --example demo --features practice || exit 1
    fi
    mkdir -p "$here"
    port=$(free)
    "$demo" "$here/data" "$port" "$@" > "$here/log" 2>&1 &
    echo $! > "$here/pid"
    echo "$port" > "$here/port"
    tries=0
    until curl -s -o /dev/null "http://127.0.0.1:$port/state"; do
        tries=$((tries + 1))
        if [ $tries -gt 100 ] || ! running; then
            tail -20 "$here/log"
            exit 1
        fi
        sleep 0.1
    done
    echo "$port"
    ;;
stop) stop ;;
port) running && cat "$here/port" ;;
*) sed -n '2,8p' "$0" ;;
esac
