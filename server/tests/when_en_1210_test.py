"""when_en (영어 때 읽기) 시험. plop 폴더에서: python3 tests/when_en_1210_test.py"""
import os, sys
from datetime import datetime
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import when_en as W

ok = fail = 0
def check(name, cond):
    global ok, fail
    if cond: ok += 1
    else:
        fail += 1; print("실패:", name)

now = datetime(2026, 12, 10, 20, 0)   # 목요일 저녁 8시
f = W.find("Remind me tomorrow at 8am to send the newsletter", now)
check("내일 8시 한 번", f and f["rule"]["type"] == "once" and f["next"] == datetime(2026, 12, 11, 8, 0))
check("남은 글", f and f["rest"] == "Remind me to send the newsletter")
check("읽은 말", f and f["say"] == "tomorrow (Fri, Dec 11) at 8 AM")
f = W.find("Every Monday at 9, summarize my inbox", now)
check("매주 월요일", f and f["rule"] == {"type": "weekly", "days": [0], "at": "09:00"} and f["next"] == datetime(2026, 12, 14, 9, 0))
check("매주 말", f and f["say"] == "every Mon at 9 AM")
f = W.find("check the server every 30 minutes", now)
check("30분마다", f and f["rule"] == {"type": "every", "min": 30} and f["rest"] == "check the server")
check("너무 잦으면 안 함", W.find("check the server every 5 minutes", now) is None)
f = W.find("In 2 hours, remind me to stretch", now)
check("2시간 뒤", f and f["next"] == datetime(2026, 12, 10, 22, 0))
f = W.find("every weekday at 7:30 am tell me the weather", now)
check("평일", f and f["rule"] == {"type": "weekly", "days": [0, 1, 2, 3, 4], "at": "07:30"} and f["say"] == "weekdays at 7:30 AM")
f = W.find("Send me the school lunch menu every day at 7", now)
check("매일 7시", f and f["rule"] == {"type": "daily", "at": "07:00"})
f = W.find("on the 1st of every month at 9am, pay the rent reminder", now)
check("매달 1일", f and f["rule"] == {"type": "monthly", "day": 1, "at": "09:00"} and f["next"] == datetime(2027, 1, 1, 9, 0))
check("예약이 아닌 부탁은 그대로", W.find("Make slides for tomorrow's 3pm meeting", now) is None)
check("지난 일은 아님", W.find("What did I do yesterday at 3pm", now) is None)
check("한국어는 안 봄", W.find("내일 8시에 알려줘", now) is None)
r = W.read("every day at 6 pm", now)
check("read 매일", r and r["rule"] == {"type": "daily", "at": "18:00"})
d = W.due("Submit the report by Friday", now)
check("할 일 마감 금요일", d and d["day"] == "2026-12-11" and d["rest"] == "Submit the report" and d["time"] is None)
d = W.due("Return the book tomorrow at 3pm", now)
check("할 일 내일 3시", d and d["day"] == "2026-12-11" and d["time"] == "15:00")
check("되풀이는 할 일 때가 아님", W.due("water plants every day", now) is None)
check("말일", W.say_rule({"type": "monthly", "day": -1, "at": "09:00"}) == "on the last day of every month at 9 AM")
check("글 가운데 every day 는 예약 아님", W.find("Summarize this: people read the news every day and then forget it", now) is None)
check("긴 글은 예약 아님", W.find("Please translate " + "word " * 80 + "every day at 8", now) is None)
print("통과 %d, 실패 %d" % (ok, fail))
sys.exit(1 if fail else 0)
