"""Exercise the production HTTP/worker pipeline in an empty Mac home.
The fake AI records its actual working directory. No user files are visited.
An automatic lookup never stops a message: it finds one folder, or leaves candidates for the AI.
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

env.update(PLOP_SITE_ROOT=str(TMP/"test-branches"), PLOP_SITE="1", PLOP_SIGNAL="0",
           PLOP_SELF_UPDATE="0", HOME=str(TMP), PLOP_CONFIG=str(DATA/"config.json"))
log = TMP/"ai-where.jsonl"
fake.write_text('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, TMP/"probe.py"))
(TMP/"probe.py").write_text("""import os,sys,runpy,json
with open(%r,"a") as f:
 f.write(json.dumps([os.getcwd(),[s for s in sys.argv if '작업 위치]' in s or '작업 폴더]' in s or '맞는 폴더' in s]],ensure_ascii=False)+"\\n")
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


def maybe(result, *folders):
    """The lookup did not decide, and hands exactly these folders to the AI."""
    got = {Path(row["path"]).resolve() for row in result.get("maybe") or []}
    return result["state"] == "none" and not result["items"] and got == {f.resolve() for f in folders}


def test_parts_of_a_job():
    """A mission works where its project works, a further piece where the lines it came from work."""
    sys.path.insert(0, str(ROOT))
    import workfolders as wf

    class Kv(dict):
        set = dict.__setitem__

        def job(self, jid):
            return {"id": jid, "entry_id": 9}

    here, there = {"path": "/a", "stamp": "1"}, {"path": "/b", "stamp": "2"}
    kv = Kv({"folder:entry:9": here, "folder:job:1": there, "folder:job:2": {}, "folder:job:5": there})
    at = lambda jid, parent=None: (wf.of_job(kv, dict(kv.job(jid), parent=parent)) or {}).get("path")
    assert [at(1), at(2), at(3), at(4, 1), at(4, 2), at(4, 3)] == ["/b", None, "/a", "/b", None, "/a"]
    for jobs, new in (([1], 11), ([1, 5], 12), ([1, 2], 13), ([3], 14)):
        wf.split(kv, jobs, new)
    assert [at(n) for n in (11, 12, 13, 14)] == ["/b", "/b", None, "/a"]
    print("PASS missions and further pieces of one job", flush=True)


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
            conflict = data(text=text,project="다른 일")   # a room does not silently move to another source
            assert maybe(conflict, folder), (text,conflict)
        for text in ("일정수정해줘", "내용을수정해줘", "로그인 화면을 개선해 줘", "보내기 버튼 색깔 수정해줘",
                     "오늘 회의 내용 간단하게 정리해줘", "Fix a typo on the login screen",
                     "플롭 맥 버전에서 프로젝트 필터를 누르면 필터가 사라짐",
                     "그리고 폴더 자동으로 했는데, 폴더 자동으로 안골라주고 폴더 없이를 선택해야해",
                     "맥 앱에서 폴더 자동 설정 수정해줘"):
            assert data(text=text)["state"] == "none", text
            assert data(text=text, project="플롭")["state"] == "none", (text, "플롭")
        assert data(text="폴더 설정에서 자동 찾기가 안돼", project="플롭")["state"] == "none"
        assert data(text="전시 사진 오류 고치기 주제=SHOP 목적=사진관")["state"] == "none"
        # An ordinary word of the sentence may equal a directory name. A comparison names what to follow, not what to change.
        for word in ("디자인", "서버", "소리", "물방울"):
            (WORK/word).mkdir()
        for text in ("설정 화면 디자인 좀 다듬어 줘", "서버 꺼지면 알려 주는 앱 만들어 줘", "소리 나는 버튼 수정해줘", "물방울 화면 고쳐줘",
                     "apricot처럼 생긴 메모 앱 만들어줘", "apricot 같은 느낌으로 새 앱 만들어줘", "달빛 앱처럼 깔끔한 새 앱 만들어줘",
                     "https://example.com/apricot/share 이거 보고 비슷한 앱 있나 찾아줘"):
            for project in ("", "다른 일"):
                got = data(text=text, project=project, refresh=True)
                assert got["state"] == "none" and not got.get("maybe"), (text, project, got)
        got = data(text="디자인 폴더 정리해줘", refresh=True)   # called a folder
        assert got["state"] == "found" and Path(got["items"][0]["path"]).samefile(WORK/"디자인"), got
        got = data(text="~/Projects/Apricot에서 버그 고쳐줘")
        assert got["state"] == "found" and Path(got["items"][0]["path"]).samefile(primary), got
        for text in ("~/Projects/Apricot 폴더에서 ~/Projects/CSS 폴더로 옮겨줘", "~/Desktop/새자료 폴더 만들고 사진 옮겨줘"):
            assert data(text=text)["state"] == "none", text   # the paths are in the text, the AI reads them
        assert data(text="apricot수정해줘")["state"] == "found"
        assert data(text="APRICOT홈페이지를 수정해줘")["state"] == "found"
        assert data(text="화면 코드를 수정해줘",project="미연결")["state"] == "none"
        initial = data(text=natural)
        assert initial["state"] == "found" and len(initial["items"]) == 1, initial
        first = initial["items"][0]
        assert initial["home"]["short"].startswith("~/"), initial["home"]
        assert "Node" in first["kind"] and Path(first["path"]).samefile(primary)
        assert data(text="apricot을 수정해줘")["items"][0]["stamp"] == first["stamp"]
        assert data(text="다른프로젝트를 위한 새 프로젝트 생성")["state"] != "found"
        assert data(text='폴더 "%s"를 조사해 줘' % ref)["state"]=="found"
        # 맞는 폴더가 없으면 사람을 세우지 않는다. 무엇을 말한 것인지는 AI 가 읽는다
        for text in ("없는이름 프로젝트의 기능을 수정해줘", "항상 위에 떠 있는 타이머 앱 만들어줘", "강아지 산책 도와주는 앱 만들어줘"):
            assert data(text=text)["state"] == "none", text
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
                assert maybe(result, repo, app), result
                assert {row["kind"].split(" · ")[0] for row in result["maybe"]} == {"Apps Script", "웹·Node.js"}
        ko = TMP/"Documents"/"개발"/uni.normalize("NFD", "이른 별")
        ko.mkdir(parents=True)
        assert data(text="이른 별수정해줘")["state"] == "found"
        assert data(text="CloudBerry 결과 모아줘", project="별빛")["state"] == "none"
        nested = TMP/"Projects"/"Sundial"/"Sundial"   # an Xcode project keeps its sources in a folder of the same name
        nested.mkdir(parents=True)
        (nested.parent/".git").mkdir()
        got = data(text="Sundial 앱 버그 고쳐줘", refresh=True)
        assert got["state"] == "found" and Path(got["items"][0]["path"]).samefile(nested.parent), got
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
        assert maybe(found, primary, alternate), found
        assert any("Apps Script" in item["kind"] for item in found["maybe"])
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
                assert maybe(conflict, korean, primary, alternate), conflict   # this room's folder comes first
                assert conflict["maybe"][0]["stamp"]==other["stamp"] and [n.lower() for n in conflict["names"]]==["apricot"]
            for unknown in ("Blueberry 프로젝트를 수정해줘", "Blueberry홈페이지를 수정해줘",
                            "Blueberry 음악회 페이지를 고쳐 줘", "Blueberry~~수정해줘"):
                missing = data(text=unknown, **args)
                assert maybe(missing, korean), missing   # the room's folder is not used silently for another name
        assert call("workfolders/remember",dict(forget=True,alias="별빛"))[0]==200
        assert maybe(data(text="달빛에서 글을 찾아줘",thread=1), korean)
        print("PASS explicit project inside a different room, generated copies excluded and nested source markers",flush=True)
        assert data(text="요청 #42 결과를 모아 완료한 내용과 남은 쟁점을 정리해 줘.", project="Apricot")["state"] == "none"
        assert data(text="진행 결과 모아줘", project="Apricot")["state"] == "none"
        assert data(text="지금 어디까지 했어?\n(프로젝트: Apricot)")["state"] == "none"
        assert maybe(data(text="문제를 고쳐줘\n(프로젝트: Apricot)"), primary, alternate)
        assert call("capture", standard)[1] == out
        code, open_end = call("capture", dict(standard,rid="workfolders-ambiguous"))
        assert code==200 and "folder" not in open_end and open_end["parts"], open_end
        jid = open_end["parts"][0]["id"]
        for _ in range(130):   # the AI is told both, and starts in the usual place
            told = [system for cwd, system in rows() if system and str(primary) in system[0] and str(alternate) in system[0]]
            if told:
                break
            time.sleep(.12)
        assert told and "하나 골라" in told[0][0], [r[0] for r in rows()]
        assert "path" not in (call("jobs/%d?desktop=1"%jid)[1]["job"].get("requestContext") or {})
        request = dict(standard,rid="workfolders-chosen")
        second = next(i for i in found["maybe"] if Path(i["path"]).samefile(alternate))
        reference = data(browse=True,query="학교 자료",refresh=True)["items"][0]
        assert call("capture",dict(request,folder=dict(first,stamp="stale")))[0]==409
        assert call("capture",dict(request,folder=dict(first,refs=[first])))[0]==409
        assert call("capture",dict(request,folder=dict(first,refs=[dict(reference,stamp="stale")])))[0]==409
        choice = dict(second,refs=[reference])
        chosen = dict(request,folder=choice)
        code, out = call("capture",chosen)
        assert code==200 and out["folder"]["refs"][0]["path"] == reference["path"]
        assert runs(alternate,reference["path"]), (TMP, [r[0] for r in rows()])
        assert maybe(data(text=natural), primary, alternate)  # a one-off override doesn't change defaults
        print("PASS name collision reaches the AI with its candidates, changed folders, separate reference and explicit override",flush=True)
        assert call("workfolders/remember",dict(folder=first,alias="Apricot"))[0]==200
        stop(proc)
        proc=start()
        again = data(text=natural)
        assert again["state"]=="found" and again["remembered"] and again["items"][0]["path"]==first["path"]
        assert maybe(data(text=natural, project="다른 작업"), primary)
        for params in (dict(project="Apricot"),dict(query="apricot")):
            manual = data(browse=True,**params)
            assert manual["remembered"] and manual["alias"] == "Apricot" and manual["items"], manual
        assert call("capture",chosen)[1]==out
        assert call("workfolders/remember",dict(forget=True,alias="apricot"))[0]==200
        assert maybe(data(text=natural), primary, alternate)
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
            with sqlite3.connect(DATA/"plop.db") as db:
                rec = json.loads(db.execute("SELECT v FROM kv WHERE k=?", ("folder:entry:%s"%res["entry"],)).fetchone()[0])
                assert rec["path"] == tasks[i]["folder"]["path"]
                assert db.execute("SELECT count(*) FROM jobs WHERE entry_id=?",(res["entry"],)).fetchone()[0] == 2
        talk = call("capture",dict(text="자료 제목이 뭐였지?",room="별빛",folder=first,perm="read",rid="workfolders-talk"))
        assert talk[0] == 200 and talk[1].get("talk"), talk
        with sqlite3.connect(DATA/"plop.db") as db:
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
        gone = data(text=natural)   # the message still goes through, and the AI hears that the folder is missing
        assert gone["state"]=="none" and not gone.get("maybe") and Path(gone["lost"]).samefile(alternate), gone
        assert call("capture",dict(chosen,rid="workfolders-moved"))[0]==409
        print("PASS same path replaced by another folder is not reused",flush=True)
    finally:
        stop(proc)


if __name__ == "__main__":
    test_parts_of_a_job()
    test()
