"""Exercise the production HTTP/worker pipeline in an empty Mac home.
The fake AI records its actual working directory. No user files are visited.
"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import sqlite3
import sys
import time
import unicodedata as uni

from capture_receipts_1213_test import ROOT, DATA, TMP, WORK, env, call, start, stop, fake
from room_work_test import seed, post as project_send

env.update(HUB_SITE_ROOT=str(TMP/"test-branches"), HUB_SITE="1", HUB_SIGNAL="0",
           HUB_SELF_UPDATE="0", HOME=str(TMP), HUB_CONFIG=str(DATA/"config.json"))
log = TMP/"ai-where.jsonl"
fake.write_text('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, TMP/"probe.py"))
(TMP/"probe.py").write_text("""import os,sys,runpy,json
with open(%r,"a") as f:
 f.write(json.dumps([os.getcwd(),[s for s in sys.argv if '이 요청의 작업 위치' in s]],ensure_ascii=False)+"\\n")
runpy.run_path(%r,run_name='__main__')
""" % (str(log), str(ROOT/"tests"/"fake_claude.py")))


def data(**params):
    code, result = call("workfolders", params)
    assert code == 200, (code, result)
    return result


def rows():
    return [json.loads(s) for s in log.read_text().splitlines()] if log.exists() else []


def runs(folder, with_ref=None):
    for _ in range(130):
        for cwd, system in rows():
            if Path(cwd).resolve() == folder.resolve() and system and (not with_ref or str(with_ref) in system[0]):
                return True
        time.sleep(.12)
    return False


def test():
    natural = "apricot 앱 화면을 수정해줘"
    primary = TMP/"Projects"/"Apricot"
    alternate = TMP/"Code"/"Apricot"
    ref = TMP/"Documents"/"학교 자료"
    hosts = WORK/"production"/"Apricot"
    korean = TMP/"Projects"/uni.normalize("NFD","달빛")
    garden = TMP/"Code"/uni.normalize("NFD","유리 정원")
    for p in [primary, ref, korean, garden, hosts, TMP/".ssh"/"Apricot", TMP/"Library"/"Apricot",
              TMP/"Projects"/"node_modules"/"Apricot", TMP/"Projects"/"credentials", TMP/"Projects"/"CSS"]:
        p.mkdir(parents=True)
    (WORK/"apricot").symlink_to(primary)
    (WORK/"우회").symlink_to(TMP/".ssh"/"Apricot")
    (primary/"package.json").touch()
    (DATA/"config.json").write_text(json.dumps({"blocked_dirs":["production"]}))
    proc = start()
    try:
        seed()
        assert data(text="CSS 수정해줘")["state"] == "none"
        assert data(text="오늘 저녁은 뭘 먹을까?")["state"] == "none"
        assert data(text="달빛에서 글을 찾아줘")["state"] == "found"
        for text, folder in (("달빛수정해줘", korean), ("달빛홈페이지를 개선해줘", korean),
                             ("달빛앱을 고쳐줘", korean), ("달빛에서수정해줘", korean),
                             ("유리 정원 프로젝트를 수정해줘", garden), ("유리 정원에서 오류를 고쳐줘", garden),
                             ("유리 정원수정해줘", garden)):
            result = data(text=text)
            assert result["state"] == "found" and Path(result["items"][0]["path"]).samefile(folder), (text,result)
            conflict = data(text=text,project="다른 일")
            assert conflict["state"] == "pick" and Path(conflict["items"][0]["path"]).samefile(folder), (text,conflict)
        for text in ("일정수정해줘", "내용을수정해줘", "로그인 화면을 개선해 줘", "보내기 버튼 색깔 수정해줘",
                     "오늘 회의 내용 간단하게 정리해줘", "Fix a typo on the login screen"):
            assert data(text=text)["state"] == "none", text
        assert data(text="전시 사진 오류 고치기 주제=SHOP 목적=사진관")["state"] == "none"
        assert data(text="apricot수정해줘")["state"] == "found"
        assert data(text="APRICOT홈페이지를 수정해줘")["state"] == "found"
        assert data(text="화면 코드를 수정해줘",project="미연결")["state"] == "pick"
        initial = data(text=natural)
        assert initial["state"] == "found" and len(initial["items"]) == 1, initial
        first = initial["items"][0]
        assert initial["home"]["short"].startswith("~/"), initial["home"]
        assert "Node" in first["kind"] and Path(first["path"]).samefile(primary)
        assert data(text="apricot을 수정해줘")["items"][0]["stamp"] == first["stamp"]
        assert data(text="다른프로젝트를 위한 새 프로젝트 생성")["state"] != "found"
        assert data(text='폴더 "%s"를 조사해 줘' % ref)["state"]=="found"
        assert data(text="없는이름 프로젝트의 기능을 수정해줘")["state"]=="pick"
        for no in [TMP, TMP/"Library"/"Apricot", TMP/".ssh", WORK/"우회", DATA, hosts, TMP/"Projects"/"credentials", "/", "/etc"]:
            assert not data(browse=True,query=str(no))["items"], no
        print("PASS isolated home, alias dedup, Hangul NFC, explicit paths, protected trees and normal chat",flush=True)

        # HOME is a temporary directory. Spotlight is deliberately unavailable.
        repo = TMP/"Documents"/"GitHub"/"CloudBerry"
        app = TMP/"Documents"/"ChatGPT"/"cloudberry"
        private = TMP/"Documents"/"Personal"/"CloudBerry"
        inner = TMP/"Documents"/"Developer"/"example"/"CloudBerry"
        for path in (repo, private, inner):
            path.mkdir(parents=True)
        (repo/"appsscript.json").touch()
        (TMP/"Documents"/"GitLab").symlink_to(private.parent)
        lookup = data(text="cloudberry~~수정해줘")
        assert lookup["state"] == "found" and Path(lookup["items"][0]["path"]).samefile(repo), lookup
        app.mkdir(parents=True)
        (app/"package.json").touch()
        # The same lookup must not be auto-routed to the first result in a warm cache.
        for prompt in ("cloudberry~~수정해줘", "CloudBerry홈페이지를 개선해줘", "CloudBerry 음악회 신청 화면을 고쳐 줘"):
            for project in ("", "별빛"):
                result = data(text=prompt, project=project)
                assert result["state"] == "pick" and len(result["items"]) == 2, result
                assert {Path(row["path"]).resolve() for row in result["items"]} == {repo.resolve(), app.resolve()}
                assert {row["kind"].split(" · ")[0] for row in result["items"]} == {"Apps Script", "웹·Node.js"}
        ko = TMP/"Documents"/"개발"/uni.normalize("NFD", "이른 별")
        ko.mkdir(parents=True)
        assert data(text="이른 별수정해줘")["state"] == "found"
        assert data(text="CloudBerry 결과 모아줘", project="별빛")["state"] == "none"
        print("PASS exact unindexed developer folders, duplicate added after search, protected scope and Korean name",flush=True)

        # Natural-language discovery is also applied to a plain /capture.
        standard = dict(text=natural, mode="task", rid="workfolders-auto1")
        code, out = call("capture", standard)
        assert code == 200 and out["folder"]["path"] == first["path"], out
        assert runs(primary), (TMP, [r[0] for r in rows()])
        print("PASS plain capture sets actual worker cwd and task instructions",flush=True)
        alternate.mkdir(parents=True)
        (alternate/".git").mkdir()
        (alternate/"app").mkdir()
        (alternate/"app"/"Code.gs").touch()
        found = data(text=natural, refresh=True)
        assert found["state"] == "pick" and len(found["items"]) == 2, found
        assert any("Apps Script" in item["kind"] for item in found["items"])
        # A staging folder found via a shortcut is still not a user project.
        scratch = WORK/"_AI작업실"/"notes"/"Apricot"
        scratch.mkdir(parents=True)
        (TMP/"Projects"/"Displaced").symlink_to(scratch)
        assert len(data(browse=True,query="Apricot",refresh=True)["items"]) == 2
        assert not data(browse=True,query="Displaced")["items"]
        assert data(browse=True,query=str(scratch))["items"]
        other = data(browse=True,query=str(korean))["items"][0]
        assert call("workfolders/remember",dict(folder=other,alias="별빛"))[0]==200
        for args in ({"thread":1},{"project":"별빛"},{"room":"별빛"}):
            implicit = data(text="신청 화면을 고쳐줘",**args)
            assert implicit["state"]=="found" and implicit["items"][0]["stamp"] == other["stamp"], implicit
            for text in ("apricot~~수정해줘", "Apricot홈페이지를 수정해줘", "apricot 앱 화면을 수정해줘"):
                conflict = data(text=text,**args)
                assert conflict["state"]=="pick" and len(conflict["items"])==2, conflict
                assert conflict["alias"].lower()=="apricot" and not conflict["remembered"]
                assert all(row["stamp"]!=other["stamp"] for row in conflict["items"])
            for unknown in ("Blueberry 프로젝트를 수정해줘", "Blueberry홈페이지를 수정해줘",
                            "Blueberry 음악회 페이지를 고쳐 줘", "Blueberry~~수정해줘"):
                missing = data(text=unknown, **args)
                assert missing["state"] == "pick" and not missing["items"], missing
        assert call("workfolders/remember",dict(forget=True,alias="별빛"))[0]==200
        assert data(text="달빛에서 글을 찾아줘",thread=1)["state"] == "pick"
        print("PASS explicit project inside a different room, generated copies excluded and nested source markers",flush=True)
        assert data(text="요청 #42 결과를 모아 완료한 내용과 남은 쟁점을 정리해 줘.", project="Apricot")["state"] == "none"
        assert data(text="진행 결과 모아줘", project="Apricot")["state"] == "none"
        assert data(text="지금 어디까지 했어?\n(프로젝트: Apricot)")["state"] == "none"
        assert data(text="문제를 고쳐줘\n(프로젝트: Apricot)")["state"] == "pick"
        assert call("capture", standard)[1] == out
        request = dict(standard,rid="workfolders-ambiguous")
        assert call("capture",request)[0]==409
        second = next(i for i in found["items"] if Path(i["path"]).samefile(alternate))
        reference = data(browse=True,query="학교 자료",refresh=True)["items"][0]
        assert call("capture",dict(request,folder=dict(first,stamp="stale")))[0]==409
        assert call("capture",dict(request,folder=dict(first,refs=[first])))[0]==409
        assert call("capture",dict(request,folder=dict(first,refs=[dict(reference,stamp="stale")])))[0]==409
        choice = dict(second,refs=[reference])
        chosen = dict(request,folder=choice)
        code, out = call("capture",chosen)
        assert code==200 and out["folder"]["refs"][0]["path"] == reference["path"]
        assert runs(alternate,reference["path"]), (TMP, [r[0] for r in rows()])
        assert data(text=natural)["state"]=="pick"  # a one-off override doesn't change defaults
        print("PASS name collision, no dispatch on ambiguity, changed folders, separate reference and explicit override",flush=True)
        assert call("workfolders/remember",dict(folder=first,alias="Apricot"))[0]==200
        stop(proc)
        proc=start()
        again = data(text=natural)
        assert again["state"]=="found" and again["remembered"] and again["items"][0]["path"]==first["path"]
        assert data(text=natural, project="다른 작업")["state"] == "pick"
        for params in (dict(project="Apricot"),dict(query="apricot")):
            manual = data(browse=True,**params)
            assert manual["remembered"] and manual["alias"] == "Apricot" and manual["items"], manual
        assert call("capture",chosen)[1]==out
        assert call("workfolders/remember",dict(forget=True,alias="apricot"))[0]==200
        assert data(text=natural)["state"]=="pick"
        assert not data(browse=True,project="Apricot")["remembered"]
        print("PASS restart, remembered split from one-time folder, idempotent reply and forget",flush=True)
        tasks = [dict(text="자료를 확인해줘", targets=[dict(title="목표 확인"),dict(title="문서 작성")], folder=x,
                      perm=("super","read")[i], rid="workfolders-race-%d"%i) for i,x in enumerate((first,second))]
        with ThreadPoolExecutor(2) as pool:
            result = list(pool.map(lambda body:call(project_send,body),tasks))
        for i, (status, res) in enumerate(result):
            assert status==200,res
            assert res["perm"]["level"]==tasks[i]["perm"]
            for part in res["parts"]:
                chk=call("permissions/of?job=%d"%part["id"])[1]
                context=call("jobs/%d?desktop=1"%part["id"])[1]["job"]["requestContext"]
                assert context["permission"] == tasks[i]["perm"]
                assert context["path"].endswith("/Apricot") and context["path"].startswith("~/"), context
                assert "stamp" not in context
                assert chk["level"] == tasks[i]["perm"] and chk["from"]=="entry",chk
                assert call("internal/super?job=%d"%part["id"])[1]["on"] == (i==0)
            with sqlite3.connect(DATA/"hub.db") as db:
                rec = json.loads(db.execute("SELECT v FROM kv WHERE k=?", ("folder:entry:%s"%res["entry"],)).fetchone()[0])
                assert rec["path"] == tasks[i]["folder"]["path"]
                assert db.execute("SELECT count(*) FROM jobs WHERE entry_id=?",(res["entry"],)).fetchone()[0] == 2
        talk = call("capture",dict(text="자료 제목이 뭐였지?",room="별빛",folder=first,perm="read",rid="workfolders-talk"))
        assert talk[0] == 200 and talk[1].get("talk"), talk
        with sqlite3.connect(DATA/"hub.db") as db:
            for key in ("id","reply_id"):
                rec = json.loads(db.execute("SELECT v FROM kv WHERE k=?",("folder:talk:%s"%talk[1]["talk"][key],)).fetchone()[0])
                assert rec["path"]==first["path"]
                assert json.loads(db.execute("SELECT v FROM kv WHERE k=?",("reqperm:talk:%s"%talk[1]["talk"][key],)).fetchone()[0]) == "read"
        assert call("capture",dict(chosen,perm="typo",rid="invalid-permission-1"))[0]==400
        assert call("capture",dict(chosen,**{"from":"shortcut","perm":"basic","rid":"iphone-shortcut-1"}))[1]["folder"]["path"] == second["path"]
        print("PASS simultaneous assignment, independent receipts and coordinator conversation binding",flush=True)
        assert call("workfolders/remember",dict(folder=second,alias="Apricot"))[0]==200
        alternate.rename(alternate.parent/"Old")
        alternate.mkdir()
        assert data(text=natural)["state"]=="pick"
        assert call("capture",dict(chosen,rid="workfolders-moved"))[0]==409
        print("PASS same path replaced by another folder is not reused",flush=True)
    finally:
        stop(proc)


if __name__ == "__main__":
    test()
