"""이 Mac 안에서 온 요청이 plop 이 맡긴 AI 일(그 아래 프로그램 포함)에서 왔는지 본다.

plop 은 127.0.0.1 에만 열려 있어, 맡긴 일의 AI 가 curl 한 줄로 권한 단계를 Super 로 올리거나 자기 허락 카드에
'해도 돼요'를 누를 수 있었다(12-17 점검 높음 10). 앱·웹은 plop 이 띄운 프로그램이 아니므로 그대로 둔다.
plop 아래에서 돌고 있는 프로세스 가운데 이 연결의 상대 포트를 쥔 것이 있으면 plop 이 띄운 것이 보낸 것이다(macproc).
macOS 가 아니면 연결의 상대 포트로 그 프로세스를 찾아(lsof) 윗 프로세스를 따라 올라가 plop 서버에 닿는지 본다.
사용자가 연 plop 터미널(term.py) 아래는 사람이 쓰는 곳이라 막지 않는다.

shortcut: 한 번 떼어 낸(nohup·setsid 뒤 부모가 launchd 가 된) 프로세스나 다른 앱을 시켜 보내는 길은 못 잡는다.
그 길까지 막으려면 앱·웹만 아는 열쇠를 요구해야 한다(앱도 함께 바꿔야 함).
"""
from __future__ import annotations
import os, re, subprocess

import macproc
import oops

# 권한·허락·키·터미널을 바꾸는 주소. (방법, 주소 정규식)
SENSITIVE = [(m, re.compile("^" + p + "$")) for m, p in (
    ("POST", r"/permissions"), ("POST", r"/permissions/pass"), ("POST", r"/asks/allow"), ("POST", r"/asks/selected"),
    ("POST", r"/ask/\d+"), ("POST", r"/keybox"), ("POST", r"/engines(/.*)?"), ("POST", r"/term"),
    # 보안 검토: 설정·연결·일꾼·사용자 단추도 일 안에서는 못 누른다
    ("POST", r"/controls/.*"), ("POST", r"/connectors"), ("POST", r"/worker"), ("POST", r"/me/settings"),
    ("POST", r"/term/t[0-9a-f]{8}/input"), ("GET", r"/term/t[0-9a-f]{8}/ws"),
    ("GET", r"/internal/(link|account|macview|keybox)(/.*)?"),   # 폰 짝짓기 글과 붙은 기기는 보는 것만으로 열쇠가 된다
)]


# 계정 중계(종단 암호 없음)로 온 요청에서 막을 것: 셸·키·AI 실행기·업데이트·지우기(12-17 점검 중간)
RELAY_DENY = re.compile(r"^/(term(/.*)?|keybox|engines/.*|update/(apply|undo)|remove)$")


def relay_denied(method, path):
    return method != "GET" and bool(RELAY_DENY.match(path)) or (method == "GET" and path.startswith("/term/"))


# 맡긴 일이 바꾸기(GET 아닌) 요청을 보내도 되는 곳: 자기 일 통로(토큰으로 따로 지킴)·메신저 봇·AI 대리·새 부탁뿐.
# 보안 검토: 막을 주소를 늘려 가는 대신 나머지는 다 막는다(새 설정 주소가 생겨도 빈틈이 안 생기게)
# 안쪽 통로는 일이 정말 쓰는 것만: 확인 카드, 고르는 카드, plop 도구, 터미널 표시, 주간 보고. 폰 짝짓기·계정·화면 보기는 사람이 plop 화면에서 한다
# /workfolders 는 POST 지만 폴더를 찾아 보기만 한다(고른 것을 기억하는 /workfolders/remember 는 막음). plop 고치기 안내가 쓴다
JOB_OK = re.compile(r"^/(internal/(asks(/\d+/gone)?|choice|plop/\w+|term/\w+/ai|jobs|done)|plop/outside/.*|agent/.*|v1/.*|keybox/use/.*|capture|workfolders)$")


def sensitive(method, path):
    return any(m == method and rx.match(path) for m, rx in SENSITIVE) or (method != "GET" and not JOB_OK.match(path))


def peer_pid(port, server_port):
    """127.0.0.1:<port> 쪽 끝을 가진 프로세스 번호. 못 찾으면 None."""
    if macproc.ok():
        near = macproc.below(os.getpid())   # 대개 plop 이 띄운 것이다. 거기 없으면 모두에게서
        return macproc.holder(port, server_port, near) or macproc.holder(port, server_port, (x for x in macproc.everyone() if x not in near))
    try:
        out = subprocess.run(["/usr/sbin/lsof", "-nP", "-iTCP:%d" % port, "-sTCP:ESTABLISHED", "-Fpn"],
                             capture_output=True, text=True, timeout=3).stdout
    except (OSError, subprocess.SubprocessError) as e:
        oops.note(e)
        return None
    pid = None
    for line in out.splitlines():
        if line.startswith("p"):
            pid = int(line[1:]) if line[1:].isdigit() else None
        elif line.startswith("n") and pid and re.search(r"[:\]]%d->[^ ]*:%d$" % (port, server_port), line):
            return pid
    return None


def parent(pid):
    if macproc.ok():
        return macproc.parent(pid)
    try:
        out = subprocess.run(["ps", "-p", str(pid), "-o", "ppid="], capture_output=True, text=True, timeout=3).stdout.strip()
        return int(out) if out.isdigit() else None
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def from_job(peer, server_port, term_pids=()):
    """peer=(주소, 포트). plop 이 띄운 프로세스(사용자 터미널 아래는 빼고)가 보낸 요청이면 True."""
    if peer[0] not in ("127.0.0.1", "::1", "::ffff:127.0.0.1"):
        return False
    me = os.getpid()
    if macproc.ok():
        return macproc.holder(int(peer[1]), int(server_port), macproc.below(me, skip=term_pids)) is not None
    pid = peer_pid(int(peer[1]), int(server_port))
    if pid is None or pid == me:   # 못 찾으면 막지 않는다(앱·웹이 멈추지 않게). plop 자신이 부른 것도 그대로
        return False
    terms = set(term_pids)
    for _ in range(40):
        if pid in terms:
            return False
        pid = parent(pid)
        if pid is None or pid <= 1:
            return False
        if pid == me:
            return True
    return False
