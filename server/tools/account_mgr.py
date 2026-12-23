#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plop 다중 계정 관리 도구 (초보자용).

각 계정의 OAuth 로그인 정보를 data/secrets/profiles/<이름>/ (권한 0700)에 격리 저장하고,
config.json 에 엔진과 자동 전환 순서를 안전하게 등록합니다.
"""
from __future__ import annotations
import copy, json, os, re, sqlite3, subprocess, sys, time

PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)

import config, engines, oldnames

DATA = config.DATA
CFG_PATH = config.PATH
DB_PATH = oldnames.db(DATA)


def _load_raw_cfg():
    try:
        with open(CFG_PATH, "r", encoding="utf-8") as f:
            return json.load(f)
    except OSError:
        return {}


def _save_raw_cfg(d):
    tmp = CFG_PATH + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, indent=2)
        f.write("\n")
    os.replace(tmp, CFG_PATH)
    try:
        os.chmod(CFG_PATH, 0o600)
    except OSError:
        pass
    config.reload()


def _next_name(prefix):
    confs = engines.confs()
    n = 2
    while f"{prefix}_{n}" in confs:
        n += 1
    return f"{prefix}_{n}"


def _insert_role(lst, eng_name, model="", after_prefix=None):
    def _ename(x):
        return x.get("engine") if isinstance(x, dict) else str(x).partition(":")[0].strip()

    if any(_ename(x) == eng_name for x in lst):
        return lst
    item = {"engine": eng_name, "model": model} if (lst and isinstance(lst[0], dict)) else (f"{eng_name}:{model}" if model else eng_name)
    # 같은 계열(claude_* 또는 gemini_*) 바로 뒤에 삽입, 없으면 local 앞, 그것도 없으면 맨 뒤
    idx = None
    if after_prefix:
        for i, x in enumerate(lst):
            en = _ename(x)
            if en == after_prefix or en.startswith(after_prefix + "_"):
                idx = i + 1
    if idx is None:
        for i, x in enumerate(lst):
            if _ename(x) == "local":
                idx = i
                break
    if idx is None:
        lst.append(item)
    else:
        lst.insert(idx, item)
    return lst


def _register_engine(name, conf, after_prefix, talk_model="", plan_model=""):
    with config._lock:
        raw = _load_raw_cfg()
        engs = raw.setdefault("engines", {})
        engs[name] = conf
        roles = raw.setdefault("roles", {})
        # 파일에 생략되거나 빈 역할도 실행 중에는 기본 순서가 있다. 그 순서를 보존한다.
        effective = config.get()["roles"]
        for role, model in (("plan", plan_model), ("talk", talk_model), ("work", "")):
            current = copy.deepcopy(effective[role])
            roles[role] = _insert_role(current, name, model, after_prefix)
        _save_raw_cfg(raw)


def _clear_cool(target=None):
    if not os.path.exists(DB_PATH):
        return
    conn = sqlite3.connect(DB_PATH)
    for k in ("engine_cool", "ai_usage"):
        r = conn.execute("SELECT v FROM kv WHERE k=?", (k,)).fetchone()
        if not r:
            continue
        d = json.loads(r[0])
        if target is None:
            d = {}
        else:
            d.pop(target, None)
        conn.execute("UPDATE kv SET v=? WHERE k=?", (json.dumps(d, ensure_ascii=False), k))
    conn.execute("DELETE FROM kv WHERE k=?", ("limit_wait",))
    conn.commit()
    conn.close()


def show_status():
    print("\n================ 등록된 AI 계정 현황 ================")
    confs = engines.confs()
    cool = {}
    if os.path.exists(DB_PATH):
        conn = sqlite3.connect(DB_PATH)
        r = conn.execute("SELECT v FROM kv WHERE k='engine_cool'").fetchone()
        if r:
            cool = json.loads(r[0])
        conn.close()
    now = time.time()
    for name, c in confs.items():
        if c.get("type") not in ("claude_code", "agy", "openai"):
            continue
        prof = c.get("profile") or "(기본 Mac 계정)"
        lbl = c.get("label") or name
        c_until = cool.get(name, 0)
        c_txt = f"쿨다운 중 (~{time.strftime('%m/%d %H:%M', time.localtime(c_until))})" if c_until > now else "사용 가능"
        print(f"  - {name:12s} | {lbl:12s} | 프로필: {prof:16s} | {c_txt}")
    raw = _load_raw_cfg()
    print("\n현재 자동 전환 순서 (roles):")
    for rname in ("talk", "work", "plan"):
        items = raw.get("roles", {}).get(rname, [])
        names = [(x.get("engine") if isinstance(x, dict) else str(x).partition(":")[0]) for x in items]
        print(f"  - {rname:4s}: " + " → ".join(names))
    print("=====================================================\n")


def add_claude():
    default_name = _next_name("claude")
    name = input(f"\n새 Claude 계정 이름 (엔터 누르면 '{default_name}'): ").strip() or default_name
    if not re.match(r"^[A-Za-z0-9_-]{1,40}$", name):
        print("영문·숫자·밑줄(_)·하이픈(-)만 쓸 수 있어요.")
        return
    label = input(f"화면에 표시할 이름 (엔터 누르면 'Claude ({name})'): ").strip() or f"Claude ({name})"
    conf = {"type": "claude_code", "label": label, "profile": name}
    pdir = config.profile_dir(conf)
    print(f"\n보안 프로필 폴더를 만들었어요 (권한 0700): {pdir}")
    print("잠시 뒤 Claude CLI 가 열립니다. 열리면 `/login` 을 입력해 새 계정으로 로그인한 뒤 `/exit` 로 나오세요.")
    input("준비되면 엔터를 누르세요... ")
    env = dict(os.environ)
    for k in ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL"):
        env.pop(k, None)
    env["CLAUDE_CONFIG_DIR"] = pdir
    eng = engines.TYPES["claude_code"](name, conf)
    b = eng.bin()
    if not b:
        print("이 Mac 에서 claude 실행 파일을 찾지 못했어요.")
        return
    subprocess.run([b], env=env)
    _register_engine(name, conf, after_prefix="claude", talk_model="sonnet", plan_model="sonnet")
    _clear_cool(name)
    print(f"\n✅ '{name}' 계정을 등록하고 자동 전환 순서에 넣었어요!")


def _save_key(name, api_key, *, in_server=False):
    """vault-1210: 새 API 키는 plop 키 보관소(열쇠고리)에 맡긴다. plop 서버가 꺼져 있거나 보관소를 못 쓰면 예전처럼 data/secrets/ 파일로.
    돌려주는 것: (설정에 적을 칸, 사람에게 보일 자리 글)."""
    if in_server:
        import keybox
        keybox.put(name, api_key, hosts=["generativelanguage.googleapis.com"])
        return {"key": name}, "plop 키 보관소(Mac 키체인)"
    import json as _json
    import urllib.request as _ur
    try:
        port = int(open(os.path.join(DATA, "port")).read().strip())
        req = _ur.Request("http://127.0.0.1:%d/keybox" % port, data=_json.dumps({"action": "put", "name": name, "value": api_key}).encode(),
                          headers={"Content-Type": "application/json"})
        with _ur.urlopen(req, timeout=20) as r:
            if _json.loads(r.read().decode()).get("ok"):
                return {"key": name}, "plop 키 보관소(Mac 키체인)"
    except Exception:
        pass
    sec_dir = os.path.join(DATA, "secrets")
    os.makedirs(sec_dir, mode=0o700, exist_ok=True)
    try:
        os.chmod(sec_dir, 0o700)
    except OSError:
        pass
    key_file = f"{name}.key"
    key_path = os.path.join(sec_dir, key_file)
    with open(key_path, "w", encoding="utf-8") as f:
        f.write(api_key + "\n")
    os.chmod(key_path, 0o600)
    print("[알림] plop 서버에 닿지 못해 키를 파일로 두었어요. plop 이 켜진 뒤 설정 > 키 보관소에서 '옛 키 파일 옮기기'를 눌러 주세요.")
    return {"key_file": key_file}, f"보안 파일(권한 0600: data/secrets/{key_file})"


def register_gemini(api_key, label="", name=None, model="gemini-2.5-flash", *, in_server=False):
    """터미널과 계정 화면이 함께 쓰는 등록 경로. 서버에서는 파일로 우회하지 않는다."""
    if not isinstance(api_key, str) or not api_key.strip() or len(api_key) > 4096 or any(c.isspace() for c in api_key.strip()):
        raise ValueError("Google AI Studio API 키를 붙여 넣어 주세요.")
    with config._lock:
        name = name or _next_name("gemini_api")
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,40}", name) or name in engines.confs():
            raise ValueError("이미 쓰는 계정 이름이거나 사용할 수 없는 이름이에요.")
        import keybox
        while keybox.has(name):
            name = name[:32] + "_" + str(time.time_ns())[-6:]
        keyconf, where = _save_key(name, api_key.strip(), in_server=in_server)
        conf = dict(type="openai", base_url="https://generativelanguage.googleapis.com/v1beta/openai",
                    model=model, label=label or f"Gemini API ({name})", **keyconf)
        _register_engine(name, conf, after_prefix="gemini")
    _clear_cool(name)
    return {"ok": True, "name": name, "where": where, "say": "Gemini API 키를 보관하고 계정을 등록했어요."}


def add_gemini():
    default_name = _next_name("gemini_api")
    print("\n[안내] agy CLI 는 macOS 키체인에 단일 계정만 저장하므로, 추가 Gemini 계정은 API 키로 연결해요.")
    print("       키 발급: https://aistudio.google.com/apikey")
    name = input(f"새 Gemini API 계정 이름 (엔터 누르면 '{default_name}'): ").strip() or default_name
    if not re.match(r"^[A-Za-z0-9_-]{1,40}$", name):
        print("영문·숫자·밑줄(_)·하이픈(-)만 쓸 수 있어요.")
        return
    label = input(f"화면에 표시할 이름 (엔터 누르면 'Gemini API ({name})'): ").strip() or f"Gemini API ({name})"
    api_key = input("Google AI Studio API 키를 붙여 넣고 엔터: ").strip()
    if not api_key:
        print("API 키가 비어 있어 취소했어요.")
        return
    model = input("기본 모델 이름 (엔터 누르면 'gemini-2.5-flash'): ").strip() or "gemini-2.5-flash"
    try:
        result = register_gemini(api_key, label, name, model)
        print(result["say"])
    except ValueError as e:
        print(str(e))


def relogin():
    show_status()
    name = input("다시 로그인할 계정 이름(예: claude_2, gemini_2): ").strip()
    c = engines.confs().get(name)
    if not c or c.get("type") not in ("claude_code", "agy"):
        print("등록된 Claude 또는 Gemini 계정이 아니에요.")
        return
    eng = engines.get(name)
    b = eng.bin()
    if not b:
        print("실행 파일을 찾지 못했어요.")
        return
    env = eng.env(None)
    if c["type"] == "claude_code":
        print("Claude 가 열리면 `/login` 으로 다시 로그인한 뒤 `/exit` 로 나오세요.")
        subprocess.run([b], env=env)
    else:
        print("agy 가 열리면 로그인 안내를 따르거나 `/login` 입력 후, 완료되면 `/exit` 또는 Ctrl+C 로 나오세요.")
        subprocess.run([b], env=env)
    _clear_cool(name)
    print(f"✅ '{name}' 다시 로그인 및 쿨다운 초기화를 마쳤어요.")


def restart_plop():
    _clear_cool(None)
    label = str(config.get().get("launchd_label") or "app.plop.server")
    print(f"\nplop 서버({label})를 다시 켜는 중...")
    r = subprocess.run(["launchctl", "kickstart", "-k", f"gui/{os.getuid()}/{label}"])
    if r.returncode == 0:
        print("✅ plop 서버를 다시 켰고, 모든 쿨다운·상시 프로세스를 초기화했어요!")
    else:
        print("launchctl 로 재시작하지 못했어요. 수동으로 server.py 를 껐다 켜 주세요.")


def add_claude_api():
    default_name = "claude_api" if "claude_api" not in engines.confs() else _next_name("claude_api")
    print("\n[안내] Anthropic Console 에서 발급한 Claude API 키(sk-ant-...)를 등록합니다.")
    print("       키 발급: https://console.anthropic.com/settings/keys")
    print("       구독 한도와 별개로 쓴 만큼만 결제되며, Claude Code 의 모든 작업 도구를 그대로 쓸 수 있어요.")
    name = input(f"새 Claude API 엔진 이름 (엔터 누르면 '{default_name}'): ").strip() or default_name
    if not re.match(r"^[A-Za-z0-9_-]{1,40}$", name):
        print("영문·숫자·밑줄(_)·하이픈(-)만 쓸 수 있어요.")
        return
    label = input("화면에 표시할 이름 (엔터 누르면 'Claude API'): ").strip() or "Claude API"
    api_key = input("Anthropic API 키(sk-ant-...)를 붙여 넣고 엔터: ").strip()
    if not api_key:
        print("API 키가 비어 있어 취소했어요.")
        return
    print("\n작업(work)에서 언제 쓸까요?")
    print("  1. 구독 한도가 찼을 때 자동 백업 (추천: 기본은 무료/구독 먼저 사용)")
    print("  2. 기본 작업용 1순위로 바로 사용")
    prio = input("번호 입력 (엔터 누르면 1): ").strip() or "1"
    keyconf, where = _save_key(name, api_key)
    conf = dict({
        "type": "claude_code",
        "label": label,
        "use_api_key": True,
        "warm": False,
    }, **keyconf)
    raw = _load_raw_cfg()
    raw.setdefault("engines", {})[name] = conf
    roles = raw.setdefault("roles", {})
    work = list(roles.get("work") or [])
    def _ename(x):
        return x.get("engine") if isinstance(x, dict) else str(x).partition(":")[0].strip()
    work = [x for x in work if _ename(x) != name]
    item = {"engine": name, "model": ""} if (work and isinstance(work[0], dict)) else name
    if prio == "2":
        work.insert(0, item)
    else:
        work.append(item)
    roles["work"] = work
    roles["plan"] = _insert_role(list(roles.get("plan") or []), name, "sonnet", after_prefix="claude")
    _save_raw_cfg(raw)
    _clear_cool(name)
    pos = "1순위(기본 작업용)" if prio == "2" else "백업(구독 한도 초과 시 자동 전환)"
    print(f"\n✅ '{name}' Claude API 키를 {where}에 맡기고 작업 순서({pos})에 넣었어요!")
    print("   적용하려면 메뉴에서 4번(plop 서버 다시 켜기)을 실행해 주세요.")


def main():
    while True:
        show_status()
        print("무엇을 할까요?")
        print("  1. Claude 계정 추가하기 (구독)")
        print("  2. Gemini 추가 계정(API 키) 등록하기")
        print("  3. 기존 계정 다시 로그인하기")
        print("  4. 쿨다운(한도 대기) 모두 풀고 plop 서버 다시 켜기")
        print("  5. Claude API 키 등록하기 (종량제 작업용)")
        print("  0. 끝내기")
        sel = input("\n번호 입력: ").strip()
        if sel == "1":
            add_claude()
        elif sel == "2":
            add_gemini()
        elif sel == "3":
            relogin()
        elif sel == "4":
            restart_plop()
        elif sel == "5":
            add_claude_api()
        elif sel == "0":
            print("마칩니다.")
            return
        else:
            print("0~5 중에서 골라 주세요.")


if __name__ == "__main__":
    main()
