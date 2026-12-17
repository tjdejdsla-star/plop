#!/bin/zsh
# 두 번 누르면 플롭을 실제 Claude Code 로 검증하고 data/검증-결과.md 에 결과를 적습니다.
cd "$(dirname "$0")" || exit 1
export PATH="$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
echo "플롭 검증을 시작합니다. 5분에서 10분쯤 걸립니다. 이 창을 닫지 마세요."
python3 tests/verify_real.py
echo
echo "결과 파일: data/검증-결과.md"
