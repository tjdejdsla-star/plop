#!/bin/sh
# 무거운 일이 한꺼번에 몰려 Mac 이 버벅이지 않게 줄을 세운다. 자리가 나면 명령을 돌리고, 잡은 자리의 번호를 SLOT 으로 알려 준다.
# 쓰는 법: tools/gate.sh 명령 [인자…]
#   PLOP_GATE=1    한 번에 몇 개까지(기본 1: 사람이 쓰고 있는 Mac 이다)
#   GATE=sim       줄의 이름. 짓기(build)와 시뮬레이터(sim)는 따로 선다
dir="${TMPDIR:-/tmp}/plop-gate-${GATE:-build}"
mkdir -p "$dir"
while :; do
    n=1
    while [ "$n" -le "${PLOP_GATE:-1}" ]; do
        slot="$dir/$n"
        # 잡은 쪽이 이미 끝났으면 그 자리를 비운다
        if [ -f "$slot/pid" ] && ! kill -0 "$(cat "$slot/pid")" 2>/dev/null; then rm -rf "$slot"; fi
        if mkdir "$slot" 2>/dev/null; then
            echo $$ > "$slot/pid"
            trap 'rm -rf "$slot"' EXIT INT TERM
            SLOT=$n nice -n 15 "$@"
            exit $?
        fi
        n=$((n + 1))
    done
    sleep 1
done
