# -*- coding: utf-8 -*-
"""Skill++ 라우팅 인식 이름·설명 자동 정제 (플롭-499 · arXiv 2611.00544v1).

새 스킬·기능·프로젝트를 추가할 때, 기존 항목의 본문과 설명은 전혀 건드리지 않고
수정 전 원본 기록(H_{t-1})만 읽어 새 항목의 이름과 설명만 세 가지 규칙으로 정제한다.

1. 설명 차별화 (g_t, d_hat):
   원본 기록 H_{t-1}에서 가장 가까운 기존 항목 1개(g_t)와 본문·설명을 비교해
   새 항목만 다루는 구체적 초점을 앞세우고 g_t와의 차이를 분명히 적는다(핵심 설명 <= 220자).
2. 범위 제외 / '맡지 않는 일' (G_t, e_t):
   세 가지 유사도(기존 본문 조각↔새 메타, 기존 본문 조각↔새 본문 조각, 메타↔메타)의
   사전식 순위 (min_k rank_k, sum_k rank_k)로 가장 헷갈리기 쉬운 기존 항목 최대 3개(G_t)를 골라
   각 담당 업무를 '맡지 않는 일: ...' 로 덧붙인다(겹치는 머리 낱말이 들어간 구문은 걸러낸다).
3. 이름 명확화 (z_t, n_tilde):
   기존 항목의 이름과 같거나 기존 이름의 머리 낱말(h(n_s))이 새 이름에 들어 있을 때만
   새 본문에서 뽑은 구별 한정어를 붙인다. 겹치지 않으면 원래 이름을 그대로 둔다.
4. 조립·원본 분리:
   최종 설명이 상한(298자)을 넘으면 핵심 설명(d_hat)은 자르지 않고 제외 구문을 뒤에서부터 줄인다.
   정제본(name, desc)과 원본 기록(raw_name, raw_desc, body)을 따로 보관해 다음 정제가 늘 원본을 보게 한다.

API (server.py 에서 install)
  GET  /skills            등록된 스킬·기능 목록(정제본 + 원본 기록 + 정제 근거)
  POST /skills            새 스킬·기능을 Skill++ 규칙으로 자동 정제해 등록
  POST /skills/refine     저장 없이 정제 결과만 미리 보기(전/후 비교)

CLI
  python3 skillrefine.py refine --name "..." --desc "..." --body "..." [--dirs DIR ...]
  python3 skillrefine.py apply /path/to/new-skill/SKILL.md [--dirs DIR ...]
"""
from __future__ import annotations

import argparse
import glob
import json
import math
import os
import re
import sys
import threading
import time

CORE_MAX = 220
DESC_MAX = 298
NAME_MAX = 60
NEW_BODY_MAX = 1600
REF_BODY_MAX = 1200
META_WINDOW = 300
MAX_FACETS = 8
MAX_EXCLUDES = 3
MIN_SIM = 0.08          # 가중 유사도가 이 미만이면 관련 없는 항목으로 보아 차별화·제외 문구를 억지로 붙이지 않는다
CLAUSE_MAX = 44         # 제외 구문 1개 상한(낱말 단위·괄호 균형 유지)

SCHEMA = """
CREATE TABLE IF NOT EXISTS skills(
  name TEXT PRIMARY KEY,
  desc TEXT DEFAULT '',
  body TEXT DEFAULT '',
  raw_name TEXT DEFAULT '',
  raw_desc TEXT DEFAULT '',
  kind TEXT DEFAULT 'skill',
  source TEXT DEFAULT '',
  meta TEXT DEFAULT '{}',
  created REAL,
  updated REAL
);
CREATE INDEX IF NOT EXISTS skills_upd ON skills(updated DESC);
"""

_lock = threading.RLock()

# 한국어 조사(길이가 긴 것부터, 어간이 2글자 이상 남을 때만 뗀다)
_KO_PARTICLES = (
    "에서는", "으로는", "에게는", "한테는", "에서의", "으로의",
    "부터", "까지", "에서", "으로", "처럼", "보다", "에는", "에도",
    "들의", "들을", "들은", "들이", "하고", "이며", "이나",
    "은", "는", "을", "를", "의", "와", "과",
)
_KO_VERBS = (
    "작성한다", "정리한다", "관리한다", "생성한다", "처리한다", "분석한다",
    "제작한다", "구현한다", "수행한다", "지원한다", "제공한다", "진행한다",
    "다룬다", "만든다", "바꾼다", "고친다", "찾는다", "읽는다", "적는다",
    "합니다", "됩니다", "입니다", "하는", "되는", "하여", "해서", "한다", "된다", "해요", "돼요",
)
# 한정어·차별화 핵심어에서 제외할 일반·기능어
_STOP = {
    # 한국어
    "하는", "하고", "한다", "되는", "된다", "있다", "없다", "있는", "없는",
    "대한", "위한", "통해", "기반", "사용", "이용", "기능", "스킬", "작업",
    "처리", "도구", "관련", "기본", "전체", "자동", "직접", "맡지", "않는",
    "기존", "구분", "중심", "다루는", "다룸", "프로젝트", "목적", "모름",
    "항목", "내용", "설명", "방식", "방법", "기준", "결과", "요청", "진행",
    "확인", "작성", "정리", "관리", "생성", "제작", "수행", "지원", "제공",
    "만들기", "고치기", "쓰기", "보기", "찾기", "읽기", "넣기", "바꾸기",
    "다른", "새로운", "여러", "모든", "함께", "따로", "바로", "그대로",
    "전용", "특화", "달리", "아니라", "경우", "부분", "형태", "목록",
    # 영어 기능어·불용어(2·3글자 허사 포함)
    "is", "am", "are", "was", "were", "be", "been", "being",
    "or", "in", "as", "of", "to", "on", "an", "at", "by", "do", "did", "done",
    "if", "it", "its", "no", "so", "up", "out", "off", "we", "us", "our",
    "you", "your", "he", "him", "his", "she", "her", "they", "them", "their", "my", "me",
    "can", "could", "may", "might", "must", "shall", "should", "will", "would",
    "has", "have", "had", "all", "any", "both", "each", "few", "most", "other",
    "some", "such", "than", "too", "very", "via", "per", "onto", "upon", "but", "nor", "yet",
    "about", "above", "below", "under", "after", "before", "between", "through", "during",
    "without", "within", "just", "then", "now", "here", "there", "how", "why", "who", "whom", "whose",
    "get", "set", "run", "add", "new", "one", "two", "see", "try", "let", "put", "keep", "take", "give",
    "need", "want", "like", "well", "good", "best", "first", "last", "next", "same", "own",
    "part", "way", "time", "day", "case", "form", "type", "list", "info", "note", "line",
    "name", "title", "content", "section", "page", "draft", "output", "input", "result",
    "format", "mode", "rule", "rules", "step", "steps", "guide", "check", "report",
    "agent", "user", "users", "etc", "eg", "ie", "vs", "true", "false", "none", "null",
    "the", "and", "for", "with", "from", "that", "this", "into", "over",
    "when", "where", "what", "which", "while", "only", "also", "more",
    "does", "not", "cover", "covers", "skill", "skills", "tool", "tools",
    "project", "task", "tasks", "work", "auto", "using", "used", "use",
    "make", "makes", "making", "create", "creates", "creating", "write",
    "writes", "writing", "manage", "manages", "managing", "handle", "handles",
    "process", "build", "builds", "help", "helps", "helper", "general",
    "system", "default", "basic", "file", "files", "text", "data", "item",
    "existing", "distinct", "focus", "focused",
}

_KO_RE = re.compile(r"[가-힣]{2,}")
_EN_RE = re.compile(r"[A-Za-z][A-Za-z0-9_+.#]{1,}")
_SPLIT_HEAD = re.compile(r"[\s\-—–_/()\[\]:·.,]+")
_FACET_SPLIT = re.compile(r"(?:\r?\n|[.;!?。]|(?:\s+[·/|]\s+)|,\s+)")
_EXCL_KO_RE = re.compile(r"(?:[.\s·/|]*)(?:맡지\s*않는\s*일)\s*[:：]\s*(.+)$", re.S)
_EXCL_EN_RE = re.compile(r"(?:[.\s·/|]*)(?:Does\s+not\s+cover)\s*[:：]?\s*(.+)$", re.I | re.S)
_SLUG_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
_TOKEN_RE = re.compile(r"[가-힣]{2,}|[A-Za-z][A-Za-z0-9_+.#]{1,}")


def _one(s):
    return " ".join(str(s or "").split()).strip()


def _has_ko(s):
    return bool(re.search(r"[가-힣]", str(s or "")))


def _has_batchim(word):
    for ch in reversed(str(word or "")):
        if "가" <= ch <= "힣":
            return (ord(ch) - 0xAC00) % 28 != 0
        if ch.isalnum():
            return ch.lower() in "lmnr013678"
    return False


def _josa(word, batchim, no_batchim):
    return batchim if _has_batchim(word) else no_batchim


def _norm_key(s):
    return re.sub(r"[\s\-—–_/()\[\]:·.,]+", "", str(s or "")).lower()


def _stem_ko(tok):
    t = tok
    for v in _KO_VERBS:
        if t.endswith(v) and len(t) - len(v) >= 2:
            t = t[:-len(v)]
            break
    for p in _KO_PARTICLES:
        if t.endswith(p) and len(t) - len(p) >= 2:
            t = t[:-len(p)]
            break
    return t


def extract_terms(text, keep_stop=False):
    """문장에서 의미 있는 한국어·영어 낱말을 (정규화 키, 표시 꼴) 순서대로 뽑는다.
    영어는 3글자 이상이거나 대문자 약어(AI·UI·QR 등)만 허용해 is·or·in·as 같은 2글자 허사를 걸러낸다."""
    out = []
    for m in _TOKEN_RE.finditer(str(text or "")):
        raw = m.group(0).strip(".#")
        if not raw:
            continue
        if _has_ko(raw):
            stem = _stem_ko(raw)
            if len(stem) < 2:
                continue
            key = stem
            disp = stem
        else:
            key = raw.lower()
            if len(key) < 3 and not raw.isupper():
                continue
            disp = raw if any(c.isupper() for c in raw) else raw.lower()
        if not keep_stop and key in _STOP:
            continue
        out.append((key, disp))
    return out


def _stem_en(key):
    """영어 복수·동명사·과거형만 가볍게 다듬어 같은 어근끼리 맞춘다(4글자 이상만)."""
    if len(key) <= 4:
        return key
    for suf in ("ing", "ied", "ies", "ed", "es", "s"):
        if key.endswith(suf) and len(key) - len(suf) >= 4:
            return key[:-len(suf)] + ("y" if suf in ("ied", "ies") else "")
    return key


def _char_ngrams(text):
    """한국어 붙여쓰기·복합어(예: 학생작품전시사이트)만 2·3음절 조각을 만든다.
    영어 2·3글자 철자 조각(er·in·st 등)은 관계없는 낱말 사이에 거짓 유사도를 만들므로 넣지 않는다."""
    grams = []
    for key, _ in extract_terms(text, keep_stop=False):
        if not _has_ko(key):
            continue
        chunk = re.sub(r"[^가-힣]+", "", key)
        n = len(chunk)
        if n < 2:
            continue
        if n == 2:
            grams.append("g:" + chunk)
            continue
        for k in (2, 3):
            if n >= k:
                for i in range(n - k + 1):
                    grams.append("g:" + chunk[i:i + k])
    return grams


def _bag(text):
    """의미 있는 낱말(가중치 2.0) + 한국어 음절 n-gram(가중치 1.0) 빈도 사전."""
    b = {}
    for key, _ in extract_terms(text, keep_stop=False):
        k = key if _has_ko(key) else _stem_en(key)
        b[k] = b.get(k, 0.0) + 2.0
    for g in _char_ngrams(text):
        b[g] = b.get(g, 0.0) + 1.0
    return b


def _build_idf(bags):
    n = max(1, len(bags))
    df = {}
    for b in bags:
        for k in b:
            df[k] = df.get(k, 0) + 1
    return {k: math.log((n + 1.0) / (c + 1.0)) + 1.0 for k, c in df.items()}


def _cos(a, b, idf):
    if not a or not b:
        return 0.0
    dot = 0.0
    na = 0.0
    nb = 0.0
    for k, va in a.items():
        wa = va * idf.get(k, 1.0)
        na += wa * wa
        vb = b.get(k)
        if vb:
            wb = vb * idf.get(k, 1.0)
            dot += wa * wb
    if dot <= 0.0 or na <= 0.0:
        return 0.0
    for k, vb in b.items():
        wb = vb * idf.get(k, 1.0)
        nb += wb * wb
    return dot / math.sqrt(na * nb) if nb > 0.0 else 0.0


def split_existing_exclusion(desc):
    """이미 붙어 있는 '맡지 않는 일:' / 'Does not cover' 꼬리를 떼어 (앞 설명, 제외 항목 목록)으로 나눈다."""
    s = _one(desc)
    if not s:
        return "", []
    for rx in (_EXCL_KO_RE, _EXCL_EN_RE):
        m = rx.search(s)
        if m:
            head = s[:m.start()].rstrip(" .·/|;:-")
            tail = m.group(1).strip(" .")
            parts = [_one(x) for x in re.split(r"[,;]+", tail) if _one(x)]
            return head, parts
    return s, []


def _facets(item, body_cap):
    """Skill++ 합성 질의 대용: 본문·설명에서 최대 8개의 의미 조각을 뽑는다."""
    raw_desc = split_existing_exclusion(item.get("raw_desc") or item.get("desc") or "")[0]
    body = str(item.get("body") or "")[:body_cap]
    src = "\n".join(x for x in (raw_desc, body) if _one(x))
    pieces = []
    seen = set()
    for p in _FACET_SPLIT.split(src):
        p = _one(p)
        if len(p) < 4:
            continue
        k = _norm_key(p)
        if k in seen:
            continue
        seen.add(k)
        pieces.append(p[:180])
        if len(pieces) >= MAX_FACETS:
            break
    if not pieces:
        fallback = _one((item.get("raw_name") or item.get("name") or "") + " " + raw_desc)
        if fallback:
            pieces.append(fallback[:180])
    return pieces


def _u_meta(item):
    """Skill++ u(r): 원본 이름 + 원본 설명 앞 300자."""
    rn = _one(item.get("raw_name") or item.get("name") or "")
    rd = split_existing_exclusion(item.get("raw_desc") or item.get("desc") or "")[0]
    return _one(rn + " " + rd)[:META_WINDOW]


def _normalize_existing(existing):
    """기존 항목 목록에서 수정 전 원본 기록(H_{t-1})만 추린다."""
    out = []
    for e in existing or ():
        if not isinstance(e, dict):
            continue
        name = _one(e.get("name") or e.get("raw_name") or "")
        raw_name = _one(e.get("raw_name") or name)
        if not raw_name:
            continue
        raw_desc = split_existing_exclusion(e.get("raw_desc") or e.get("about") or e.get("desc") or "")[0]
        body = str(e.get("body") or "")[:REF_BODY_MAX]
        out.append({
            "name": name or raw_name,
            "raw_name": raw_name,
            "raw_desc": raw_desc,
            "body": body,
        })
    return out


# ------------------------------------------------------------ 1. 머리 낱말 · 이름 충돌 (Eq. 9)
def head_token(name):
    """이름의 첫 조각 소문자 h(n).
    Skill++ 규격: 영문·숫자는 3글자 이하면 머리 없음(4글자 이상만),
    한국어는 2글자 명사가 온전한 머리 낱말이므로 2글자 이상을 머리로 본다."""
    parts = [p for p in _SPLIT_HEAD.split(_one(name)) if p]
    if not parts:
        return ""
    tok = parts[0].lower()
    if _has_ko(tok):
        tok = _stem_ko(tok)
        return tok if len(tok) >= 2 else ""
    return tok if len(tok) >= 4 else ""


def find_collisions(new_name, history):
    """Eq. (9): 기존 항목과 이름이 같거나 기존 머리 낱말 h(n_s)가 새 이름에 포함되는 항목 목록."""
    nn = _one(new_name)
    nk = _norm_key(nn)
    nl = nn.lower()
    ntoks = {p.lower() for p in _SPLIT_HEAD.split(nn) if p}
    ntoks_stem = {_stem_ko(p) if _has_ko(p) else p for p in ntoks}
    hits = []
    for h in history:
        exact = (_norm_key(h["raw_name"]) == nk) or (_norm_key(h["name"]) == nk)
        hs = head_token(h["raw_name"])
        head_hit = False
        if hs:
            if _has_ko(hs):
                head_hit = (hs in ntoks_stem) or (hs in nl)
            else:
                head_hit = (hs in ntoks) or bool(re.search(r"(?<![a-z0-9])" + re.escape(hs) + r"(?![a-z0-9])", nl))
        if exact or head_hit:
            hits.append((h, exact))
    return hits


# ------------------------------------------------------------ 2. 최근접(g_t) & 이웃 3개(G_t, Eq. 7, 11~14)
def _ranks(scores):
    """내림차순 순위(1부터). 동점은 같은 순위."""
    order = sorted(range(len(scores)), key=lambda i: (-scores[i], i))
    r = [0] * len(scores)
    for pos, idx in enumerate(order):
        if pos > 0 and abs(scores[idx] - scores[order[pos - 1]]) < 1e-12:
            r[idx] = r[order[pos - 1]]
        else:
            r[idx] = pos + 1
    return r


def select_references(new_item, history):
    """원본 기록 H_{t-1}에서 가장 가까운 1개(g_t)와 사전식 순위 상위 3개(G_t)를 고른다."""
    if not history:
        return None, []
    u_t = _u_meta(new_item)
    q_t = _facets(new_item, NEW_BODY_MAX)
    u_s_list = [_u_meta(h) for h in history]
    q_s_list = [_facets(h, REF_BODY_MAX) for h in history]

    # 전체 문서 꾸러미로 IDF 계산
    bags_u_s = [_bag(x) for x in u_s_list]
    bag_u_t = _bag(u_t)
    bags_q_s = [[_bag(q) for q in qs] for qs in q_s_list]
    bags_q_t = [_bag(q) for q in q_t]
    all_bags = [bag_u_t] + bags_u_s + bags_q_t + [b for qs in bags_q_s for b in qs]
    idf = _build_idf(all_bags)

    sig1, sig2, sig3 = [], [], []
    for i in range(len(history)):
        s1 = max((_cos(bq, bag_u_t, idf) for bq in bags_q_s[i]), default=0.0)
        s2 = max((_cos(bq, bqt, idf) for bq in bags_q_s[i] for bqt in bags_q_t), default=0.0)
        s3 = _cos(bags_u_s[i], bag_u_t, idf)
        sig1.append(s1)
        sig2.append(s2)
        sig3.append(s3)

    # 관련 항목만 후보로 추린다: 메타 유사도(sig3)가 MIN_SIM 이상이거나,
    # 본문-메타(sig1)와 본문-본문(sig2)이 모두 MIN_SIM 이상이거나, 이름·머리 낱말이 충돌하는 항목
    col_names = {_norm_key(h["name"]) for h, _ in find_collisions(new_item.get("raw_name") or "", history)}
    rel = [
        i for i in range(len(history))
        if sig3[i] >= MIN_SIM or (sig1[i] >= MIN_SIM and sig2[i] >= MIN_SIM) or _norm_key(history[i]["name"]) in col_names
    ]
    if not rel:
        return None, []

    # Eq. (7): g_t = argmax phi(r_s)^T phi(r_t) (완전 동명이 있으면 우선 비교, 동점이면 본문 유사도 순)
    nk = _norm_key(new_item.get("raw_name") or "")
    best_i = max(
        rel,
        key=lambda i: (1 if (nk and _norm_key(history[i]["raw_name"]) == nk) else 0, sig3[i], sig2[i], sig1[i], -i),
    )
    closest = history[best_i]

    # Eq. (14): 사전식 순위 (min_k rho_k(s), sum_k rho_k(s))
    r1, r2, r3 = _ranks(sig1), _ranks(sig2), _ranks(sig3)
    lex = sorted(
        rel,
        key=lambda i: (min(r1[i], r2[i], r3[i]), r1[i] + r2[i] + r3[i], -(sig3[i] + sig2[i] + sig1[i]), i),
    )
    neighbors = [history[i] for i in lex[:MAX_EXCLUDES]]
    return closest, neighbors


# ------------------------------------------------------------ 3. 핵심 차별어 추출
def _distinct_terms(primary_text, against_text, exclude_keys=(), limit=4):
    """primary_text 에만 있고 against_text 에는 없는 구체적 용어를 중요도·등장순으로 뽑는다."""
    ref_keys = {k for k, _ in extract_terms(against_text, keep_stop=True)}
    ref_keys.update(exclude_keys)
    counts = {}
    first_pos = {}
    display = {}
    for pos, (k, disp) in enumerate(extract_terms(primary_text, keep_stop=False)):
        if k in ref_keys or len(k) < 2:
            continue
        counts[k] = counts.get(k, 0) + 1
        if k not in first_pos:
            first_pos[k] = pos
            display[k] = disp
    # 너무 일반적이지 않고 본문 앞쪽·여러 번 나오는 핵심어 우선
    ranked = sorted(counts.keys(), key=lambda k: (-counts[k], first_pos[k]))
    return [display[k] for k in ranked[:limit]]


def _body_summary(body, fallback=""):
    """raw_desc 가 비어 있을 때 본문 첫 의미 문장을 짧게 뽑는다."""
    for p in _FACET_SPLIT.split(str(body or "")):
        p = _one(p)
        if len(p) >= 4:
            return p[:90]
    return _one(fallback)[:90]


# ------------------------------------------------------------ 4. 세 정제 요소 실행
def differentiate_desc(new_item, closest, *, core_max=CORE_MAX, lang="ko"):
    """요소 1: 가장 가까운 기존 항목 g_t 와 본문을 비교해 설명을 차별화한다(core_max 이하)."""
    raw_desc, _ = split_existing_exclusion(new_item.get("raw_desc") or "")
    body = str(new_item.get("body") or "")[:NEW_BODY_MAX]
    base = raw_desc or _body_summary(body, new_item.get("raw_name") or "")
    if not closest:
        return base[:core_max]
    if not base:
        return ""

    new_text = _one(body + " " + base)
    ref_text = _one(closest["raw_name"] + " " + closest["raw_desc"] + " " + closest["body"])
    name_keys = {k for k, _ in extract_terms(new_item.get("raw_name") or "", keep_stop=True)}

    # 새 항목만의 구체적 초점(본문 근거, 과장 억제)
    new_only = _distinct_terms(new_text, ref_text, limit=3)
    # base 에 아직 안 들어 있는 본문 차별어만 앞에 보강
    base_keys = {k for k, _ in extract_terms(base, keep_stop=True)}
    missing_focus = [w for w in new_only if (_stem_ko(w) if _has_ko(w) else w.lower()) not in base_keys][:2]
    # 기존 항목만의 초점
    ref_only = _distinct_terms(ref_text, new_text, exclude_keys=name_keys, limit=2)

    already_contrasted = bool(re.search(r"(?:기존\s*['\"]|와\s*구분|과\s*구분|과\s*달리|와\s*달리|Unlike\s+)", base, re.I))
    ref_name = closest["raw_name"]

    if lang == "en":
        core = base
        if missing_focus:
            core = "Focuses on %s: %s" % (", ".join(missing_focus), core)
        if not already_contrasted:
            if ref_only:
                core = "%s (distinct from '%s' for %s)" % (core.rstrip("."), ref_name, ", ".join(ref_only))
            else:
                core = "%s (distinct from '%s')" % (core.rstrip("."), ref_name)
    else:
        core = base.rstrip(".")
        if missing_focus:
            focus_str = "·".join(missing_focus)
            core = "%s 중심: %s" % (focus_str, core)
        if not already_contrasted:
            if ref_only:
                ref_focus = "·".join(ref_only)
                josa = _josa(ref_only[-1], "과", "와")
                core = "%s (기존 '%s'의 %s%s 구분)" % (core, ref_name, ref_focus, josa)
            else:
                josa = _josa(ref_name, "과", "와")
                core = "%s (기존 '%s'%s 구분)" % (core, ref_name, josa)

    if len(core) <= core_max:
        return core
    # 220자 초과 시 간결한 꼴로 한 번 줄이고, 그래도 넘으면 원래 설명 유지(Skill++ 규격)
    if lang == "en":
        short = base.rstrip(".")[:max(40, core_max - len(ref_name) - 24)]
        alt = "%s (distinct from '%s')" % (short, ref_name)
    else:
        josa = _josa(ref_name, "과", "와")
        suffix = " (기존 '%s'%s 구분)" % (ref_name, josa)
        head_budget = core_max - len(suffix)
        if head_budget >= 20:
            alt = core[:head_budget].rstrip(" (·:,") + suffix
        else:
            alt = base[:core_max]
    return alt if len(alt) <= core_max else base[:core_max]


def _clip_words(text, max_len):
    """낱말 경계(공백·하이픈·가운뎃점·쉼표)에서만 잘라 낱말이 중간에 끊기지 않게 한다."""
    s = _one(text)
    if len(s) <= max_len:
        return s
    parts = re.split(r"([\s·,/\-]+)", s)
    out = ""
    for p in parts:
        if len(out) + len(p) > max_len:
            break
        out += p
    out = out.rstrip(" ·,/-(")
    if out:
        return out
    return s[:max_len].rstrip(" ·,/-(")


def _join_whole_terms(terms, max_len, sep="·"):
    """낱말 목록을 중간에 자르지 않고 max_len 안에 들어가는 온전한 낱말만 이어 붙인다."""
    kept = []
    for w in terms:
        w = _one(w)
        if not w:
            continue
        cand = sep.join(kept + [w])
        if len(cand) <= max_len:
            kept.append(w)
        elif not kept:
            return _clip_words(w, max_len)
        else:
            break
    return sep.join(kept)


def _fit_clause(rn, term_list, max_len=CLAUSE_MAX, lang="ko"):
    """이웃 이름과 낱말 목록을 각각 낱말 단위로 줄여 여는 괄호가 닫히지 않는 잘림을 막는다."""
    sep = ", " if lang == "en" else "·"
    terms = [_one(w) for w in (term_list or ()) if _one(w)]
    rn = _one(rn)
    if not rn:
        return _join_whole_terms(terms, max_len, sep)
    if not terms:
        return _clip_words(rn, max_len)

    # 1) 이름 그대로 + 온전한 낱말 k개(많은 순)로 괄호를 닫아 맞춘다
    for k in range(len(terms), 0, -1):
        cand = "%s(%s)" % (rn, sep.join(terms[:k]))
        if len(cand) <= max_len:
            return cand

    # 2) 이름이 길면 이름을 낱말/하이픈 단위로 먼저 줄이고 온전한 낱말 1개 이상을 괄호로 닫는다
    first = terms[0]
    rn_budget = max_len - (len(first) + 2)
    if rn_budget >= 6:
        short_rn = _clip_words(rn, rn_budget)
        if short_rn:
            best = "%s(%s)" % (short_rn, first)
            for k in range(2, len(terms) + 1):
                cand = "%s(%s)" % (short_rn, sep.join(terms[:k]))
                if len(cand) <= max_len:
                    best = cand
                else:
                    break
            if len(best) <= max_len:
                return best

    # 3) 그래도 넘으면 괄호 없이 온전한 낱말 목록만 담는다
    return _join_whole_terms(terms, max_len, sep)


def _fit_single_exclusion(clause, room, lang="ko"):
    """단일 제외 구문이 남은 길이(room)를 넘을 때 괄호 균형과 낱말 경계를 지켜 줄인다."""
    c = _one(clause)
    if len(c) <= room:
        return c
    m = re.match(r"^(.+?)\(([^()]+)\)$", c)
    if m:
        rn = _one(m.group(1))
        sep = ", " if lang == "en" else "·"
        parts = [_one(x) for x in re.split(r"[·,]+", m.group(2)) if _one(x)]
        fitted = _fit_clause(rn, parts, max_len=room, lang=lang)
        if fitted:
            return fitted
    # 일반 문구: 낱말 단위 자르기 + 미닫힘 괄호 제거
    cut = _clip_words(c, room)
    if cut.count("(") > cut.count(")"):
        cut = cut[:cut.rfind("(")].rstrip(" ·,/-")
    return cut


def _neighbor_clause(neighbor, new_item, *, lang="ko"):
    """이웃 항목 하나의 담당 업무 구문을 만든다.
    Skill++ 규격: 참조 이름의 머리 낱말이 새 이름과 겹치면 그 머리 낱말을 빼고 구체적 담당 업무만 적는다."""
    new_text = _one((new_item.get("raw_name") or "") + " " + (new_item.get("raw_desc") or "") + " " + str(new_item.get("body") or "")[:NEW_BODY_MAX])
    ref_text = _one(neighbor["raw_desc"] + " " + neighbor["body"])
    hs = head_token(neighbor["raw_name"])
    nn_low = _one(new_item.get("raw_name") or "").lower()
    head_collides = bool(hs and hs in nn_low)

    # 겹치는 참조 머리 낱말은 제외 구문에서 배제(Skill++ line 38)
    ban = {hs} if hs else set()
    ref_only = _distinct_terms(ref_text, new_text, exclude_keys=ban, limit=3)

    if ref_only:
        rn = ""
        if not head_collides and _one(neighbor["raw_name"]):
            cand_rn = neighbor["raw_name"]
            rn_key = _stem_ko(cand_rn) if _has_ko(cand_rn) else cand_rn.lower()
            if rn_key not in {(_stem_ko(w) if _has_ko(w) else w.lower()) for w in ref_only}:
                rn = cand_rn
        return _fit_clause(rn, ref_only, max_len=CLAUSE_MAX, lang=lang)

    # 이웃만의 구별어가 따로 없으면 이웃의 원본 설명·이름에서 겹치는 머리 낱말을 뺀 짧은 표현
    base = _one(neighbor["raw_desc"]) or _one(neighbor["raw_name"])
    if head_collides and hs:
        cleaned = re.sub(re.escape(hs) + r"[가-힣a-z0-9]*", "", base, flags=re.I)
        cleaned = _one(cleaned).strip(" ·:-,()/")
        base = cleaned or _one(neighbor["raw_name"])
    return _fit_single_exclusion(base, CLAUSE_MAX, lang=lang)


def build_exclusions(new_item, neighbors, existing_clauses=(), *, lang="ko"):
    """요소 2: 상위 최대 3개 이웃의 담당 업무를 '맡지 않는 일' 목록으로 뽑는다."""
    clauses = []
    seen = set()
    for c in existing_clauses or ():
        c = _one(c)
        k = _norm_key(c)
        if c and k not in seen:
            seen.add(k)
            clauses.append(c)
    for nb in neighbors[:MAX_EXCLUDES]:
        c = _neighbor_clause(nb, new_item, lang=lang)
        k = _norm_key(c)
        if c and k not in seen:
            seen.add(k)
            clauses.append(c)
        if len(clauses) >= MAX_EXCLUDES:
            break
    return clauses[:MAX_EXCLUDES]


def disambiguate_name(new_item, history, *, max_name=NAME_MAX):
    """요소 3: 기존 항목과 이름·머리 낱말이 겹칠 때만 본문 근거 한정어를 붙인다.
    겹치지 않으면 원래 이름을 그대로 돌려준다. → (정제된 이름, collided, qualifier)"""
    raw_name = _one(new_item.get("raw_name") or "")
    if not raw_name or not history:
        return raw_name, False, None

    hits = find_collisions(raw_name, history)
    if not hits:
        return raw_name, False, None
    # 이미 괄호 한정어가 붙어 있고 완전 동명이 아니면 이중 한정어를 붙이지 않는다
    if not any(ex for _, ex in hits) and re.search(r"\([^)]+\)\s*$", raw_name):
        return raw_name, False, None

    colliding_text = " ".join(
        _one(h["raw_name"] + " " + h["raw_desc"] + " " + h["body"]) for h, _ in hits
    )
    new_text = _one(str(new_item.get("body") or "")[:NEW_BODY_MAX] + " " + (new_item.get("raw_desc") or ""))
    existing_names = {_norm_key(h["name"]) for h in history} | {_norm_key(h["raw_name"]) for h in history}
    name_keys = {k for k, _ in extract_terms(raw_name, keep_stop=True)}

    # 1순위: 충돌 항목에는 없고 새 이름에도 없는 본문·설명 구별어
    cands = _distinct_terms(new_text, colliding_text, exclude_keys=name_keys, limit=6)
    # 2순위: 본문이 짧아 구별어가 없으면 새 이름에 없는 본문 일반 핵심어
    if not cands:
        cands = _distinct_terms(new_text, "", exclude_keys=name_keys, limit=6)

    is_slug = bool(_SLUG_RE.match(raw_name))
    for q in cands:
        q_clean = _one(q)
        if not q_clean:
            continue
        if is_slug and not _has_ko(q_clean):
            slug_q = re.sub(r"[^a-z0-9]+", "-", q_clean.lower()).strip("-")
            if not slug_q or slug_q in raw_name.split("-"):
                continue
            cand_name = "%s-%s" % (raw_name, slug_q)
        else:
            cand_name = "%s (%s)" % (raw_name, q_clean)
        if 2 <= len(cand_name) <= max_name and _norm_key(cand_name) not in existing_names:
            return cand_name, True, q_clean

    # 조건 미통과 시 원래 이름 유지 (Skill++ 규격: 의미 없는 접미사는 붙이지 않음)
    return raw_name, True, None


def assemble_desc(core, clauses, *, desc_max=DESC_MAX, lang="ko"):
    """요소 4: 핵심 설명(d_hat) + 제외 구문(e_t)을 상한(298자) 안에서 조립한다.
    길이가 넘으면 핵심 설명은 자르지 않고 제외 구문을 뒤에서부터 뺀다."""
    core = _one(core).rstrip(".")
    clauses = [_one(c) for c in (clauses or ()) if _one(c)]
    if not clauses:
        return core[:desc_max]

    prefix = "Does not cover: " if lang == "en" else "맡지 않는 일: "
    sep = "; " if lang == "en" else ", "
    kept = list(clauses)

    while kept:
        excl = prefix + sep.join(kept)
        full = ("%s. %s" % (core, excl)) if core else excl
        if len(full) <= desc_max:
            return full
        if len(kept) > 1:
            kept.pop()   # 뒤쪽 제외 구문부터 삭제 (핵심 설명은 자르지 않음)
        else:
            # 제외 구문 1개마저 넘으면 핵심 설명을 건드리지 않고 그 제외 구문만 예산에 맞춤
            room = desc_max - (len(core) + 2 + len(prefix) if core else len(prefix))
            if room >= 6:
                clipped = _fit_single_exclusion(kept[0], room, lang=lang)
                if clipped:
                    excl = prefix + clipped
                    return ("%s. %s" % (core, excl)) if core else excl
            return core[:desc_max]

    return core[:desc_max]


def refine(name, desc="", body="", existing=(), *, max_name=NAME_MAX, core_max=CORE_MAX, desc_max=DESC_MAX, lang="ko", kind="skill"):
    """Skill++ 전체 파이프라인: 새 항목 1개의 이름과 설명을 기존 원본 기록(H_{t-1}) 대비로 정제한다."""
    raw_name = _one(name)
    base_desc, pre_excl = split_existing_exclusion(desc)
    clean_body = str(body or "")[:NEW_BODY_MAX]
    history = _normalize_existing(existing)

    new_item = {"raw_name": raw_name, "raw_desc": base_desc, "body": clean_body}
    if not history:
        final_desc = assemble_desc(base_desc, pre_excl, desc_max=desc_max, lang=lang) if pre_excl else base_desc[:desc_max]
        return {
            "name": raw_name,
            "desc": final_desc,
            "core": base_desc[:core_max],
            "excludes": list(pre_excl),
            "exclude_text": (("Does not cover: " if lang == "en" else "맡지 않는 일: ") + (", ".join(pre_excl))) if pre_excl else "",
            "raw_name": raw_name,
            "raw_desc": base_desc,
            "closest": None,
            "neighbors": [],
            "collided": False,
            "qualifier": None,
            "changed": False,
            "kind": kind,
        }

    closest, neighbors = select_references(new_item, history)
    core = differentiate_desc(new_item, closest, core_max=core_max, lang=lang)
    excludes = build_exclusions(new_item, neighbors, existing_clauses=pre_excl, lang=lang)
    new_name, collided, qualifier = disambiguate_name(new_item, history, max_name=max_name)
    final_desc = assemble_desc(core, excludes, desc_max=desc_max, lang=lang)

    # 최종 문자열에 실제 살아남은 제외 구문 다시 정리
    _, kept_excludes = split_existing_exclusion(final_desc)
    prefix = "Does not cover: " if lang == "en" else "맡지 않는 일: "
    excl_text = (prefix + (("; " if lang == "en" else ", ").join(kept_excludes))) if kept_excludes else ""

    return {
        "name": new_name,
        "desc": final_desc,
        "core": core,
        "excludes": kept_excludes,
        "exclude_text": excl_text,
        "raw_name": raw_name,
        "raw_desc": base_desc,
        "closest": closest["name"] if closest else None,
        "neighbors": [nb["name"] for nb in neighbors],
        "collided": collided,
        "qualifier": qualifier,
        "changed": (new_name != raw_name) or (final_desc != _one(desc)),
        "kind": kind,
    }


# ------------------------------------------------------------ SKILL.md 읽기·쓰기 도우미
_FM_RE = re.compile(r"\A---\r?\n(.*?)\r?\n---(?:\r?\n|\Z)", re.S)


def parse_skill_md(text):
    """SKILL.md 글에서 (frontmatter dict, 원문 순서 키 목록, 본문)을 꺼낸다."""
    s = str(text or "")
    m = _FM_RE.match(s)
    if not m:
        return {}, [], s
    fm_block = m.group(1)
    body = s[m.end():]
    meta = {}
    order = []
    cur_key = None
    cur_lines = []

    def flush():
        if cur_key is not None:
            val = "\n".join(cur_lines).strip()
            if len(val) >= 2 and val[0] == val[-1] and val[0] in ("'", '"'):
                val = val[1:-1]
            meta[cur_key] = val

    for ln in fm_block.splitlines():
        km = re.match(r"^([A-Za-z_][A-Za-z0-9_-]*)\s*:\s*(.*)$", ln)
        if km and not ln.startswith((" ", "\t")):
            flush()
            cur_key = km.group(1)
            if cur_key not in order:
                order.append(cur_key)
            val0 = km.group(2).strip()
            cur_lines = [] if val0 in ("|", ">", "|-", ">-") else [val0]
        elif cur_key is not None:
            cur_lines.append(ln.strip())
    flush()
    return meta, order, body


def _yaml_scalar(val):
    s = _one(val)
    if not s:
        return '""'
    if any(ch in s for ch in (":", "#", "{", "}", "[", "]", ",", "&", "*", "?", "|", ">", "'", '"', "%", "@", "`")) or s.startswith(("-", "!")):
        return json.dumps(s, ensure_ascii=False)
    return s


def render_skill_md(meta, order, body):
    """frontmatter + 본문을 SKILL.md 문자열로 되돌린다(본문은 한 글자도 건드리지 않음)."""
    keys = list(order)
    for k in ("name", "description"):
        if k in meta and k not in keys:
            keys.insert(0 if k == "name" else 1, k)
    for k in meta:
        if k not in keys:
            keys.append(k)
    lines = ["---"]
    for k in keys:
        if k in meta:
            lines.append("%s: %s" % (k, _yaml_scalar(meta[k])))
    lines.append("---")
    head = "\n".join(lines) + "\n"
    return head + (body or "")


def scan_skill_dirs(dirs=None):
    """지정된 스킬 폴더들에서 기존 SKILL.md 를 읽어 원본 기록 목록으로 돌려준다."""
    if dirs is None:
        home = os.path.expanduser("~")
        dirs = [
            os.path.join(home, ".claude", "skills"),
            os.path.join(home, ".agents", "skills"),
        ]
    items = []
    seen_paths = set()
    for d in dirs:
        if not d or not os.path.isdir(d):
            continue
        for pat in (os.path.join(d, "*", "SKILL.md"), os.path.join(d, "synced", "*", "*", "SKILL.md")):
            for p in sorted(glob.glob(pat)):
                rp = os.path.realpath(p)
                if rp in seen_paths:
                    continue
                seen_paths.add(rp)
                try:
                    raw = open(p, encoding="utf-8", errors="ignore").read()
                except OSError:
                    continue
                meta, _, body = parse_skill_md(raw)
                name = _one(meta.get("name") or os.path.basename(os.path.dirname(p)))
                desc = _one(meta.get("description") or "")
                items.append({
                    "name": name,
                    "raw_name": name,
                    "raw_desc": split_existing_exclusion(desc)[0],
                    "body": body[:REF_BODY_MAX],
                    "path": p,
                })
    return items


def refine_skill_md(text, existing=(), *, lang="ko"):
    """SKILL.md 원문을 받아 본문은 그대로 두고 name·description 만 Skill++ 규칙으로 정제한다."""
    meta, order, body = parse_skill_md(text)
    raw_name = _one(meta.get("name") or "")
    raw_desc = _one(meta.get("description") or "")
    res = refine(raw_name, raw_desc, body, existing=existing, lang=lang, kind="skill")
    new_meta = dict(meta)
    if res["name"]:
        new_meta["name"] = res["name"]
    if res["desc"]:
        new_meta["description"] = res["desc"]
    return render_skill_md(new_meta, order, body), res


# ------------------------------------------------------------ 저장소(skills 표) & 서버 API
def ensure(store):
    with store.lock:
        store.db.executescript(SCHEMA)


def list_skills(store):
    ensure(store)
    rows = store.q("SELECT * FROM skills ORDER BY updated DESC, name ASC")
    out = []
    for r in rows:
        d = dict(r)
        try:
            d["meta"] = json.loads(d.get("meta") or "{}")
        except (TypeError, ValueError):
            d["meta"] = {}
        out.append(d)
    return out


def _history_from_store(store, extra_existing=()):
    ensure(store)
    hist = []
    for r in store.q("SELECT name, raw_name, raw_desc, desc, body FROM skills ORDER BY created ASC, name ASC"):
        hist.append({
            "name": r["name"],
            "raw_name": r["raw_name"] or r["name"],
            "raw_desc": r["raw_desc"] or r["desc"] or "",
            "body": r["body"] or "",
        })
    if extra_existing:
        hist.extend(_normalize_existing(extra_existing))
    return hist


def register_skill(store, name, desc="", body="", *, kind="skill", source="", extra_existing=(), lang="ko"):
    """새 스킬·기능을 기존 원본 기록(H_{t-1})과 비교·정제해 skills 표에 저장한다.
    기존 항목은 건드리지 않는다."""
    ensure(store)
    raw_name = _one(name)
    if not raw_name:
        raise ValueError("이름이 비어 있어요.")
    with _lock:
        hist = _history_from_store(store, extra_existing=extra_existing)
        res = refine(raw_name, desc, body, existing=hist, lang=lang, kind=kind)
        # 정제 후에도 우연히 DB 기본키가 겹치면(빈 본문 등) 기존 항목을 덮지 않도록 거부하지 않고 확인
        final_name = res["name"] or raw_name
        existing_pk = store.q("SELECT 1 FROM skills WHERE name=?", (final_name,))
        if existing_pk:
            # 본문이 전혀 없어 한정어를 못 만든 완전 동일 이름일 때만 기존 행 덮어쓰기 방지
            raise ValueError("이미 같은 이름의 스킬이 있어요: %s" % final_name)
        now = time.time()
        meta = {
            "closest": res["closest"],
            "neighbors": res["neighbors"],
            "excludes": res["excludes"],
            "collided": res["collided"],
            "qualifier": res["qualifier"],
            "changed": res["changed"],
        }
        store.x(
            "INSERT INTO skills(name,desc,body,raw_name,raw_desc,kind,source,meta,created,updated) VALUES(?,?,?,?,?,?,?,?,?,?)",
            (final_name, res["desc"], str(body or "")[:NEW_BODY_MAX], res["raw_name"], res["raw_desc"],
             str(kind or "skill")[:24], str(source or "")[:120], json.dumps(meta, ensure_ascii=False), now, now),
        )
        store.changed()
        out = dict(res)
        out["kind"] = kind
        out["source"] = source
        out["created"] = now
        return out


def install(store, routes, bad):
    """server.py 에서 부른다: GET /skills, POST /skills, POST /skills/refine."""
    ensure(store)

    def r_list(h, qs, *g):
        return {"skills": list_skills(store)}

    def r_add(h, qs, *g):
        d = h.body() or {}
        extra = list(d.get("existing") or [])
        if d.get("include_disk"):
            extra.extend(scan_skill_dirs(d.get("dirs")))
        try:
            res = register_skill(
                store,
                d.get("name"),
                d.get("desc") or d.get("description") or "",
                d.get("body") or "",
                kind=d.get("kind") or "skill",
                source=d.get("source") or "",
                extra_existing=extra,
                lang=d.get("lang") or "ko",
            )
            return {"ok": True, "skill": res}
        except ValueError as e:
            raise bad(400, str(e))

    def r_refine(h, qs, *g):
        d = h.body() or {}
        name = _one(d.get("name"))
        if not name:
            raise bad(400, "이름이 비어 있어요.")
        if d.get("existing") is not None:
            hist = list(d.get("existing") or [])
        else:
            hist = _history_from_store(store)
        if d.get("include_disk"):
            hist.extend(scan_skill_dirs(d.get("dirs")))
        res = refine(
            name,
            d.get("desc") or d.get("description") or "",
            d.get("body") or "",
            existing=hist,
            lang=d.get("lang") or "ko",
            kind=d.get("kind") or "skill",
        )
        return {"ok": True, "result": res}

    routes.append((r"/skills", "GET", r_list))
    routes.append((r"/skills", "POST", r_add))
    routes.append((r"/skills/refine", "POST", r_refine))
    return True


# ------------------------------------------------------------ CLI
def _cli(argv=None):
    ap = argparse.ArgumentParser(description="Skill++ 이름·설명 자동 정제 도구")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p1 = sub.add_parser("refine", help="새 스킬 이름·설명을 기존 스킬 목록과 비교해 정제 미리 보기")
    p1.add_argument("--name", required=True)
    p1.add_argument("--desc", default="")
    p1.add_argument("--body", default="")
    p1.add_argument("--body-file", default="")
    p1.add_argument("--dirs", nargs="*", default=None)
    p1.add_argument("--lang", default="ko")

    p2 = sub.add_parser("apply", help="새 SKILL.md 의 이름·설명만 기존 스킬 대비로 자동 정제해 덮어쓰기")
    p2.add_argument("path", help="정제할 새 SKILL.md 경로")
    p2.add_argument("--dirs", nargs="*", default=None)
    p2.add_argument("--lang", default="ko")
    p2.add_argument("--dry-run", action="store_true")

    args = ap.parse_args(argv)
    if args.cmd == "refine":
        body = args.body
        if args.body_file:
            body = open(args.body_file, encoding="utf-8").read()
        existing = scan_skill_dirs(args.dirs)
        res = refine(args.name, args.desc, body, existing=existing, lang=args.lang)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.cmd == "apply":
        target = os.path.realpath(args.path)
        raw = open(target, encoding="utf-8").read()
        existing = [x for x in scan_skill_dirs(args.dirs) if os.path.realpath(x.get("path") or "") != target]
        updated, res = refine_skill_md(raw, existing=existing, lang=args.lang)
        if not args.dry_run:
            with open(target, "w", encoding="utf-8") as f:
                f.write(updated)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0
    return 0


if __name__ == "__main__":
    sys.exit(_cli())
