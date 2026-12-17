#!/bin/bash
cd "$(dirname "$0")"
python3 tools/account_mgr.py
echo ""
read -p "창을 닫으려면 엔터를 누르세요..."
