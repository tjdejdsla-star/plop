"""가짜 언어 사전 시험(608, 12-11). python3 tests/pseudo608_1211_test.py"""
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="pseudo608-")
os.makedirs(os.path.join(TMP, "locales"))
json.dump({"_meta": {"lang": "en"}, "strings": {"끝났어요": "Done", "{1}개 남았어요": {"one": "{1} left", "other": "{1} left"},
                                                 "이름은 {1}, {2}": "Name {1}, {2}"}},
          open(os.path.join(TMP, "locales", "en.json"), "w", encoding="utf-8"), ensure_ascii=False)
OK, BAD = 0, []


def check(n, c, info=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, info)


tool = os.path.join(HERE, "tools", "i18n", "pseudo.py")
r = subprocess.run([sys.executable, "-I", tool, TMP], capture_output=True, text=True)
check("만들기", r.returncode == 0 and "3개" in r.stdout, r.stdout + r.stderr)
d = json.load(open(os.path.join(TMP, "locales", "xx.json"), encoding="utf-8"))
s = d["strings"]
check("꾸밈", s["끝났어요"].startswith("［") and s["끝났어요"].endswith("］") and "Ðöñé" not in s["끝났어요"] and "~~" in s["끝났어요"], s["끝났어요"])
check("자리 그대로", "{1}" in s["이름은 {1}, {2}"] and "{2}" in s["이름은 {1}, {2}"], s["이름은 {1}, {2}"])
check("복수 꼴", isinstance(s["{1}개 남았어요"], dict) and "{1}" in s["{1}개 남았어요"]["other"])
check("meta", d["_meta"]["lang"] == "xx" and d["_meta"].get("pseudo") is True)

# i18n 이 xx 로 옮김
env = dict(os.environ, PLOP_DATA=os.path.join(TMP, "data"))
code = ("import sys,os;sys.path.insert(0,%r);import i18n;i18n.LOCALES=%r;"
        "print(i18n._tr('끝났어요','xx'));print(i18n._tr('이름은 Ada, Lin','xx'));print('xx' in i18n.available())") % (HERE, os.path.join(TMP, "locales"))
r = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, env=env)
lines = r.stdout.strip().splitlines()
check("i18n 옮김", len(lines) == 3 and lines[0].startswith("［") and "Ada" in lines[1] and lines[1].startswith("［") and lines[2] == "True", r.stdout + r.stderr)

r = subprocess.run([sys.executable, "-I", tool, TMP, "--off"], capture_output=True, text=True)
check("지우기", r.returncode == 0 and not os.path.exists(os.path.join(TMP, "locales", "xx.json")))
shutil.rmtree(TMP, ignore_errors=True)
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
