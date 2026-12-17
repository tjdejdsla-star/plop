"""실행 부작용이 없는 대기열 규칙. 파일 접근·DB 변경·실제 시작은 worker가 맡는다."""
from dataclasses import dataclass, field


def zones_clash(a, b):
    return any(x == y or x.startswith(y + ":") or y.startswith(x + ":") for x in a for y in b)


def preference(job, resolve, fell_back):
    """명시적 지정 → 기존 세션 → 자동 배정. 한도로 바뀌었던 대화는 다시 고른다."""
    explicit = job.get("want")
    if not job.get("followup") or not job.get("session_id") or job.get("kind") == "review":
        return explicit, "user"
    previous = job.get("engine") or "claude"
    if explicit:
        return explicit, "resume" if resolve(explicit)["engine"] == previous else "user"
    return (None, "user") if fell_back(job) else (previous, "resume")


@dataclass
class Capacity:
    """잠금을 잡은 시점의 자리 수. 답을 기다리는 일도 대화·작업 구역은 계속 점유한다."""
    limit: int
    full: bool
    busy: dict = field(default_factory=dict)
    threads: set = field(default_factory=set)
    code: set = field(default_factory=set)
    has_quick: bool = False

    @classmethod
    def capture(cls, active, held, limit):
        used = len(active) - len(held.intersection(active))
        slots = cls(limit, used >= limit or len(active) >= max(2, 2 * limit))
        for jid, item in active.items():
            if jid not in held:
                name = item.get("engine")
                slots.busy[name] = slots.busy.get(name, 0) + 1
            if item.get("thread") is not None:
                slots.threads.add(item["thread"])
            zones = item.get("code") or ()
            slots.code.update(zones)
            if item.get("quick"):
                slots.has_quick = True
        return slots

    def wait(self, quick, ram):
        if not self.full or (quick and self.limit >= 2 and not self.has_quick):
            return None
        if self.limit <= 0:
            return "램이 여유로워지면 시작"
        if ram == "warn":
            return "램이 모자라 한 번에 하나씩 진행"
        return "앞의 일이 끝나면 시작"


@dataclass
class Reservations:
    """한 바퀴에서 먼저 기다린 일. 같은 대화는 즉시, 같은 구역은 오래 밀린 뒤부터 보호한다."""
    since: dict
    patience: float
    threads: set = field(default_factory=set)
    code: set = field(default_factory=set)

    def reserve(self, jid, tid, scope, now):
        if tid is not None:
            self.threads.add(tid)
        if scope and now - self.since.setdefault(jid, now) >= self.patience:
            self.code.update(scope)

    def conflict(self, slots, tid, scope):
        if tid is not None and (tid in slots.threads or tid in self.threads):
            return "같은 스레드 앞 일이 끝나면 시작"
        if scope and zones_clash(scope, slots.code | self.code):
            return "plop 고치는 앞 일이 끝나면 시작" if scope[0].startswith("plop") else "같은 프로젝트 코드를 고치는 중"
        return None
