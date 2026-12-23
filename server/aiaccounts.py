"""Mac의 구독 계정. 로그인 · 확인 · 작업은 같은 격리 환경을 쓴다."""
from __future__ import annotations
import oops

import copy
import os
import re
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor

import config
import detect
import engines

# 기존 Claude 전용 요청은 그대로 처리한다. 새 화면은 provider를 명시한다.
PROVIDERS = {
    "claude": ("Claude", "claude_code", ["auth", "login", "--claudeai"], ["auth", "status"]),
    "codex": ("Codex", "codex", ["login"], ["login", "status"]),
    "gemini": ("Gemini", "agy", ["login"], ["login", "--status"]),
}
SAY = "한도를 다 쓰면 다음 계정으로 넘겨요."
_lock = threading.RLock()
_cache = {}
_pending = set()
_probes = ThreadPoolExecutor(max_workers=4, thread_name_prefix="account-state")


def _accounts():
    providers = {v[1]: k for k, v in PROVIDERS.items()}
    return {name: "gemini" if _gemini_api(c) else providers[c["type"]] for name, c in engines.confs().items()
            if not c.get("off") and re.fullmatch(r"[A-Za-z0-9_-]{1,40}", name)
            and (_gemini_api(c) or (c.get("type") in providers and not c.get("use_api_key")
                 and (name in PROVIDERS or c.get("profile"))))}


def _gemini_api(c):
    return c.get("type") == "openai" and c.get("base_url", "").rstrip("/") == "https://generativelanguage.googleapis.com/v1beta/openai"


def _names(provider):
    return [n for n, p in _accounts().items() if p == provider]


def _launch(name, status):
    provider = _accounts()[name]
    engine = engines.get(name)
    if _gemini_api(engine.conf):
        raise ValueError("API 키 계정은 로그인 창을 쓰지 않아요. 키 보관소에서 키를 확인해 주세요.")
    binary = engine.bin()
    if not binary:
        raise ValueError("설정에서 %s 설치를 먼저 마쳐 주세요." % PROVIDERS[provider][0])
    env = engine.env(None)
    env["PATH"] = detect._env()["PATH"]
    if engine.conf.get("profile") and not config.profile_dir(engine.conf):
        raise ValueError("계정 저장 위치를 확인해 주세요.")
    return [binary] + PROVIDERS[provider][3 if status else 2], env


@oops.give('unknown', ValueError, OSError, KeyError, subprocess.SubprocessError)
def _status(name, run=None):
    c = engines.confs()[name]
    if _gemini_api(c):
        import keybox
        return "ready" if keybox.has(c.get("key") or c.get("key_file")) else "unknown"
    cmd, env = _launch(name, True)
    r = (run or subprocess.run)(cmd, stdin=subprocess.DEVNULL, capture_output=True, text=True,
                               timeout=8, env=env, cwd=os.path.expanduser("~"))
    out = (r.stdout or "") + (r.stderr or "")
    provider = _accounts()[name]
    if provider == "claude":
        m = re.search(r'"loggedIn"\s*:\s*(true|false)', out)
        return ("ready" if m.group(1) == "true" else "login") if m else "unknown"
    if provider == "codex":
        if "not logged in" in out.lower():
            return "login"
        return "ready" if r.returncode == 0 and "logged in" in out.lower() else "unknown"
    return {0: "ready", 1: "login"}.get(r.returncode, "unknown")


def listing(fresh=False, run=None, provider="claude"):
    if provider != "all" and provider not in PROVIDERS:
        raise ValueError("지원하는 AI를 골라 주세요.")
    with _lock:
        accounts = _accounts()
        names = [n for n,p in accounts.items() if provider in ("all",p)]
        confs = engines.confs()
        roles = config.get()["roles"]
        order = [config._ref(r)["engine"] for refs in roles.values() for r in refs]
        jobs = {}
        for n in names:
            old = _cache.get(n)
            if not old or old[0].done() and (fresh or time.monotonic()-old[1] > 45):
                _cache[n] = (_probes.submit(_status, n, run), time.monotonic())
            jobs[n] = _cache[n][0]
    items = []
    for n in names:
        p, c = accounts[n], confs[n]
        items.append({"name": n, "provider": p, "label": c.get("label") or (PROVIDERS[p][0] if n==p else n),
                      "main": n == p or (not c.get("profile") and not _gemini_api(c)), "state": jobs[n].result(),
                      "auth": "api_key" if _gemini_api(c) else "login",
                      "preferred": n == next((e for e in order if accounts.get(e)==p), None),
                      "enabled": n in order})
    return {"items": items, "say": SAY if provider=="claude" and len(items)>1 else ""}


def _finish_login(name, process):
    try:
        detect._reap(process, 15*60)
    finally:
        with _lock:
            _pending.discard(name)
            _cache.pop(name, None)


def login(name, popen=None):
    with _lock:
        cmd, env = _launch(name, False)
        if name in _pending:
            raise ValueError("Mac에서 열린 로그인 창을 확인해 주세요.")
        try:
            p = (popen or subprocess.Popen)(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                           stderr=subprocess.DEVNULL, env=env,
                                           cwd=os.path.expanduser("~"), start_new_session=True)
        except OSError:
            raise ValueError("Mac에서 로그인 창을 열지 못했어요. 설치 상태를 확인해 주세요.") from None
        _pending.add(name)
        _cache.pop(name, None)
        threading.Thread(target=_finish_login, args=(name,p), daemon=True).start()
    return {"ok": True, "name": name, "say": "Mac에서 로그인한 뒤 새로고침을 눌러 주세요."}


def _label(raw):
    return " ".join(str(raw or "").split())[:20]


def add(label=None, popen=None, provider=None):
    legacy = provider is None
    provider = "claude" if legacy else provider
    if provider not in PROVIDERS:
        raise ValueError("지원하는 AI를 골라 주세요.")
    title, kind = PROVIDERS[provider][:2]
    with _lock, config._lock:
        engs = copy.deepcopy(config.get()["engines"])
        n = 2
        while "%s-%d" % (provider, n) in engs:
            n += 1
        name = "%s-%d" % (provider,n)
        lab = _label(label) or "%s %d" % (title,n)
        if any(lab == (engines.confs()[x].get("label") or (title if x==provider else x)) for x in _names(provider)):
            raise ValueError("같은 이름의 계정이 있어요. 다른 이름을 적어 주세요.")
        engs[name] = {"type":kind, "profile":name, "label":lab}
        if not legacy:
            engs[name]["account_pending"] = True
        if provider == "gemini":
            engs[name]["profile_mode"] = "home"
        patch = {"engines":engs}
        if legacy:
            roles = copy.deepcopy(config.get()["roles"])
            for refs in roles.values():
                slots = [i for i,r in enumerate(refs) if config._ref(r)["engine"] in _names(provider)]
                if slots:
                    refs.insert(slots[-1]+1, dict(config._ref(refs[slots[-1]]), engine=name))
            patch["roles"] = roles
        config.save(patch)
    out = {"ok":True, "name":name, "label":lab}
    try:
        out.update(login(name, popen))
    except ValueError as e:
        out["say"] = str(e)
    if legacy:
        out["say"] += " " + SAY
    return out


def select(name):
    # 연결 확인은 쓰기 잠금 밖에서 한다. 완료 시 여전히 활성 상태인 계정만 반영한다.
    provider = _accounts()[name]
    if _status(name) != "ready":
        raise ValueError("아직 연결을 확인하지 못했어요. Mac에서 로그인한 뒤 다시 눌러 주세요.")
    with _lock, config._lock:
        family = _names(provider)
        if name not in family:
            raise KeyError(name)
        roles = {}
        changed = False
        for role, refs in config.get()["roles"].items():
            rows, models = [], set()
            for ref in refs:
                r = config._ref(ref)
                if r["engine"] in family:
                    changed = True
                    if _gemini_api(engines.confs()[name]):
                        r = dict(r, model="")
                    if r["model"] in models:
                        continue
                    models.add(r["model"])
                    r = dict(r, engine=name)
                rows.append(r)
            roles[role] = rows
        if not changed:
            raise ValueError("쓸 AI에서 이 서비스를 먼저 켜 주세요.")
        engs = copy.deepcopy(config.get()["engines"])
        if name in engs:
            engs[name].pop("account_pending", None)
        config.save({"roles":roles, "engines":engs})
        _cache.pop(name,None)
    return {"ok":True, "name":name, "say":"다음 일부터 이 계정으로 맡겨요."}


def remove(name):
    with _lock, config._lock:
        if name in PROVIDERS or name not in _accounts():
            raise KeyError(name)
        engs = copy.deepcopy(config.get()["engines"])
        if not engs[name].get("profile") and not _gemini_api(engs[name]):
            raise KeyError(name)
        roles = {}
        for role, refs in config.get()["roles"].items():
            keep = [x for x in refs if config._ref(x)["engine"] != name]
            if refs and not keep:
                raise ValueError("이 역할을 맡을 다른 계정으로 먼저 전환해 주세요.")
            roles[role] = keep
        engs[name]["off"] = True
        config.save({"roles":roles, "engines":engs})
        _cache.pop(name,None)
    return {"ok":True, "name":name, "say":"목록에서 뺐어요. Mac의 로그인 자료는 남아 있어요."}


def order(names):
    cfg = config
    cl = _names("claude")
    names = [n for n in (names or []) if n in cl]
    if sorted(names) != sorted(cl):
        raise ValueError("Claude 계정을 모두 차례대로 적어 주세요: %s" % ", ".join(cl))
    roles = {}
    for role, refs in cfg.get()["roles"].items():
        refs = list(refs)
        slots = [i for i, x in enumerate(refs) if cfg._ref(x)["engine"] in cl]
        if slots:
            got = {cfg._ref(refs[i])["engine"]: refs[i] for i in slots}
            model = cfg._ref(refs[slots[0]])["model"]
            seq = [got.get(n) or (n + (":" + model if model else "")) for n in names if n in got]
            for i, v in zip(slots, seq):
                refs[i] = v
        roles[role] = refs
    cfg.save({"roles": roles})
    _cache.clear()
    return {"ok": True, "names": names}


def install(srv):
    Bad = srv.Bad

    def guard(fn):
        def r(h, qs, *g):
            try:
                return fn(h, *g)
            except KeyError:
                raise Bad(404, "그런 계정이 없어요.")
            except ValueError as e:
                raise Bad(400, str(e))
        return r

    def create(h):
        body = h.body() or {}
        provider = body.get("provider")
        if provider is not None and not isinstance(provider, str):
            raise ValueError("지원하는 AI를 골라 주세요.")
        if body.get("auth") == "api_key":
            if provider != "gemini":
                raise ValueError("Gemini 계정을 골라 주세요.")
            if not h.keybox_can_write():
                raise Bad(403, "키 등록은 Mac에서 하거나 바깥 로그인 확인을 켠 뒤 해 주세요.")
            import keybox
            from tools.account_mgr import register_gemini
            try:
                with _lock:
                    return register_gemini(body.get("api_key"), _label(body.get("label")), in_server=True)
            except keybox.KeyboxError as e:
                raise Bad(400, str(e))
        if body.get("api_key") or body.get("auth") not in (None, "login"):
            raise ValueError("등록 방식을 다시 골라 주세요.")
        return add(body.get("label"), provider=provider)

    def listed(h, qs, *g):
        every = (qs.get("provider") or [""])[0] == "all"
        out = listing(fresh=(qs.get("fresh") or ["0"])[0] == "1", provider="all" if every else "claude")
        if every:  # 설정의 '계정' 목록은 Google 계정도 함께 보여 준다. 토큰은 내보내지 않는다.
            import direct, direct_google
            try:
                direct._local(h, Bad)
                local = True
            except Exception:
                local = False
            try:
                st = direct_google.status()
                rows = st["accounts"] if local else [  # Mac 밖에서는 주소·uid 없이 별칭과 기능만
                    {k: a[k] for k in ("label", "services", "default", "stale")} for a in st["accounts"]]
                out["google"] = {"registered": st["registered"], "accounts": rows, "pending": st["pending"], "local": local,
                                 "last": st["last"] if local or not st["last"] else {"state": st["last"]["state"]}}
                if local:   # 안내 글에는 주소가 들어갈 수 있어 Mac 밖으로 내보내지 않는다.
                    out["google"]["message"] = st["message"]
            except direct_google.Problem as e:
                out["google"] = {"registered": False, "accounts": [], "error": str(e), "local": local}
        return out

    srv.ROUTES += [
        (r"/engines/accounts", "GET", listed),
        (r"/engines/accounts", "POST", guard(create)),
        (r"/engines/accounts/order", "POST", guard(lambda h: order((h.body() or {}).get("names")))),
        (r"/engines/accounts/([A-Za-z0-9_-]+)/select", "POST", guard(lambda h, n: select(n))),
        (r"/engines/accounts/([A-Za-z0-9_-]+)/login", "POST", guard(lambda h, n: login(n))),
        (r"/engines/accounts/([A-Za-z0-9_-]+)/remove", "POST", guard(lambda h, n: remove(n))),
    ]
    return True
