"""플롭-391: 대화창을 여닫을 때 작은 방울이 큰 방울에 다가갔다 물러났다 들어가는가(네 가지), 답 방울이 큰 방울에서 여러 가지로 나오는가(다섯 가지),
사진을 붙여 보내면 방울이 생기는 순간 글 칸과 사진 칸이 비는가, 그리고 어느 것도 방울을 남기지 않는가.
쓰는 법: python3 tests/drop_feint_test.py   (Chrome 이 없으면 건너뜀. 바깥으로는 아무것도 보내지 않고, 시험 쪽은 스스로 끝난다)"""
import json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
if not os.path.exists(CHROME):
    print("Chrome 없음, 건너뜀"); sys.exit(0)
src = open(os.path.join(HERE, "..", "web", "index.html"), encoding="utf-8").read()
# 화면 시계를 가짜로 바꿔 한 장면(1/60초)씩 밟는다(drop_join_test.py 와 같은 것)
CLOCK = re.search(r'CLOCK = """(.*?)"""', open(os.path.join(HERE, "drop_join_test.py"), encoding="utf-8").read(), re.S).group(1)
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
  function send(t){ E("ta.value="+JSON.stringify(t)+";sendFit();fitTa();go()") }
  function fx(f,p){ E("window.plopFx={feint:'"+f+"',pop:'"+p+"'}") }
  function stray(){ return E('balls.filter(function(b){ return b.melt||(b.free&&b!==tail&&!b.frag&&!b.lobe) }).length') }
  var IN="balls.filter(function(b){ return b.path&&b.path.ez&&b.free })[0]";
  function gapOf(s){ return E('(function(){ var b='+s+'; return b?Math.hypot(b.x-main.x,b.y-main.y)-main.r-b.r:null })()') }
  // 다가감 -> 물러남 -> 들어감: 다가가다가 가장 많이 도로 멀어진 만큼(back)과, 그 직전에 가장 가까웠던 틈(lo)
  function shape(g){ var mn=1e9, lo=1e9, back=0; for(var i=0;i<g.length;i++){ mn=Math.min(mn,g[i]); if(g[i]-mn>back){ back=g[i]-mn; lo=mn } } return {lo:lo,back:back} }
  E('noDraw=true'); run(150);
  send('고객 상담 일정표 만들어줘, 방학 연수 찾아봐줘'); run(900); o.has_jobs=E('D.jobs.length')>=1;
  E("D.talk.push({id:'q1',role:'me',text:'비 와?',done:true,at:'16:00'},{id:'r1',role:'hub',text:'예시 화면이에요.',done:true,at:'16:00'});talkRender()");
  // 1 대화창 열기: 일 방울이 큰 방울로 (네 가지)
  ['tap','twice','round','bounce'].forEach(function(kd){ fx(kd,'drip'); E('talkOpen(true)'); var g=[], n;
    n=run(200,function(){ var v=gapOf('D.jobs[0]._ball'); if(E('D.jobs[0]._ball.path')) g.push(v); return !E('D.jobs.every(function(j){ return !j._ball||j._ball.av===0 })') });
    var s=shape(g); o['open_'+kd]=n<165&&s.lo<26&&s.back>=3; o['open_'+kd+'_v']=[n,Math.round(s.lo),Math.round(s.back)];
    run(120); E('talkOpen(false)'); run(220) });
  // 2 대화창 닫기: 말풍선의 방울이 큰 방울로 (네 가지)
  ['tap','twice','round','bounce'].forEach(function(kd){ fx(kd,'drip'); E('talkOpen(true)'); run(200); E('talkOpen(false)'); var g=[], seen=false, n, pk=0;
    n=run(260,function(){ var has=E('!!'+IN); if(has){ seen=true; g.push(gapOf(IN)) } pk=Math.max(pk,E('Math.hypot(main.q1,main.q2)')); return !(seen&&!has&&!E('balls.some(function(b){ return b.melt })')) });
    var s=shape(g); o['shut_'+kd]=seen&&n<195&&s.lo<14&&s.back>10&&pk>.1; o['shut_'+kd+'_v']=[n,Math.round(s.lo),Math.round(s.back),+pk.toFixed(2)];
    run(200); o['shut_'+kd+'_clean']=stray()===0&&E('!bubLive') });
  // 3 답 방울이 큰 방울에서 나온다 (다섯 가지): 자리에 내려앉고, 늘어난 막이나 뒤따른 방울이 남지 않는다
  E("D.jobs.slice().forEach(function(j){ complete(j,'gone') });layout()"); run(260); E('talkOpen(true)'); run(200);
  ['drip','again','tear','spit','twin'].forEach(function(kd){ fx('tap',kd); E("document.getElementById('tkNew').onclick()"); run(40); send('오늘 날씨 어때?'); var t0=-1, land=-1, far=0;
    run(700,function(i){ var f=E('balls.some(function(b){ return b.path&&b.path.fall })'); if(t0<0&&f) t0=i; if(t0>=0&&!f&&E('!balls.some(function(b){ return b.any&&b.free })')){ land=i; return false } });
    o['pop_'+kd]=t0>0&&land>t0&&land-t0<225; o['pop_'+kd+'_v']=land-t0; run(240); o['pop_'+kd+'_clean']=stray()===0&&E('!busy') });
  // 4 힘주는 도중(스타킹) 대화창을 닫아도 늘어난 막이 남지 않는다
  fx('tap','tear'); E("document.getElementById('tkNew').onclick()"); run(40); send('내일 뭐 해?'); run(700,function(){ return !E('balls.some(function(b){ return b.path&&b.path.stop })') }); run(14);
  o.tear_mid=E('balls.some(function(b){ return b.path&&b.path.stop })'); E('talkOpen(false)'); run(260); o.tear_shut_clean=stray()===0; E('talkOpen(true)'); run(300);
  // 5 고루 섞인다: 같은 것이 연달아 나오지 않고, 다섯 번이면 다섯 가지가 다 나온다
  E('window.plopFx=null'); var seq=[]; for(var i=0;i<20;i++) seq.push(E("fxPick('pop',POPS)"));
  o.mixed=seq.every(function(v,i){ return !i||v!==seq[i-1] })&&[0,5,10,15].every(function(k){ return seq.slice(k,k+5).sort().join()==='again,drip,spit,tear,twin' });
  // 6 사진·영상을 붙여 보내면: 방울이 생기는 순간 글 칸과 사진 칸이 비고, 붙인 것의 모습이 방울로 간다
  E('talkOpen(false)'); run(260);
  E("AT.push({kind:'img',type:'image/jpeg',data:'',size:1000,thumb:'',q:1},{kind:'vid',type:'video/mp4',data:'',size:5200000,q:2});attDraw()"); run(10); o.att_shown=!E('attRow.hidden');
  send('이 사진 보고 안내문 써 줘'); run(2);
  o.att_empty_at_once=E('attRow.hidden')&&E('AT.length')===0&&E('ta.value')===''&&E('!!(thr&&thr.bead)'); o.att_flies=document.querySelectorAll('body > .att-c').length===2;
  document.getAnimations().forEach(function(a){ if(a.onfinish) a.onfinish() }); o.att_gone=document.querySelectorAll('body > .att-c').length===0;   // 다 날아간 뒤에는 그 모습도 없다
  run(1200);
  o.no_nan=E('balls.every(function(b){ return isFinite(b.x+b.y+b.r) })')&&E('isFinite(main.q1+main.q2)');
  }catch(e){ o={error:false,why:String(e&&e.stack||e)} }
  document.getElementById('__out').textContent=JSON.stringify(o) },1500);
</script>"""
with tempfile.TemporaryDirectory(prefix="plop-feint-") as d:
    page = os.path.join(d, "t.html")
    with open(page, "w", encoding="utf-8") as f:
        f.write(src[:head] + CLOCK + src[head:at] + TAP + src[at:] + SCENE)
    r = subprocess.run([CHROME, "--headless=new", "--use-mock-keychain", "--no-first-run", "--mute-audio", "--host-resolver-rules=MAP * ~NOTFOUND", "--user-data-dir=" + os.path.join(d, "p"),
                        "--window-size=430,932", "--virtual-time-budget=5000", "--dump-dom", "file://" + page + "#demo"], capture_output=True, text=True)
m = re.findall(r'<pre id="__out"[^>]*>(\{[^<]*)', r.stdout)
assert m, "화면이 열리지 않음: " + r.stderr[-300:]
out = json.loads(m[-1])
bad = [k for k, v in out.items() if not k.endswith("_v") and not v]
assert not bad, "안 되는 것: %s  %s" % (bad, out)
print("ok 물러났다 들어가기·튀어나오기·붙인 것 %d가지" % len([k for k in out if not k.endswith("_v")]))
