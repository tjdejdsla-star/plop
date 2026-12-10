"""judge-1210 결과 첫 줄의 plop 판단 한 줄.

일한 AI 가 끝맺는 줄에 "판단: 종류 | 한 문장" 을 적으면(더 나은 길·득실·위험이 뚜렷할 때만, 대부분의 일엔 없음)
보고(jobs.report)에 judge {kind, label, text} 로 담아 끝남 카드(state.done[].report.judge)와 일 자세히(/jobs/:id report.judge)로 내보낸다.

- 묻지 않고 짚기만 한다: "~할까요/~하세요" 꼴은 서술로 바꾸고, 바꿀 수 없으면 버린다.
- 빈말("특별한 위험은 없어요", "잘 됐어요")·요약과 같은 말·영어 글은 버린다. 같은 말이 '더 알아둘 것'에도 있으면 그 줄을 뺀다.
- 일 지시문에는 outgate.prompt_rule 을 감싸 한 덩이를 덧붙인다(prompts/work.md 는 고치지 않음, 끄면 지시도 같이 빠짐).
- 끄기: config "judge": {"off": true}
"""
import oops  # c1-1210
import json
import re

try:   # 설정 한 칸 읽기는 config.section 하나로 (모듈마다 같은 _conf 를 따로 두지 않음)
    from config import section as _section
except Exception:
    def _section(name):
        return {}

V = 1
KINDS = {"better": "더 나은 길", "trade": "득실", "risk": "위험"}
_KIND_WORDS = [
    ("better", re.compile(r"더\s*나은\s*(길|방법|도구)|나은\s*길|대안|better", re.I)),
    ("trade", re.compile(r"득실|얻고\s*잃|맞바꿈|trade", re.I)),
    ("risk", re.compile(r"위험|주의|조심|risk", re.I)),
]
MAX_LEN = 110

# 빈말: 판단할 것이 없다는 말
_EMPTY = re.compile(r"^\s*(없음|없어요|없습니다|해당\s*없음|-|특이\s*사항\s*없음)\s*[.]?\s*$|"
                    r"(특별한|별다른|큰)\s*(위험|문제|득실|대안|주의할\s*점)[은는이가]?\s*(없|딱히)|"
                    r"^\s*(잘|무사히|문제\s*없이)\s*(됐|되었|끝났|마쳤)", re.I)
# 묻거나 권하는 꼴 (판단은 짚기만 한다)
_ASK_TAIL = re.compile(r"(까요|하시겠어요|원하시면[^.]*|하세요|해\s*보세요|하시길\s*바라요|권해요|추천해요)\s*[.!]?\s*$|\?\s*$")


def _conf():
    return _section("judge")


def on():
    return not _conf().get("off")


def _norm(s):
    return re.sub(r"[\s.,·!?~'\"()\[\]…-]+", "", str(s or "")).lower()


def _clean_text(s, lv="easy"):
    s = " ".join(str(s or "").split()).strip(" -")
    try:
        import readable
        s = readable.one_line(s, lv == "pro")
    except Exception:
        s = re.sub(r"[`*#>|]+", "", s)
    try:
        import outgate
        s = outgate.fix_brand(s)
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import voice
        s = voice.say(s)
    except Exception as _oops_e:
        oops.note(_oops_e)
    s = " ".join(str(s or "").split())
    if _ASK_TAIL.search(s):
        return ""   # 권하는 말은 판단이 아니다(시키지 않은 일 제안 금지 규칙)
    if len(s) > MAX_LEN:
        cut = s[:MAX_LEN]
        end = max(cut.rfind(". "), cut.rfind("요 "), cut.rfind("요."))
        s = cut[:end + 2].strip() if end > 40 else cut[:MAX_LEN - 1].rstrip() + "…"
    return s


def _kind_of(head, text):
    h = str(head or "")
    for k, rx in _KIND_WORDS:
        if rx.search(h):
            return k
    for k, rx in _KIND_WORDS:
        if rx.search(text):
            return k
    return "better" if re.search(r"(쓰면|하면)\s*더|이미\s*있", text) else "risk"


def parse(text, lv="easy", head_line="", more=None):
    """마지막 답의 '판단:' 줄(마지막 것 하나) → {kind,label,text} 또는 None."""
    rx = re.compile(r"^\s*판단\s*[:：]\s*(.+)$", re.M)
    raws = [m.strip() for m in rx.findall(text or "") if m.strip()]
    if not raws:
        return None
    raw = raws[-1]
    if _EMPTY.search(raw):
        return None
    kind_part, sep, body = raw.partition("|")
    if not sep:
        m = re.match(r"^\s*(더\s*나은\s*길|득실|위험)\s*[:：-]\s*(.+)$", raw)
        kind_part, body = (m.group(1), m.group(2)) if m else ("", raw)
    t = _clean_text(body, lv)
    if not t or _EMPTY.search(t) or len(t) < 8:
        return None
    try:
        import outgate
        if outgate.not_korean(t, short=True):
            return None
    except Exception as _oops_e:
        oops.note(_oops_e)
    if head_line and (_norm(t) == _norm(head_line) or (len(_norm(t)) > 12 and _norm(t) in _norm(head_line))):
        return None
    k = _kind_of(kind_part, t)
    return {"kind": k, "label": KINDS[k], "text": t}


def apply(out, text, lv="easy"):
    """outgate.gate 결과(out)에 judge 를 얹는다. 같은 말인 '더 알아둘 것' 줄은 뺀다."""
    if not on() or not isinstance(out, dict):
        return out
    j = parse(text, lv, out.get("head") or "", out.get("more"))
    if not j:
        out.pop("judge", None)
        return out
    out["judge"] = j
    if out.get("more"):
        n = _norm(j["text"])
        keep = [m for m in out["more"] if not (_norm(m) == n or (len(n) > 12 and (n in _norm(m) or _norm(m) in n)))]
        if keep:
            out["more"] = keep
        else:
            out.pop("more", None)
    return out


RULE = """판단: (종류: 더 나은 길 | 득실 | 위험 가운데 하나) | (한 문장, 60자 안팎, 해요체)
  이 일을 하며 plop 이 스스로 내린 판단 한 줄이다. 결과 화면 맨 위에 보인다. 아래 셋 가운데 하나가 뚜렷할 때만 가장 중요한 하나를 적고, 아니면 이 줄을 쓰지 않는다(대부분의 일에는 없다. 칸을 채우려고 쓰지 않는다).
  - 더 나은 길: 맡긴 방법보다 분명히 나은 방법이나 이미 있는 도구·기능이 있었다. 무엇이 왜 나은지.
  - 득실: 이렇게 하면서 얻은 것과 내준 것이 갈린다. 무엇을 얻고 무엇을 내줬는지.
  - 위험: 이 결과를 그대로 쓰면 생길 수 있는 문제. 무엇이 언제 문제가 되는지.
  묻거나 권하지 않고 사실로 짚기만 한다("~할까요", "~하세요", "원하시면" 금지). 시키지 않은 일을 해 주겠다는 말이 아니다. 요약·더 알아둘 것·못 한 것과 같은 말을 되풀이하지 않는다. 더 나은 길이 plop 이 그대로 할 수 있는 일이면 '다음:' 단추로도 적는다."""


def prompt_extra():
    return ("\n" + RULE) if on() else ""


def install(srv):
    """srv: server 모듈. memo 뒤(맨 끝)에서 부른다. outgate.gate·prompt_rule·END_KEYS 와 store 보고 칸을 감싼다."""
    import sys
    import outgate
    import store as store_mod
    err = lambda e: sys.stderr.write("[hub] judge: %s %s\n" % (type(e).__name__, str(e)[:160]))

    if "판단" not in outgate.END_KEYS:   # AI 마지막 말(said)에서 '판단:' 줄을 뺀다
        outgate.END_KEYS = outgate.END_KEYS[:-1] + "|판단)"

    raw_gate = outgate.gate

    def gate(text, *a, **kw):
        out = raw_gate(text, *a, **kw)
        try:
            apply(out, text, out.get("level") or "easy")
        except Exception as e:
            err(e)
        return out
    gate._judge = True
    if not getattr(raw_gate, "_judge", False):
        outgate.gate = gate

    raw_rule = outgate.prompt_rule

    def prompt_rule(*a, **kw):
        return raw_rule(*a, **kw) + prompt_extra()
    prompt_rule._judge = True
    if not getattr(raw_rule, "_judge", False):
        outgate.prompt_rule = prompt_rule

    def _judge_of(s):
        try:
            d = json.loads(s) if s else {}
            j = d.get("judge") if isinstance(d, dict) else None
            return j if isinstance(j, dict) and j.get("text") and on() else None
        except (ValueError, TypeError):
            return None

    raw_full, raw_card = store_mod._report_full, store_mod._report_card

    def report_full(s):
        out = raw_full(s)
        if out:
            j = _judge_of(s)
            if j:
                out["judge"] = j
        return out

    def report_card(s):
        out = raw_card(s)
        if out:
            j = _judge_of(s)
            if j:
                out["judge"] = j
        return out
    report_full._judge = report_card._judge = True
    if not getattr(raw_full, "_judge", False):
        store_mod._report_full = report_full
    if not getattr(raw_card, "_judge", False):
        store_mod._report_card = report_card
