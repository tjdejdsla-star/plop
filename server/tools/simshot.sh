#!/bin/bash
# b6-1211(1010) iOS 시뮬레이터를 창 없이 쓰기. Simulator.app 은 열지 않는다(simctl boot 만).
#   simshot.sh boot [기기 이름|UDID]   → UDID 한 줄. 꺼져 있던 것을 켰으면 $PLOP_SIM_LOG 에 적어 일이 끝날 때 plop 이 끈다
#   simshot.sh install <UDID> <앱.app>
#   simshot.sh launch <UDID> <번들 ID>
#   simshot.sh shot <UDID> <저장할.png>
#   simshot.sh off <UDID>              → 이 일이 켠 기기만 끈다
# 새 기기 만들기(simctl create)는 하지 않는다. 이름을 안 주면 iPhone 중 이미 켜진 것, 없으면 꺼진 것 하나.
set -u
X="${PLOP_XCRUN:-/usr/bin/xcrun}"
LOG="${PLOP_SIM_LOG:-}"
say() { echo "$*" >&2; }
# 가상 아이폰에 닿지 못한다. 까닭을 찾아 헤매지 않게 다시 부르는 법을 말한다
if [ -n "${1:-}" ] && [ -n "${CODEX_SANDBOX:-}" ]; then
  say "Codex 의 샌드박스 안에서는 가상 아이폰을 쓸 수 없어요. 같은 명령을 sandbox_permissions \"require_escalated\" 로 다시 부르세요. 이 도구를 또 부를 때도 처음부터 그렇게 부르면 돼요."; exit 3
fi
case "${1:-}" in
  boot)
    want="${2:-}"
    pick=$("$X" simctl list devices available -j | WANT="$want" /usr/bin/python3 -c '
import json, os, sys
w = os.environ["WANT"]
devs = [d for rt, ds in json.load(sys.stdin).get("devices", {}).items() if "iOS" in rt for d in ds]
if w:
    devs = [d for d in devs if w in (d.get("name"), d.get("udid"))]
else:
    devs = [d for d in devs if d.get("name", "").startswith("iPhone")]
devs.sort(key=lambda d: d.get("state") != "Booted")
if devs:
    print(devs[0]["udid"], devs[0].get("state"))')
    [ -n "$pick" ] || { say "쓸 수 있는 iOS 시뮬레이터가 없어요${want:+: $want}"; exit 1; }
    udid=${pick%% *}; state=${pick#* }
    if [ "$state" != "Booted" ]; then
      "$X" simctl boot "$udid" || exit 1
      [ -n "$LOG" ] && echo "$udid" >> "$LOG"
      "$X" simctl bootstatus "$udid" -b >/dev/null 2>&1 || true
    fi
    echo "$udid" ;;
  install) "$X" simctl install "${2:?UDID}" "${3:?앱.app}" ;;
  launch) "$X" simctl launch --terminate-running-process "${2:?UDID}" "${3:?번들 ID}" ;;
  shot) "$X" simctl io "${2:?UDID}" screenshot "${3:?저장할.png}" >/dev/null && echo "${3}" ;;
  off)
    u="${2:?UDID}"
    if [ -n "$LOG" ] && grep -qx "$u" "$LOG" 2>/dev/null; then "$X" simctl shutdown "$u"; echo "껐어요: $u"
    else say "이 일이 켠 기기가 아니라 그대로 둬요: $u"; fi ;;
  *) sed -n '2,8p' "$0"; exit 2 ;;
esac
