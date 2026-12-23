# git·python3 … 를 부르면 이 파일이 돈다(같은 폴더의 이름만 다른 파일들이 부름). 왜 필요한지는 devkit.py 에 (runtime-1222).
# 그사이 개발자 도구가 깔렸으면 그대로 넘기고, 없으면 받기 창을 띄우지 않고 대신하거나 조용히 알린다.
name="${0##*/}"
if /usr/bin/xcode-select -p >/dev/null 2>&1; then exec "/usr/bin/$name" "$@"; fi
if [ "$name" = python3 ]; then
  plop="${0%/*}/../../../plop.app/Contents/MacOS/plop"
  [ -x "$plop" ] && exec "$plop" "$@"
fi
echo "$name: 이 Mac 에 Apple 개발자 도구가 없어요. 이 일에 꼭 필요하면 사용자에게 알리고, 좋다고 하면 xcode-select --install 로 받기 창을 띄워 주세요." >&2
exit 127
