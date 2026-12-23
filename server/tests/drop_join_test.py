"""플롭-389: 글을 치는 동안 큰 방울이 달걀처럼 늘어지지 않는가, 작은 방울이 닿는 순간 큰 방울이 출렁이는가, 들어간 방울이 남지 않는가.
쓰는 법: python3 tests/drop_join_test.py   (Chrome 이 없으면 건너뜀. 바깥으로는 아무것도 보내지 않고, 시험 쪽은 스스로 끝난다)"""
import json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
if not os.path.exists(CHROME):
    print("Chrome 없음, 건너뜀"); sys.exit(0)
src = open(os.path.join(HERE, "..", "web", "index.html"), encoding="utf-8").read()
# 화면 시계를 가짜로 바꿔 한 장면(1/60초)씩 밟는다: 컴퓨터가 느려도 같은 값
CLOCK = """<script>(function(){ var now=0,n=1,q=new Map(),raf=new Map(); performance.now=function(){ return now }; window.__st=window.setTimeout.bind(window);
window.setTimeout=function(f,ms){ q.set(++n,{f:f,at:now+(+ms||0),a:[].slice.call(arguments,2)}); return n }; window.clearTimeout=function(i){ q.delete(i) };
window.setInterval=function(f,ms){ q.set(++n,{f:f,at:now+ms,ms:ms,a:[]}); return n }; window.clearInterval=window.clearTimeout;
window.requestAnimationFrame=function(f){ raf.set(++n,f); return n }; window.cancelAnimationFrame=function(i){ raf.delete(i) };
window.__tick=function(){ now+=1000/60; Array.from(q).sort(function(a,b){ return a[1].at-b[1].at }).forEach(function(e){ if(e[1].at<=now&&q.has(e[0])){ if(e[1].ms) e[1].at=now+e[1].ms; else q.delete(e[0]); if(typeof e[1].f==='function') e[1].f.apply(null,e[1].a) } });
  var r=Array.from(raf.values()); raf.clear(); r.forEach(function(f){ f(now) }) } })()</script>"""
head = src.index("<script>\n(function(){\nfunction Spring")
at = src.index("window.__plop={")
# eval 은 시험용 사본에만 끼운다(진짜 화면에는 없음). 안쪽 변수를 읽으려는 것으로, 아래 적힌 글만 받는다
TAP = "window.__ev=function(s){ return eval(s) };\n"
SCENE = r"""
<pre id="__out" style="display:none"></pre>
<script>
__st(function(){ var E=__ev, o={};
  try{
  function run(n,f){ for(var i=0;i<n;i++){ __tick(); if(f&&f(i)===false) return i } return n }
  function left(){ return E('balls.filter(function(b){ return b.melt }).length') }
  function wave(){ return E('Math.hypot(main.q1,main.q2)') }
  function clear(){ E("D.jobs.slice().forEach(function(j){ complete(j,'gone') });layout()"); run(260) }
  function send(t){ E("ta.value="+JSON.stringify(t)+";sendFit();fitTa();go()") }
  E('noDraw=true'); run(150); clear();
  // 1 한참 쉬다가 글 칸을 누르고 친다
  E("life.awake=0;life.act=T-40;lifeWake();ta.focus();setKb(330)"); var tall=0;
  run(120,function(i){ if(i%8===0) E("ta.value+='글';ta.dispatchEvent(new Event('input'))"); E('prepGL()'); tall=Math.max(tall,E('Math.hypot(vArr[0],vArr[1])')) });
  o.round_while_typing=tall<.09; o.tall=tall;
  E("ta.value='';ta.blur();setKb(0)"); run(90);
  // 2 보내기: 닿는 순간 출렁이고, 그동안 생각 고리는 아직 열리지 않고, 다 가라앉는다
  send('전시회 포스터 문구 써줘'); var go=-1, touch=-1, peak=0, open=-1;
  run(200,function(i){ if(go<0&&E('thr&&thr.bead&&thr.go>=0')) go=i; if(go>=0&&touch<0&&!E('!!thr')) touch=i; if(touch>=0&&i<touch+6) peak=Math.max(peak,wave()); if(touch>=0&&open<0&&E('pnd&&pnd.e>0')) open=i });
  o.sent_in=touch>0&&touch<60; o.fast_flight=touch-go<30; o.rocks_at_touch=peak>.1; o.ring_waits=open-touch>=24; o.none_left=left()===0;
  run(1200); o.still_again=wave()===0&&E('!busy');
  // 3 날아가는 도중 다른 탭으로
  clear(); send('보고서 채점 기준 고쳐줘'); run(120,function(){ return !E('thr&&thr.bead&&thr.bead.path') }); E("show('today')"); run(120);
  o.tab_switch=left()===0&&E('!thr'); E("show('flow')"); run(1200);
  // 4 끝난 일의 방울이 큰 방울로 돌아온다
  E("busy=false"); send('고객 상담 일정표 만들어줘, 방학 연수 찾아봐줘'); run(900);
  var had=E('D.jobs.length'), pk=0; E("complete(D.jobs[0])"); run(150,function(){ pk=Math.max(pk,wave()) }); o.done_comes_home=had>0&&pk>.05&&left()===0&&E('homeUntil===0');
  // 5 대화창이 닫히면 말풍선의 방울이 큰 방울로
  clear(); E("D.talk.push({id:'q1',role:'me',text:'비 와?',done:true,at:'16:00'},{id:'r1',role:'hub',text:'예시 화면이에요.',done:true,at:'16:00'});talkRender();talkOpen(true)"); run(200);
  E("talkOpen(false)"); run(150); o.talk_shut=left()===0&&E('!bubLive');
  o.no_nan=E('balls.every(function(b){ return isFinite(b.x+b.y+b.r) })')&&E('isFinite(main.q1+main.q2)');
  }catch(e){ o={error:false,why:String(e&&e.stack||e)} }
  document.getElementById('__out').textContent=JSON.stringify(o) },1500);
</script>"""
with tempfile.TemporaryDirectory(prefix="plop-join-") as d:
    page = os.path.join(d, "t.html")
    with open(page, "w", encoding="utf-8") as f:
        f.write(src[:head] + CLOCK + src[head:at] + TAP + src[at:] + SCENE)
    r = subprocess.run([CHROME, "--headless=new", "--use-mock-keychain", "--no-first-run", "--mute-audio", "--host-resolver-rules=MAP * ~NOTFOUND", "--user-data-dir=" + os.path.join(d, "p"),
                        "--window-size=430,932", "--virtual-time-budget=4000", "--dump-dom", "file://" + page + "#demo"], capture_output=True, text=True)
m = re.findall(r'<pre id="__out"[^>]*>(\{[^<]*)', r.stdout)
assert m, "화면이 열리지 않음: " + r.stderr[-300:]
out = json.loads(m[-1])
bad = [k for k, v in out.items() if not v]
assert not bad, "안 되는 것: %s  %s" % (bad, out)
print("ok 작은 방울 합쳐짐 %d가지" % len(out))
