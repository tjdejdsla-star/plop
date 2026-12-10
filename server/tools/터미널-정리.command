#!/bin/zsh
# 아무것도 돌고 있지 않은 터미널 창만 닫는다. 무언가 돌고 있는 창은 그대로 둔다.
# 늘 켜 둔 플롭 서버와 바깥 접속은 터미널 창과 상관없이 따로 돌므로 영향이 없다.
LOG="$HOME/plop/작업실/notes/터미널-정리-기록.txt"
ME=$(tty)
{
echo "== $(date '+%Y-%m-%d %H:%M:%S') 터미널 정리"
osascript <<OSA
tell application "Terminal"
  set closedN to 0
  set keptList to ""
  set ids to {}
  repeat with w in (every window)
    set isBusy to false
    set isMe to false
    set okWin to true
    try
      repeat with t in (every tab of w)
        if busy of t then set isBusy to true
        if (tty of t) is "$ME" then set isMe to true
      end repeat
    on error
      set okWin to false
    end try
    if (not okWin) or isMe then
    else if isBusy then
      set keptList to keptList & (tty of selected tab of w) & " "
    else
      set end of ids to (id of w)
    end if
  end repeat
  repeat with i in ids
    try
      close (every window whose id is i) saving no
      set closedN to closedN + 1
    end try
  end repeat
  return "닫은 창 " & closedN & "개, 남긴 창(무언가 돌고 있음): " & keptList
end tell
OSA
echo "남긴 창에서 돌고 있는 것:"
ps -axo tty,etime,command | awk '$1 ~ /ttys/ && $3 !~ /^(login|-zsh|ps|awk|cut)$/' | cut -c1-110
} >> "$LOG" 2>&1
tail -20 "$LOG"
nohup sh -c "sleep 2; osascript -e 'tell application \"Terminal\" to close (every window whose tty of selected tab is \"$ME\") saving no'" >/dev/null 2>&1 &
exit 0
