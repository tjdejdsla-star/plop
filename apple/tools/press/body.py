"""앱을 켜고 말을 주고받는 줄. Mac 은 앱 안에 끼운 손과, 아이폰은 시뮬레이터의 XCUITest 와 이야기한다. 말은 둘이 같다."""
import json
import os
import queue
import re
import shutil
import signal
import socket
import subprocess
import threading
import time
from pathlib import Path


# 어디에 시간이 가는지(TIMES=1)
spent, counts = {}, {}


# 시스템이 붙이는 것들. 우리 화면이 아니다
SYSTEM = re.compile("(수직|수평) 스크롤 막대|(Vertical|Horizontal) scroll bar|예상 단어|Typing Predictions")


class Died(Exception):
    """앱이 죽었다. 마지막에 남긴 말이 까닭이다."""


class Stuck(Exception):
    """앱이 대답하지 않는다."""


class Line:
    """한 줄에 말 하나씩 오가는 줄."""

    def __init__(self, end):
        self.end, self.left = end, b""
        self.is_late = False  # 기다리다 만 답이 뒤늦게 올 수 있다. 그 뒤로는 이 줄을 믿지 않는다

    def ask(self, name, wait=20.0, **more):
        try:
            self.end.sendall(json.dumps({"do": name, **more}).encode() + b"\n")
        except OSError as why:
            raise Died(str(why))
        return self.hear(wait)

    def hear(self, wait):
        self.end.settimeout(wait)
        while b"\n" not in self.left:
            try:
                some = self.end.recv(1 << 20)
            except socket.timeout:
                self.is_late = True
                raise Stuck(f"{wait:.0f}초 넘게 대답 없음")
            except OSError as why:
                raise Died(str(why))
            if not some:
                raise Died("")
            self.left += some
        said, self.left = self.left.split(b"\n", 1)
        return json.loads(said)

    def close(self):
        try:
            self.end.close()
        except OSError:
            pass


class Body:
    """두 기기가 함께 쓰는 것."""

    def __init__(self, folder, who, door):
        self.folder, self.who, self.door = Path(folder), who, door
        self.folder.mkdir(parents=True, exist_ok=True)
        self.ear = socket.create_server(("127.0.0.1", 0))
        self.port = self.ear.getsockname()[1]
        self.line = None

    def ask(self, name, wait=20.0, **more):
        start = time.time()
        said = self.line.ask(name, wait, **more)
        spent[name] = spent.get(name, 0) + time.time() - start
        counts[name] = counts.get(name, 0) + 1
        return said

    def settle(self, least=120, most=3000):
        return self.ask("settle", wait=most / 1000 + 15, least=least, most=most)

    def welcome(self, wait):
        self.ear.settimeout(wait)
        try:
            end, _ = self.ear.accept()
        except socket.timeout:
            raise Stuck()
        end.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        line = Line(end)
        return line, line.hear(wait)


class Mac(Body):
    kind = "mac"

    def __init__(self, folder, who, door, app, hand, look):
        super().__init__(folder, who, door)
        self.app, self.hand, self.look = Path(app), hand, look
        self.home, self.log = self.folder / f"home-{who}", self.folder / f"app-{who}.log"
        self.process, self.window = None, 0

    def open(self, place):
        self.close()
        shutil.rmtree(self.home, ignore_errors=True)
        self.home.mkdir()
        if self.app.suffix == ".app":
            name = subprocess.run(
                ["/usr/libexec/PlistBuddy", "-c", "Print CFBundleExecutable", self.app / "Contents/Info.plist"], capture_output=True, text=True
            ).stdout.strip()
            program = self.app / "Contents/MacOS" / name
        else:
            program = self.app
        # 앱이 남기는 설정도 이 자리의 빈 집에만 쌓이게 한다
        env = {**os.environ, "DYLD_INSERT_LIBRARIES": str(self.hand), "PRESS_PORT": str(self.port), "PRESS_WHO": str(self.who), "CFFIXED_USER_HOME": str(self.home)}
        self.process = subprocess.Popen(
            [str(program), "-shot", place, "-port", str(self.door.port), *self.look, "-ApplePersistenceIgnoreState", "YES"],
            env=env, stdout=subprocess.DEVNULL, stderr=open(self.log, "wb"), start_new_session=True,
        )
        self.line, hello = self.welcome(25)
        self.window = hello.get("window", 0)

    def ask(self, name, wait=20.0, **more):
        said = super().ask(name, wait, **more)
        if name in ("look", "settle") and "nodes" not in said:
            raise Stuck()
        return said

    def last_words(self):
        """죽으며 남긴 말."""
        code = self.process.wait(5) if self.process else 0
        return told(self.log) or (f"신호 {-code}" if code and code < 0 else "까닭을 남기지 않음")

    def picture(self, file):
        subprocess.run(["screencapture", "-o", "-x", "-l", str(self.window), str(file)], capture_output=True)
        shrink(file)

    def close(self):
        if self.line:
            self.line.close()
            self.line = None
        if self.process and self.process.poll() is None:
            self.process.send_signal(signal.SIGKILL)
        if self.process:
            self.process.wait()
        self.process = None


class Phone(Body):
    """시뮬레이터의 손. 누르기와 보기는 XCUITest 가, 앱 안의 일(처음으로, 앱이 하려던 것, 멈춘 시간)은 앱에 끼운 귀가 맡는다."""

    kind = "phone"

    def __init__(self, folder, who, door, app_id, runner, ear, device, look):
        super().__init__(folder, who, door)
        self.id, self.look, self.device, self.inside, self.runner = app_id, look, device, ear, runner
        self.near, self.pid, self.areas, self.had_menu = None, 0, [], False
        self.log, self.words = self.folder / "runner.log", self.folder / "phone.log"
        self.result = self.folder / "phone.xcresult"
        self.comers = {"hand": queue.Queue(), "ear": queue.Queue()}
        threading.Thread(target=self._listen, daemon=True).start()
        self._start()

    def _listen(self):
        """누르는 쪽과 앱의 귀가 같은 문으로 온다. 늦게 온 것이 섞이지 않게 인사를 듣고 가른다."""
        while True:
            try:
                end, _ = self.ear.accept()
            except OSError:
                return
            threading.Thread(target=self._greet, args=(end,), daemon=True).start()

    def _greet(self, end):
        end.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        line = Line(end)
        try:
            hello = line.hear(30)
            self.comers[hello["hello"]].put((line, hello))
        except (Stuck, Died, ValueError, KeyError):
            line.close()

    def meet(self, who, wait):
        try:
            return self.comers[who].get(timeout=wait)
        except queue.Empty:
            raise Stuck(f"{who} 가 오지 않음")

    def _start(self):
        """누르는 쪽을 켠다."""
        shutil.rmtree(self.result, ignore_errors=True)
        env = {**os.environ, "TEST_RUNNER_PRESS_PORT": str(self.port), "TEST_RUNNER_PRESS_APP": self.id}
        self.process = subprocess.Popen(
            ["xcodebuild", "test-without-building", "-xctestrun", str(self.runner), "-destination", f"id={self.device}", "-parallel-testing-enabled", "NO",
             "-resultBundlePath", str(self.result), "-collect-test-diagnostics", "never"],
            env=env, stdout=open(self.log, "wb"), stderr=subprocess.STDOUT, start_new_session=True,
        )
        self.line, _ = self.meet("hand", 180)

    def open(self, place):
        self._shut_near()
        try:
            if not self.line or self.line.is_late:
                raise Stuck("누르는 쪽의 답이 늦음")
            self._open(place)
        except (Died, Stuck) as why:
            print(f"누르는 쪽을 새로 켬({why})", flush=True)
            # 앱이 아니라 누르는 쪽이 굳었을 수도 있다. 둘 다 새로 켜고 한 번 더
            self.close(politely=False)
            self._start()
            self._open(place)

    def _open(self, place):
        # 굳은 앱은 XCTest 가 끄려다 1분을 기다린다. 앱이 알려 준 번호로 먼저 끝낸다
        self._kill()
        while not self.comers["ear"].empty():
            self.comers["ear"].get()[0].close()
        self.line.ask(
            "open", wait=60, args=["-shot", place, "-port", str(self.door.port), *self.look],
            env={"DYLD_INSERT_LIBRARIES": str(self.inside), "PRESS_PORT": str(self.port), "PRESS_LOG": str(self.words)},
        )
        self.near, hello = self.meet("ear", 18)
        self.pid = hello["pid"]

    def _kill(self):
        if self.pid:
            try:
                os.kill(self.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            self.pid = 0

    def ask(self, name, wait=20.0, **more):
        if name in ("rest", "again"):
            self._shut_menus()
            return self.near.ask(name, wait)
        if name == "scroll":
            areas = self.areas
            if more["z"] >= len(areas):
                return {"error": "그런 두루마리가 없어요"}
            return self.near.ask(name, wait, k=areas[more["z"]], x=more.get("x", 0), y=more.get("y", 0))
        if name in ("tap", "double", "right", "key", "drag", "carry"):
            self.near.ask("mark", 10)
        start = time.time()
        said = self.line.ask(name, wait, **more)
        spent[name] = spent.get(name, 0) + time.time() - start
        counts[name] = counts.get(name, 0) + 1
        if name in ("look", "settle"):
            if said.get("gone"):
                raise Died("")
            if "nodes" not in said:
                raise Stuck(said.get("error", ""))
            self._join(said)
            if name == "settle" and said["is_covered"]:
                asked = self.line.ask("refuse", 20).get("ask")
                if asked:
                    said["notes"].append(f"시스템이 물음: {asked}")
            # 고른 메뉴는 화면의 나무에서 먼저 사라지고 조금 뒤에 정말 닫힌다
            if name == "settle" and said["is_menu"] and self.had_menu and self._is_menu_gone():
                return self.ask("settle", wait, **more)
            if name == "settle":
                self.had_menu = said["is_menu"]
        return said

    def _is_menu_gone(self):
        for _ in range(8):
            time.sleep(0.08)
            if not self.near.ask("menu", 10)["menu"]:
                return True
        return False

    def _shut_menus(self):
        for _ in range(20):
            if not self.near.ask("shut", 10)["menu"]:
                return
            time.sleep(0.1)
        raise Stuck()

    def _join(self, look):
        """화면의 나무에 앱 안에서 잰 두루마리의 길이를 잇는다. 둘은 자리로 짝짓는다."""
        try:
            inside = self.near.ask("notes", 8)
        except (Died, Stuck):
            raise Died("")
        look.update(notes=inside["notes"], stall=inside["stall"], copied=inside["copied"], copies=inside["copied"], is_menu=inside["menu"], is_covered=inside["covered"])
        if look.get("away"):
            look["notes"].append("앱 밖으로 나감")
        # 글자판 둘레의 단추(다음 키보드, 받아쓰기, 예상 단어)와 굴림 막대는 시스템 것이다
        board = next((n["f"][1] for n in look["nodes"] if n["r"] == "AXKeyboard"), None)
        if board is not None:
            look["nodes"] = [n for n in look["nodes"] if n["r"] == "AXKeyboard" or n["f"][1] < board - 1 and (n["l"] or n["r"] != "AXButton" or n["f"][1] + n["f"][3] < board - 1)]
        look["nodes"] = [n for n in look["nodes"] if not SYSTEM.match(n["l"])]
        # 위 막대의 단추는 이름 있는 것과 그 안의 이름 없는 것, 둘로 나온다
        at = {n["i"]: n for n in look["nodes"]}
        twins = {n["i"]: n["u"] for n in look["nodes"] if n["r"] == "AXButton" == at.get(n["u"], n | {"r": ""})["r"] and not n["l"] and n["f"] == at[n["u"]]["f"]}
        look["nodes"] = [n | {"u": twins.get(n["u"], n["u"])} for n in look["nodes"] if n["i"] not in twins]
        # 단추에 든 그림은 시스템이 지은 이름("아래로 이동", "핀")으로 읽힌다. 단추의 이름이 따로 있으니 보지 않는다
        look["nodes"] = [n for n in look["nodes"] if not (n["r"] == "AXImage" and at.get(n["u"], n)["r"] in ("AXButton", "AXRow"))]
        self.areas, seat = [], {}
        spare = list(enumerate(inside["areas"]))
        for at, node in enumerate(n for n in look["nodes"] if n["scroll"]):
            near = min(spare, key=lambda a: sum(abs(p - q) for p, q in zip(a[1]["box"], node["f"])), default=None)
            if near and sum(abs(p - q) for p, q in zip(near[1]["box"], node["f"])) < 60:
                spare.remove(near)
                seat[at] = len(self.areas)
                self.areas.append(near[0])
                node["g"], node["f"] = near[1]["g"], near[1]["f"]
        # 위아래 막대에 가린 줄은 나무에는 보이는 것으로 나온다. 누르면 막대가 눌린다
        room = {}
        for node in look["nodes"]:
            node["z"] = seat.get(node["z"], -1)
            above = room.get(node["u"], (-1e9, 1e9))
            room[node["i"]] = (max(above[0], node["f"][1]), min(above[1], node["f"][1] + node["f"][3])) if "g" in node else above
            if not above[0] - 1 <= node["f"][1] + node["f"][3] / 2 <= above[1] + 1:
                node["y"] = False

    def last_words(self):
        time.sleep(0.3)
        return told(self.words) or "까닭을 남기지 않음"

    def picture(self, file):
        self.line.ask("picture", 15, file=str(file))
        shrink(file)

    def _shut_near(self):
        if self.near:
            self.near.close()
            self.near = None

    def close(self, politely=True):
        self._shut_near()
        self._kill()
        if self.line:
            try:
                if politely:
                    self.line.ask("bye", 5)
            except (Died, Stuck):
                pass
            self.line.close()
            self.line = None
        try:
            self.process.wait(20 if politely else 3)
        except subprocess.TimeoutExpired:
            os.killpg(self.process.pid, signal.SIGKILL)
            self.process.wait()


def told(log):
    """앱이 죽으며 적은 줄."""
    words = log.read_text(errors="replace").splitlines() if log.exists() else []
    found = [w for w in words if "Fatal error" in w or "Terminating app" in w or "Assertion" in w]
    return found[-1].split("Fatal error: ")[-1][:120] if found else ""


def shrink(file):
    """사진은 볼 만큼만 남긴다. 화면 하나에 수십 장이다."""
    small = Path(file).with_suffix(".jpg")
    subprocess.run(["sips", "-Z", "900", "-s", "format", "jpeg", "-s", "formatOptions", "60", str(file), "--out", str(small)], capture_output=True)
    Path(file).unlink(missing_ok=True)
