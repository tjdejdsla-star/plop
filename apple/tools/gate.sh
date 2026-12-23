#!/bin/sh
# 짓는 일이 한꺼번에 몰려 Mac 이 버벅이지 않게, 한 번에 PLOP_GATE(기본 2)개만 돌린다.
# 쓰는 법: tools/gate.sh 명령 [인자…]
dir="${TMPDIR:-/tmp}/plop-gate"
mkdir -p "$dir"
while :; do
    n=1
    while [ "$n" -le "${PLOP_GATE:-2}" ]; do
        slot="$dir/$n"
        # 잡은 쪽이 이미 끝났으면 그 자리를 비운다
        if [ -f "$slot/pid" ] && ! kill -0 "$(cat "$slot/pid")" 2>/dev/null; then rm -rf "$slot"; fi
        if mkdir "$slot" 2>/dev/null; then
            echo $$ > "$slot/pid"
            trap 'rm -rf "$slot"' EXIT INT TERM
            nice -n 5 "$@"
            exit $?
        fi
        n=$((n + 1))
    done
    sleep 1
done
