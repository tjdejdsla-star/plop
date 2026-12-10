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
