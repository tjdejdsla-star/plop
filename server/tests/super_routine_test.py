"""Exercise Super's second pass with synthetic paths and commands only."""
import os
import shlex
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

import _kit

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))
home = tempfile.TemporaryDirectory(prefix="plop-routine-")
work = Path(home.name).resolve()
os.environ.update(HOME=str(work), PLOP_DATA=str(work / "data"), PLOP_WORK_DIR=str(work))
import permissions as perm
import super_check
import superpower

local = "http://127.0.0.1:18172"
perm.SELF.update({"127.0.0.1:18172", "localhost:18172"})
perm.PLOP_DIRS.update({str(HERE), str(work / "data")})
original = HERE / "tools/appshot.mjs"
scratch = work / ".gemini/antigravity-cli/brain/demo-123/scratch"


def allowed(cmd, cat="system"):
    return superpower.covers(cat, "Bash", {"command": cmd}, str(work))


def shot(js="", steps="", source=original, target=local):
    args = ["node", str(source), "보기", target]
    if js:
        args.extend(["--js", js])
    if steps:
        args.extend(["--steps", steps])
    return shlex.join(args)


class SuperRoutine(unittest.TestCase):
    def test_ordinary_art_and_secret_paths(self):
        scratch.mkdir(parents=True, exist_ok=True)
        (work / "ui").mkdir()
        (work / ".env").write_text("fixture")
        (scratch / "cover.png").symlink_to(work / ".env")
        (work / "ui/tokens.css").symlink_to(work / ".env")
        (work / "ui/link").symlink_to(work / ".gemini")
        for tool in ("Read", "Edit", "Write", "MultiEdit"):
            for p in (scratch / "chart.png", work / "ui/design-tokens.css", work / "Fonts.tokens.swift"):
                with self.subTest(tool=tool, target=p.name):
                    self.assertTrue(superpower.covers("secret", tool, {"file_path": str(p)}, str(work)))
            for p in (scratch / "cover.png", scratch / "secret.txt", scratch / "password.md",
                      scratch / "../file.png", work / "ui/tokens.css", work / "ui/link/tokens.css",
                      work / "ui/password.tokens.swift", work / "data/tokens.css", work / ".env",
                      work / ".gemini/credentials.json", work / "HubSecrets.plist", work / ".ssh/id_ed25519",
                      work / "token.txt", work / "data/plop.db", work / "login.key", work / ".aws/config"):
                with self.subTest(tool=tool, target=p.name):
                    self.assertFalse(superpower.covers("secret", tool, {"file_path": str(p)}, str(work)))
        self.assertFalse(allowed("sips -g pixelWidth " + str(scratch / "cover.png"), "secret"))

    def test_real_and_copied_browser_tool(self):
        copy = work / "plop-고치기사본/12/plop/tools/appshot.mjs"
        copy.parent.mkdir(parents=True)
        shutil.copyfile(original, copy)
        self.assertTrue(allowed(shot(source=copy, js="document.title")))
        copy.write_text("// unrelated tool")
        self.assertFalse(allowed(shot(source=copy, js="document.title")))
        copy.unlink()
        copy.symlink_to(original)
        self.assertFalse(allowed(shot(source=copy)))
        self.assertFalse(allowed(shot(source=work / "tools/appshot.mjs")))

    def test_inspection_and_changes(self):
        self.assertTrue(allowed(shot(js="JSON.stringify({title:document.title})")))
        self.assertTrue(allowed(shot(steps="wait 500; click [data-act=page][data-v=workbench]; wait 200")))
        self.assertTrue(allowed(shot(steps="js (() => { const a = document.querySelector('main'); return !!a; })()")))
        for steps in ("click button", "click [data-do=approve]", "click [data-do=look],button",
                      "url https://example.org/", "wait 50; type message; key Enter", "open Notes"):
            with self.subTest(steps=steps):
                self.assertFalse(allowed(shot(steps=steps)))
        for js in ("window.location='https://example.org'", "sessionStorage.clear()", "fetch('/worker')",
                   "document.cookie", "document.querySelector('button').click()", "navigator.sendBeacon('/')",
                   "window.__plop.viewOpen({src:'/internal/link'})", "document.forms[0].submit()"):
            with self.subTest(js=js):
                self.assertFalse(allowed(shot(js=js)))

    def test_only_local_reads(self):
        for path in ("/", "/state", "/health", "/jobs/123", "/jobs/123?desktop=1", "/desktop", "/workbench"):
            self.assertTrue(allowed("curl -fsS " + local + path))
        url = local + "/state"
        for cmd in ("curl -s " + url + " -F f=@private.txt", "curl -s " + url + " --data-binary data",
                    "curl -fsS " + local + "/worker", "curl -s " + local + "/ask/12",
                    "curl -s " + local + "/internal/asks", "curl -s " + local + "/state?token=fixture",
                    "curl -s " + local + "/state -o .env", "curl -s " + local + "/state > private.key",
                    "curl -s http://localhost:18173/state", "curl -s https://example.org/state",
                    "curl -s " + local + "@example.org/state", "curl --json @/tmp/file " + local + "/workfolders",
                    "curl --json '{}' " + local + "/workfolders/remember",
                    "curl --json '{' " + local + "/workfolders", "curl -s " + url + " && sudo id",
                    "curl -s " + url + " && cat ~/.gemini/credentials.json",
                    "curl -s " + url + " && rg --pre ./filter x", "curl -s " + url + " && rm x",
                    "curl -s " + url + " | sh", "curl -s " + url + " && git push"):
            with self.subTest(cmd=cmd):
                self.assertFalse(allowed(cmd))

    def test_inline_python(self):
        base = "curl -fsS " + local + "/health | python3 -c "
        self.assertTrue(allowed(base + shlex.quote("import sys,json; print(json.load(sys.stdin).get('ok'))")))
        self.assertTrue(allowed(shlex.join(["python3", "-c",
            "import urllib.request\nfor path in ['/state','/desktop']:\n print(urllib.request.urlopen('" + local + "'+path).read())"])))
        for code in ("import os; os.system('other')", "import os; os.replace('a', 'b')",
                     "import urllib.request; urllib.request.urlopen('" + local + "/worker',data=b'{}')",
                     "import urllib.request; urllib.request.urlopen('https://example.org')",
                     "import subprocess; subprocess.run(['git','push'])", "import os;print(os.environ)",
                     "import sqlite3;sqlite3.connect('plop.db')", "open('data/config.json').read()", "print("):
            with self.subTest(code=code):
                self.assertFalse(allowed(base + shlex.quote(code)))

    def test_child_lifecycle(self):
        self.assertTrue(allowed("sleep 5 & PID=$!\nkill $PID"))
        self.assertTrue(allowed("sleep 5 &\nPID=$!\nkill -INT $PID\nwait $PID"))
        for cmd in ("kill 99", "pkill -f python", "kill $PID", "kill $PID; sleep 5 & PID=$!",
                    "sleep 5 & PID=$!; PID=99; kill $PID", "sleep 5 & PID=$!; kill $PID 99",
                    "sleep 5 & PID=$!; kill $PID; xcrun simctl erase all",
                    "sleep 5 & PID=$!; kill $PID; xcodebuild -exportArchive",
                    "defaults write com.apple.iphonesimulator OtherSetting -bool false"):
            with self.subTest(cmd=cmd):
                self.assertFalse(allowed(cmd))

    def test_workbench_capture(self):
        args = ["node", str(original), str(work / "플롭-3"), "전", "작업실", "web", str(HERE / "web/index.html")]
        capture = shlex.join(args + ["--fixture", "workbench", "--w", "1440", "--h", "900"])
        self.assertTrue(allowed(capture))
        self.assertFalse(allowed("APPSHOT_CHROME=/tmp/other " + capture))
        self.assertFalse(allowed(capture.replace("workbench", "other")))
        self.assertFalse(allowed(capture.replace(args[-1], local)))
        self.assertFalse(allowed(capture + " && git push"))
        self.assertFalse(allowed(capture + ' --js "fetch(\'/worker\')"'))

    def test_patch_inspection(self):
        saved = work / "data/fixws/42.diff"
        saved.parent.mkdir(parents=True, exist_ok=True)
        saved.write_text("example")
        diff = "data/fixws/42.diff"
        checks = ("cd " + shlex.quote(str(work)) + " && shasum -a 256 " + diff +
                  " && git apply --reverse --check " + diff + ' && echo "REVERSE_CHECK_OK"' +
                  ' && stat -f "%Sm %N" -t "%Y-%m-%d %H:%M:%S" workfolders.py tests/workfolders_test.py ' + diff)
        self.assertTrue(allowed(checks))
        self.assertTrue(allowed("git apply --check 'sample patch.patch'"))
        self.assertTrue(allowed("git apply --check --stat -R a.diff"))
        for cmd in ("git apply a.diff", "git apply --check --apply a.diff",
                    "git apply -- --check a.diff", "git apply --check --index a.diff",
                    "git apply --check --build-fake-ancestor=out a.diff",
                    "git apply --check data/other.diff", "git apply --check data/fixws/42.db",
                    "git apply --check data/fixws/../../42.diff", "git apply --check .env",
                    "git apply --check a.diff >saved.log", "git apply --check a.diff && git push",
                    "git apply --check a.diff && cat data/config.json",
                    "git apply --check a.diff && shasum -c data/fixws/42.diff",
                    "git apply --check a.diff && stat data/plop.db", "git apply --check a.diff && sudo ls",
                    "git apply --check a.diff && rm original", "git apply --check a.diff && git apply a.diff",
                    checks.replace("--check", "--unsafe-paths")):
            with self.subTest(cmd=cmd):
                self.assertFalse(allowed(cmd))
        saved.unlink()
        saved.symlink_to(work / "data/plop.db")
        self.assertFalse(allowed(checks))

    def test_high_priority_guards(self):
        for category in ("lifeline", "keybox", "send", "outbox", "delete"):
            self.assertFalse(allowed(shot(), category))
        for category in ("system", "secret"):
            for bad in ("", "   ", "python3 -c '", "x" * 20001, "echo $(sudo id)"):
                self.assertFalse(allowed(bad, category))
            self.assertEqual(super_check.check(category, "Bash", None)[0], "ask")


if __name__ == "__main__":
    unittest.main(verbosity=2)
