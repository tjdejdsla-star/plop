#!/bin/sh
# 무거운 일이 한꺼번에 몰려 Mac 이 버벅이지 않게 줄을 세운다. 먼저 온 차례대로 자리를 잡고 명령을 돌리며, 잡은 자리의 번호를 SLOT 으로 알려 준다.
# 쓰는 법: tools/gate.sh 명령 [인자…]
#   PLOP_GATE=1    한 번에 몇 개까지(기본 1: 사람이 쓰고 있는 Mac 이다)
#   GATE=sim       줄의 이름. 짓기(build)와 시뮬레이터(sim)는 따로 선다
dir="${TMPDIR:-/tmp}/plop-gate-${GATE:-build}"
mkdir -p "$dir/line"
ticket="$dir/line/$(date +%s).$$"
: > "$ticket"
slot=
trap 'rm -f "$ticket"; [ -n "$slot" ] && rm -rf "$slot"' EXIT
trap 'exit 130' INT TERM
while :; do
    # 맨 앞에 선 것이 나인가. 기다리다 죽은 것은 줄에서 뺀다
    first=
    for one in "$dir"/line/*; do
        if kill -0 "${one##*.}" 2>/dev/null; then first=${first:-$one}; else rm -f "$one"; fi
    done
    n=1
    while [ "$first" = "$ticket" ] && [ "$n" -le "${PLOP_GATE:-1}" ]; do
        try="$dir/$n"
        # 잡은 쪽이 이미 끝났으면 그 자리를 비운다
        if [ -f "$try/pid" ] && ! kill -0 "$(cat "$try/pid")" 2>/dev/null; then rm -rf "$try"; fi
        if mkdir "$try" 2>/dev/null; then
            slot=$try
            echo $$ > "$slot/pid"
            rm -f "$ticket"
            SLOT=$n nice -n 15 "$@"
            exit $?
        fi
        n=$((n + 1))
    done
    sleep 1
done
