#!/bin/sh
# 짓기를 지켜본다. Xcode 가 다 지어 놓고도 끝나지 않을 때가 있어, 그러면 뒤에 선 짓기가 모두 멈춘다.
# 1분 반 동안 아무 일도 하지 않으면 끝내고 75 로 알린다. 쓰는 법: tools/watch.sh 명령 [인자…]
"$@" &
pid=$!
trap 'kill $pid 2>/dev/null; wait $pid; exit 130' INT TERM

# 이 명령과 그 아래 딸린 것의 수, 쓴 시간(초)
used() {
    ps -Ao pid=,ppid=,time= | awk -v top="$pid" '
        { mom[$1] = $2; time[$1] = $3 }
        END {
            for (p in mom) for (q = p; q > 1; q = mom[q]) if (q == top) { n++; split(time[p], t, /[:.]/); s += t[1] * 60 + t[2] + t[3] / 100; break }
            printf "%d %.2f\n", n, s
        }'
}

still=0
was=$(used)
while kill -0 $pid 2>/dev/null; do
    sleep 5
    now=$(used)
    if echo "$was $now" | awk '{ exit !($1 == $3 && $4 - $2 < 1) }'; then still=$((still + 1)); else still=0 was=$now; fi
    if [ $still -ge 18 ]; then
        echo "짓기가 멎어서 끝냄: $*" >&2
        kill $pid
        wait $pid
        exit 75
    fi
done
wait $pid
