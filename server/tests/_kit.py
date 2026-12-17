"""시험들이 함께 쓰는 도우미 (a2-1210, Paseo 의 '빈 자리 0번 + 임시 폴더' 참고)."""
import os
import socket
import tempfile


def free_port():
    """비어 있는 포트 하나. 시험끼리·다른 스레드 시험과 부딪히지 않게."""
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def temp_data(prefix="plop-test-"):
    """빈 임시 폴더(HUB_DATA 로 쓰기 좋음)."""
    return tempfile.mkdtemp(prefix=prefix)


NOBIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "nobin")


def isolate():
    """진짜 claude·codex·agy·gh 대신 아무것도 안 하는 빈 도구를 먼저 찾게 하고, Mac 알림 신호를 끈다(12-17 점검 높음 25).
    시험이 일부러 정한 값(HUB_CLAUDE=가짜 등)은 그대로 둔다. 이 모듈을 import 하면 저절로 불린다."""
    for k, n in (("HUB_CLAUDE", "claude"), ("HUB_CODEX", "codex"), ("HUB_AGY", "agy"), ("HUB_GH", "gh")):
        os.environ.setdefault(k, os.path.join(NOBIN, n))
    os.environ.setdefault("HUB_SIGNALS", "0")
    if not os.environ.get("PATH", "").startswith(NOBIN + os.pathsep):
        os.environ["PATH"] = NOBIN + os.pathsep + os.environ.get("PATH", "")


isolate()
