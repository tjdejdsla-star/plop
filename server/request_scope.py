"""Keep a single send's workspace and permission with the original input.

The SQLite savepoint also nests in project assignments. A worker must never
observe a new request without its options (particularly a read-only override).
Neither the process default nor a thread preference is mutated here.
"""
from contextlib import contextmanager
from contextvars import ContextVar
import permmode

_scope = ContextVar("plop_request", default=(None, None, False))
_placer = ContextVar("plop_place", default=None)
_ai = ContextVar("plop_by_ai", default=False)


@contextmanager
def using(folder, level=None, capped=False):
    """capped: 바깥 프로그램이나 맡긴 일이 보낸 부탁. 줄·프로젝트에 정해 둔 더 넓은 단계를 물려받지 않는다(permmode.of_job)."""
    token = _scope.set((folder, level, capped))
    try:
        yield
    finally:
        _scope.reset(token)


def folder():
    return _scope.get()[0]


def limits():
    """(이 말에서 고른 권한 단계 또는 None, 바깥 프로그램이나 맡긴 일이 보낸 말인가)"""
    return _scope.get()[1:]


@contextmanager
def by_ai(on):
    """맡긴 일이나 바깥 프로그램이 한 말인가. 그런 말은 사람에게 물은 것의 답이 되지 못한다(choice)."""
    token = _ai.set(bool(on))
    try:
        yield
    finally:
        _ai.reset(token)


def from_ai():
    return _ai.get() or _scope.get()[2]


@contextmanager
def placing(fn):
    """fn(line): the folder of one job among those handed over from a single message (workfolders.for_line)."""
    token = _placer.set(fn)
    try:
        yield
    finally:
        _placer.reset(token)


def place(line):
    fn = _placer.get()
    return fn(line) if fn else None


@contextmanager
def without(drop):
    """The same options, but not a folder for which drop(folder) is true."""
    selected, level, capped = _scope.get()
    with using(None if drop(selected) else selected, level, capped):
        yield


def permission(data, bad):
    value = data.get("perm")
    if value is None or value == "" or value == "base":
        return None
    level = permmode.norm(value) if isinstance(value, str) else None
    if not level:
        raise bad(400, "권한 방식을 다시 골라 주세요.")
    return level


def insert(store, kind, sql, args):
    selected, level, capped = _scope.get()
    if not selected and not level and not capped:
        return store.x(sql, args)
    with store.lock:
        store.db.execute("SAVEPOINT request_options")
        try:
            ref = store.x(sql, args)
            if selected:
                store.set("folder:%s:%d" % (kind, ref), selected)
            if level:
                store.set("reqperm:%s:%d" % (kind, ref), level)
            if capped:
                store.set("reqcap:%s:%d" % (kind, ref), True)
            store.db.execute("RELEASE request_options")
            return ref
        except BaseException:
            store.db.execute("ROLLBACK TO request_options")
            store.db.execute("RELEASE request_options")
            raise
