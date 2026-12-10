"""safefile: 파일을 반쯤 쓴 채 남기지 않는 저장 도우미 하나 (a1-1210, Paseo atomic-file 참고).

임시 파일에 다 쓰고 디스크에 내려앉힌 뒤 이름만 한 번에 바꿔 끼운다. 임시 이름에 프로그램 번호·무작위 글자를 붙여
두 일이 같은 파일을 동시에 저장해도 서로의 임시 파일을 덮지 않는다. 실패하면 임시 파일을 치운다. 표준 라이브러리만.
"""
import json
import os
import uuid


def tmp_for(path):
    """path 옆에 겹치지 않는 임시 파일 이름."""
    d, base = os.path.split(os.path.abspath(path))
    return os.path.join(d, ".%s.%d.%s.tmp" % (base, os.getpid(), uuid.uuid4().hex[:8]))


def write_bytes(path, data, mode=None):
    """data(bytes) 를 path 에 통째로. mode 를 주면 그 권한으로 만든다(예: 0o600, 비밀 담긴 파일)."""
    d = os.path.dirname(os.path.abspath(path))
    os.makedirs(d, exist_ok=True)
    tmp = tmp_for(path)
    try:
        fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o666 if mode is None else mode)
        with os.fdopen(fd, "wb") as f:
            f.write(data)
            f.flush()
            try:
                os.fsync(f.fileno())
            except OSError:
                pass
        if mode is not None:
            try:
                os.chmod(tmp, mode)          # umask 와 상관없이
            except OSError:
                pass
        os.replace(tmp, path)
    finally:
        if os.path.exists(tmp):
            try:
                os.remove(tmp)
            except OSError:
                pass
    return path


def write_text(path, text, mode=None):
    return write_bytes(path, text.encode("utf-8"), mode=mode)


def write_json(path, obj, indent=None, mode=None, ensure_ascii=False, sort_keys=False):
    return write_text(path, json.dumps(obj, ensure_ascii=ensure_ascii, indent=indent, sort_keys=sort_keys), mode=mode)


def read_json(path, default=None):
    """깨졌거나 없으면 default (Paseo 처럼 깨진 파일은 건너뛰고 멈추지 않음)."""
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return default
