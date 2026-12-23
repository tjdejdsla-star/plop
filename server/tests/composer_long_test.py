"""플롭-430: 웹 입력칸에 열 줄 넘는 글을 쓰고 키보드를 띄워도 최대 높이에서 멈추고 안에서 스크롤되며, 보내기 단추가 키보드 위에 보여 실제로 보내지는지 확인.
쓰는 법: PLOP_RAM_GATE=0 python3 tests/composer_long_test.py"""
import json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
if not os.path.exists(CHROME):
    print("Chrome 없음, 건너뜀"); sys.exit(0)
src = open(os.path.join(HERE, "..", "web", "index.html"), encoding="utf-8").read()

SCENE = r"""
<pre id="__out" style="display:none"></pre>
<script>
(function(){
  setTimeout(function(){
    var ta=document.getElementById('ta'), send=document.getElementById('send'), scr=document.querySelector('.screen'), comp=document.getElementById('composer');
    comp.style.transition='none';
    var lines=[]; for(var i=1;i<=12;i++) lines.push(i+'줄: 긴 글을 입력해도 입력칸이 최대 높이에서 멈추고 보내기 단추가 보여야 해요');
    if(window.__plop&&__plop.kb) __plop.kb(300);
    ta.value=lines.join('\n');
    ta.dispatchEvent(new Event('input',{bubbles:true}));
    ta.scrollTop=40;
    ta.value+='\n13줄: 추가 입력';
    ta.dispatchEvent(new Event('input',{bubbles:true}));
    setTimeout(function(){
      var cs=getComputedStyle(ta), sr=scr.getBoundingClientRect(), br=send.getBoundingClientRect();
      var before={
        overflow_auto: cs.overflowY==='auto'||cs.overflowY==='scroll',
        capped: ta.offsetHeight<=108,
        scrollable: ta.scrollHeight>ta.clientHeight,
        scroll_kept: ta.scrollTop>0,
        send_enabled: !send.disabled,
        send_above_kb: br.bottom <= sr.bottom - 300 + 2 && br.top >= sr.top,
        _debug: {sr_bottom: Math.round(sr.bottom), br_top: Math.round(br.top), br_bottom: Math.round(br.bottom), ta_h: ta.offsetHeight, kb_class: scr.className, kb_var: scr.style.getPropertyValue('--kb'), comp_tf: getComputedStyle(document.getElementById('composer')).transform, comp_bot: getComputedStyle(document.getElementById('composer')).bottom}
      };
      send.click();
      setTimeout(function(){
        var after={
          sent_cleared: ta.value==='' || send.disabled===true
        };
        document.getElementById('__out').textContent=JSON.stringify(Object.assign(before, after));
      }, 900);
    }, 450);
  }, 1500);
})();
</script>"""

with tempfile.TemporaryDirectory(prefix="plop-composer-") as d:
    page = os.path.join(d, "t.html")
    with open(page, "w", encoding="utf-8") as f:
        f.write(src + SCENE)
    r = subprocess.run(
        [CHROME, "--headless=new", "--use-mock-keychain", "--no-first-run", "--mute-audio",
         "--host-resolver-rules=MAP * ~NOTFOUND",
         "--user-data-dir=" + os.path.join(d, "p"),
         "--window-size=390,844", "--virtual-time-budget=5000",
         "--dump-dom", "file://" + page + "#demo"],
        capture_output=True, text=True,
    )
m = re.findall(r'<pre id="__out"[^>]*>(\{[^<]*)', r.stdout)
assert m, "화면이 열리지 않음: " + r.stderr[-300:]
out = json.loads(m[-1])
bad = [k for k, v in out.items() if k != "_debug" and not v]
assert not bad, "실패 항목: %s (%s)" % (bad, out)
print("ok 긴 글 입력·보내기 %d가지 (%s)" % (len(out) - 1, out.get("_debug")))
