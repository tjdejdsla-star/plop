#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""시험용 가짜 gh (gitpr-1211). 받은 인자를 FAKE_GH_DIR/calls.jsonl 에 적고, FAKE_GH_DIR/state.json 대로 답한다. 밖으로 아무것도 안 보냄."""
import json, os, sys

D = os.environ["FAKE_GH_DIR"]
a = sys.argv[1:]
with open(os.path.join(D, "calls.jsonl"), "a") as f:
    f.write(json.dumps(a, ensure_ascii=False) + "\n")
try:
    S = json.load(open(os.path.join(D, "state.json")))
except (OSError, ValueError):
    S = {}


def out(x):
    print(json.dumps(x, ensure_ascii=False))
    sys.exit(0)


def has(*w):
    return a[:len(w)] == list(w)


if has("auth", "status"):
    sys.exit(0 if S.get("auth", True) else 1)
if has("auth", "login"):
    sys.stderr.write("! First copy your one-time code: ABCD-1234\n")
    print("Open this URL to continue in your web browser: https://github.com/login/device")
    sys.stdout.flush()
    sys.stdin.readline()
    sys.exit(0)
if has("api", "user"):
    print("me")
    sys.exit(0)
if has("api", "rate_limit"):
    out({"resources": {"core": {"limit": 5000, "remaining": 4987, "reset": 1765000000}}})
if has("repo", "view"):
    out({"isFork": bool(S.get("fork")), "parent": {"owner": {"login": "up"}, "name": "app"} if S.get("fork") else None})
if has("pr", "create"):
    if S.get("create_fail"):
        sys.stderr.write("pull request create failed: GraphQL: No commits between main and plop\n")
        sys.exit(1)
    print("https://github.com/%s/pull/7" % a[a.index("--repo") + 1])
    sys.exit(0)
if has("pr", "view"):
    if "comments,reviews" in a:
        out({"comments": [{"id": "IC_1", "author": {"login": (S.get("talk") or [["kim"]])[0][0]}, "body": (S.get("talk") or [["", "", "", "좋아요"]])[0][3], "createdAt": "2026-12-11T01:00:00Z"}],
             "reviews": [{"id": "PRR_%s" % r[:4], "author": {"login": "lee"}, "body": r, "state": "CHANGES_REQUESTED", "submittedAt": "2026-12-11T01:01:00Z"}
                         for r in S.get("reviews") or []]})
    out({"number": 7, "id": "PR_7", "title": "사진이 커졌어요", "url": "https://github.com/me/app/pull/7", "comments": [{"body": "좋아요"}], "reviews": [], "state": S.get("state", "OPEN"), "isDraft": bool(S.get("draft")),
         "mergeable": S.get("mergeable", "MERGEABLE"), "reviewDecision": S.get("decision", ""),
         "statusCheckRollup": S.get("checks", []), "latestReviews": [{"state": "CHANGES_REQUESTED"} for _ in S.get("reviews") or []],
         "headRefOid": S.get("head", "abc123def456"), "headRefName": "plop-1"})
if has("api") and a[1].endswith("/comments"):
    if "-f" in a:
        out({"id": 1})
    out([{"id": 31, "user": {"login": who}, "body": body, "created_at": "2026-12-11T01:02:00Z", "path": path, "line": line}
         for who, path, line, body in (S.get("talk") or [["", "", "", ""], ["lee", "a.txt", 1, "이 줄 고쳐 주세요"]])[1:]])
if has("issue", "view"):   # diffx-1211
    out({"title": "버튼이 안 눌려요", "body": "설정 화면의 저장 버튼이 안 눌려요.", "state": "OPEN",
         "comments": [{"author": {"login": "kim"}, "body": "저도 그래요"}]})
if has("issue"):
    sys.exit(0)   # comment·close
if has("api") and a[1].startswith("search/issues"):
    out({"items": [{"html_url": u, "title": (S.get("titles") or {}).get(u) or "이슈 " + u.rsplit("/", 1)[-1], "body": "본문"} for u in S.get("issues") or []]})
if has("api", "graphql"):   # 되돌리는 PR
    out({"data": {"revertPullRequest": {"revertPullRequest": {"number": 8, "url": "https://github.com/me/app/pull/8"}}}})
if has("pr", "merge") and S.get("merge_fail"):
    sys.stderr.write("Pull request is not mergeable\n")
    sys.exit(1)
if has("pr"):
    sys.exit(0)   # merge·close·reopen·ready·edit·comment
if has("run", "list"):
    out([{"databaseId": 99, "conclusion": "failure", "name": "CI", "headSha": "abc"}])
if has("run", "view"):
    print("build\tRun tests\tok 1\nbuild\tRun tests\tFAIL: test_add expected 3 got 4\nbuild\tRun tests\texit 1")
    sys.exit(0)
if has("run", "rerun"):
    sys.exit(0)
sys.stderr.write("가짜 gh 가 모르는 명령: %s\n" % " ".join(a))
sys.exit(2)
