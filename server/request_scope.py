"""Keep a single send's workspace and permission with the original input.

The SQLite savepoint also nests in project assignments. A worker must never
observe a new request without its options (particularly a read-only override).
Neither the process default nor a thread preference is mutated here.
"""
from contextlib import contextmanager
from contextvars import ContextVar

_scope = ContextVar("plop_request", default=(None, None))


@contextmanager
def using(folder, level=None):
    token = _scope.set((folder, level))
    try:
        yield
    finally:
        _scope.reset(token)


def folder():
    return _scope.get()[0]


def permission(data, bad):
    import permmode
    value = data.get("perm")
    if value is None or value == "" or value == "base":
        return None
    level = permmode.norm(value) if isinstance(value, str) else None
    if not level:
        raise bad(400, "권한 방식을 다시 골라 주세요.")
    return level


def insert(store, kind, sql, args):
    selected, level = _scope.get()
    if not selected and not level:
        return store.x(sql, args)
    with store.lock:
        store.db.execute("SAVEPOINT request_options")
        try:
            ref = store.x(sql, args)
            if selected:
                store.set("folder:%s:%d" % (kind, ref), selected)
            if level:
                store.set("reqperm:%s:%d" % (kind, ref), level)
            store.db.execute("RELEASE request_options")
            return ref
        except BaseException:
            store.db.execute("ROLLBACK TO request_options")
            store.db.execute("RELEASE request_options")
            raise
