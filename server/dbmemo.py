# -*- coding: utf-8 -*-
"""한 번 물은 것을 기억하는 DB 읽기 (fast5-1223).

화면 상태 하나를 만들 때 DB 에 600번 넘게 묻는데, 앞 상태를 만든 뒤 바뀐 표는 한둘이다.
그래서 읽기 문장마다 어느 표를 읽는지 SQLite 에게 물어 적어 두고, 그 표에 쓴 적이 없으면 앞의 답을 그대로 돌려준다.

- 어느 표를 읽고 쓰는지는 글자를 훑어 짐작하지 않고 EXPLAIN 이 보여 주는 실제 차례에서 읽는다(뷰·트리거·하위 물음까지 맞다).
  authorizer 로 받아 적지 않는 까닭: SQLite 가 제 자물쇠를 쥔 채 파이썬을 불러, 스레드 둘이 한 연결을 겹쳐 쓰면 서로 기다리다 멈춘다.
- 표마다 '쓴 횟수'를 센다. 답과 함께 적어 둔 횟수가 지금과 같을 때만 다시 쓴다.
- 다른 프로그램이 같은 파일에 쓰면 PRAGMA data_version 이 바뀐다. 그때는 모두 새로 묻는다.
- ROLLBACK·실패한 쓰기·표 모양 바꾸기 뒤에도 모두 새로 묻는다.
- 부르는 쪽이 자물쇠를 잡고 있어야 한다(store.LockedDB).

Store.kept(이름, 셈) 은 한 걸음 더 나아가 '셈한 것'을 기억한다. 셈하는 동안 읽은 표를 저절로 적어 두고,
그 표에 쓴 적이 없으면 셈을 다시 하지 않는다. 어느 표를 읽는지 손으로 적지 않으니 빠뜨릴 일이 없다.
끄기: PLOP_DBMEMO=0
"""
from collections import OrderedDict
import os
import re
import sqlite3
import threading
import time

ROWS_MAX = 3000            # 이보다 긴 답은 기억하지 않는다
ONE_MAX = 3_000_000        # 답 하나의 크기(글자 수 어림)
ALL_MAX = 24_000_000       # 모두 더한 크기
KEYS_MAX = 6000
LOOK_EVERY = 0.002         # 다른 프로그램이 썼는지 보는 간격(초). 한 번 보는 데 몇 마이크로초

_LIVE = re.compile(r"(?i)\b(?:random|randomblob|changes|total_changes|last_insert_rowid|current_timestamp|current_time|current_date)\b|'now'")
_READS = re.compile(r"\s*(?:SELECT|WITH|VALUES)\b", re.I)
_PLAIN = re.compile(r"\s*(?:SELECT|WITH|VALUES|INSERT|REPLACE|UPDATE|DELETE)\b", re.I)
_QUIET = re.compile(r"\s*(?:PRAGMA|BEGIN|COMMIT|END|SAVEPOINT|RELEASE)\b", re.I)   # 그 자체로는 표의 내용이 바뀌지 않는 문장
_MAKES = re.compile(r"\s*CREATE\b", re.I)


class Rows:
    """자물쇠 안에서 다 읽어 둔 결과. 커서처럼 fetchall·fetchone·for·lastrowid·rowcount 를 쓴다."""
    __slots__ = ("lastrowid", "rowcount", "description", "_rows", "_i")

    def __init__(self, cur):
        self.lastrowid = cur.lastrowid
        self.rowcount = cur.rowcount
        self.description = cur.description
        self._rows = cur.fetchall() if cur.description else []
        self._i = 0

    @classmethod
    def kept(cls, rows, description):
        r = cls.__new__(cls)
        r.lastrowid, r.rowcount, r.description, r._rows, r._i = None, -1, description, rows, 0
        return r

    def fetchall(self):
        r = self._rows[self._i:]
        self._i = len(self._rows)
        return r

    def fetchone(self):
        if self._i >= len(self._rows):
            return None
        self._i += 1
        return self._rows[self._i - 1]

    def fetchmany(self, size=1):
        r = self._rows[self._i:self._i + size]
        self._i += len(r)
        return r

    def __iter__(self):
        return iter(self.fetchall())

    def close(self):
        pass


def _weigh(rows):
    """답의 크기 어림: 앞·가운데·끝에서 몇 줄만 재어 곱한다."""
    n = len(rows)
    if not n:
        return 64
    pick = rows if n <= 6 else (rows[0], rows[n // 5], rows[2 * n // 5], rows[3 * n // 5], rows[4 * n // 5], rows[-1])
    size = sum(sum(len(v) if isinstance(v, (str, bytes)) else 16 for v in r) + 80 for r in pick)
    return int(size / len(pick) * n) + 64


class Memo:
    def __init__(self, conn):
        self.conn = conn
        self.on = os.environ.get("PLOP_DBMEMO") != "0"
        self.known = {}            # 문장 → (기억해도 되나, 읽는 표, 쓰는 표). 쓰는 표가 None 이면 무엇을 바꾸는지 모른다
        self.wrote = {}            # 표 → 쓴 횟수
        self.total = 0             # 아무 표에나 쓴 횟수 + 새로 물어야 했던 횟수
        self.epoch = 0             # 모두 새로 물어야 할 때마다 하나씩
        self.box = OrderedDict()   # (문장, 값들) → (epoch, 횟수, 줄들, 설명, 크기)
        self.size = 0
        self.kv = {}               # kv 표의 값(글자 그대로)
        self.kv_at = None
        self.roots = {}            # 파일 속 뿌리 쪽 번호 → 표 이름
        self.turn = 0
        self.shape = self._shape() if self.on else None
        self.outside = None
        self.looked = 0.0
        self.hits = self.asks = 0
        self.local = threading.local()   # 셈하는 스레드가 읽은 표를 적는 곳

    # ---- 어느 표를 읽고 쓰나
    def _shape(self):
        """표 모양이 바뀔 때마다 하나씩 느는 수. 바뀌었으면 알던 것을 버린다."""
        now = self.conn.execute("PRAGMA schema_version").fetchone()[0]
        if now != getattr(self, "shape", None):
            self.known.clear()
            self.roots = {r[0]: r[1] for r in self.conn.execute("SELECT rootpage, tbl_name FROM sqlite_master WHERE rootpage>0").fetchall()}
            self.roots[1] = "sqlite_master"
        return now

    def _learn(self, sql, args):
        """문장이 읽고 쓰는 표. 실행하지 않고 물어보기만 한다. 문장마다 한 번."""
        if not _PLAIN.match(sql):
            return (False, (), () if _QUIET.match(sql) else None)
        reads, writes = set(), set()
        self.turn += 1                             # 글자가 같으면 전에 준비해 둔 옛 모양의 답이 나온다
        try:
            steps = self.conn.execute("EXPLAIN /*%d*/ %s" % (self.turn, sql), args).fetchall()
        except sqlite3.Error:
            return None                            # 틀린 문장이다. 기억하지 않고 진짜로 부른 쪽에서 오류가 난다
        for r in steps:
            op = r[1]
            if op in ("OpenRead", "ReopenIdx", "OpenWrite"):
                name = self.roots.get(r[3]) if r[4] == 0 else None      # r[4]: 몇째 파일(0 이 본 파일)
            elif op == "Clear":                    # 조건 없는 DELETE
                name = self.roots.get(r[2]) if r[3] == 0 else None
            elif op.startswith("V") and op != "Variable":               # 가상 표·VACUUM
                name = None
            else:
                continue
            if name is None:
                return (False, ("*",), None)       # 어느 표인지 모른다
            (writes if op in ("OpenWrite", "Clear") else reads).add(name)
        return (bool(_READS.match(sql)) and not writes and not _LIVE.search(sql), tuple(reads), tuple(writes))

    def fresh(self):
        """모두 새로 묻게 한다."""
        self.epoch += 1
        self.total += 1
        self.wrote["*"] = self.total
        if self.box:
            self.box.clear()
            self.size = 0
        self.kv.clear()
        self.kv_at = None

    def look(self):
        """다른 프로그램이 이 파일에 썼으면 모두 새로 묻는다."""
        now = time.monotonic()
        if now - self.looked < LOOK_EVERY:
            return
        self.looked = now
        v = self.conn.execute("PRAGMA data_version").fetchone()[0]
        if v != self.outside:
            if self.outside is not None:
                self.fresh()
                self.shape = self._shape()
            self.outside = v

    def stamp(self):
        """DB 가 바뀌었는지 견줄 값. 같으면 그사이 아무도 쓰지 않았다."""
        if not self.on:
            return None
        self.look()
        return self.total

    # ---- 셈하는 동안 읽은 표
    def watch(self):
        """이 스레드가 지금부터 읽는 표를 적을 묶음. 셈 안에서 또 셈하면 안쪽 것도 바깥에 적힌다."""
        stack = self.local.__dict__.setdefault("stack", [])
        stack.append(set())
        return stack[-1]

    def unwatch(self):
        stack = self.local.__dict__["stack"]
        got = stack.pop()
        if stack:
            stack[-1] |= got
        return got

    def saw(self, tables):
        stack = self.local.__dict__.get("stack")
        if stack:
            stack[-1].update(tables)

    def count(self, tables, wrote=None):
        wrote = self.wrote if wrote is None else wrote
        n = 0
        for t in tables:
            n += wrote.get(t, 0)
        return n

    def execute(self, sql, args=()):
        if not self.on:
            return Rows(self.conn.execute(sql, args))
        self.look()                                # 표 모양이 바뀌었으면 여기서 알던 것을 버린다
        info = self.known.get(sql)
        if info is None:
            info = self._learn(sql, args)
            if info is not None:
                if len(self.known) > 4000:
                    self.known.clear()
                self.known[sql] = info
        if info is None or not info[0]:
            return self._other(sql, args, info)
        self.saw(info[1])
        key = self._key(sql, args)
        if key is None:
            return Rows(self.conn.execute(sql, args))
        self.asks += 1
        n = self.count(info[1])
        hit = self.box.get(key)
        if hit is not None and hit[0] == self.epoch and hit[1] == n:
            self.hits += 1
            self.box.move_to_end(key)
            return Rows.kept(hit[2], hit[3])
        out = Rows(self.conn.execute(sql, args))
        self._keep(key, n, out, hit)
        return Rows.kept(out._rows, out.description)

    @staticmethod
    def _key(sql, args):
        """기억할 이름. 이름 붙은 값(dict)이나 열쇠가 될 수 없는 값이 섞이면 None(그냥 묻는다)."""
        if type(args) is list:
            args = tuple(args)
        if type(args) is not tuple:
            return None
        try:
            hash(args)
        except TypeError:
            return None
        return (sql, args)

    def _keep(self, key, n, out, old):
        if old is not None:
            self.size -= old[4]
            del self.box[key]
        rows = out._rows
        if len(rows) > ROWS_MAX:
            return
        w = _weigh(rows)
        if w > ONE_MAX:
            return
        self.box[key] = (self.epoch, n, rows, out.description, w)
        self.size += w
        while self.size > ALL_MAX or len(self.box) > KEYS_MAX:
            _, gone = self.box.popitem(last=False)
            self.size -= gone[4]

    def _other(self, sql, args, info):
        """기억하지 않는 문장: 쓰기, 때마다 답이 다른 물음, 처음 보는 모양."""
        reads = bool(_READS.match(sql))
        if reads:
            self.saw(info[1] if info is not None else ("*",))   # 어느 표인지 모르면 무엇이 바뀌어도 바뀐 것으로
        out = None
        try:
            out = Rows(self.conn.execute(sql, args))
            return out
        finally:
            wrote = info[2] if info is not None else None
            if reads and not wrote:
                pass                               # 읽기만 했다
            elif out is None:
                self.fresh()                       # 쓰다가 실패했다
                self.shape = self._shape()
            elif wrote is None:                    # ROLLBACK·표 모양 바꾸기·모르는 문장
                now = self._shape()
                if now != self.shape or not _MAKES.match(sql):   # 이미 있는 표를 CREATE … IF NOT EXISTS 한 것은 아무것도 바꾸지 않는다
                    self.fresh()
                self.shape = now
            elif wrote:
                self._bump(wrote)
                if "kv" in wrote:
                    self._bump(("kv~",))

    def _bump(self, tables):
        self.total += 1
        self.wrote["*"] = self.total
        for t in tables:
            self.wrote[t] = self.wrote.get(t, 0) + 1

    def many(self, sql, seq):
        try:
            return Rows(self.conn.executemany(sql, seq))
        finally:
            if self.on:
                self.fresh()

    def script(self, text):
        n, ok = self.conn.total_changes, False
        try:
            out = self.conn.executescript(text)
            ok = True
            return out
        finally:
            if self.on:
                now = self._shape()
                if not ok or now != self.shape or n != self.conn.total_changes:
                    self.fresh()
                self.shape = now

    # ---- kv: 한 값을 써도 다른 값은 그대로다("kv:이름" 을 표 하나처럼 센다)
    def kv_get(self, k):
        """kv 의 글자 그대로. 없으면 None."""
        if not self.on:
            r = self.conn.execute("SELECT v FROM kv WHERE k=?", (k,)).fetchone()
            return r[0] if r else None
        self.look()
        self.saw(("kv~", "kv:%s" % k))
        at = (self.epoch, self.wrote.get("kv~", 0))
        if self.kv_at != at:
            self.kv.clear()
            self.kv_at = at
        self.asks += 1
        if k in self.kv:
            self.hits += 1
            return self.kv[k]
        r = self.conn.execute("SELECT v FROM kv WHERE k=?", (k,)).fetchone()
        v = r[0] if r else None
        if v is None or len(v) < 200_000:
            self.kv[k] = v
        return v

    def kv_set(self, k, v):
        sql = "INSERT INTO kv(k,v) VALUES(?,?) ON CONFLICT(k) DO UPDATE SET v=excluded.v"
        if not self.on:
            self.conn.execute(sql, (k, v))
            return
        try:
            self.conn.execute(sql, (k, v))
        except BaseException:
            self.fresh()
            raise
        self.kv.pop(k, None)
        self._bump(("kv", "kv:%s" % k))
