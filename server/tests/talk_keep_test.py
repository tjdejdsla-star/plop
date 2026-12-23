"""플롭-429·877: 들어가고 나오는 움직임이 예전의 1.5배인가(SLOW), 답이 다 보인 뒤 길이에 맞춰 머물다 들어가는가, 그 전에 큰 방울을 누르거나 밀어 올리면 바로 들어가는가,
만지거나 글을 쓰는 동안에는 세지 않는가, 직접 연 대화는 그대로 있는가, 긴 답이 첫 줄부터 보이고 끝을 본 뒤에야 세는가.
쓰는 법: python3 tests/talk_keep_test.py   (Chrome 이 없으면 건너뜀. 바깥으로는 아무것도 보내지 않고, 시험 쪽은 스스로 끝난다)"""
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
  function fx(f,p){ E("window.plopFx={feint:'"+f+"',absorb:'"+f+"',pop:'"+p+"'}") }
  function wet(){ var a=document.querySelectorAll('.tk-plop'); return !!a.length&&a[a.length-1].classList.contains('wet') }
  function ans(s){ window.__a=s; E("sampleReply=function(){ return window.__a };fakeAnswer=function(q,rid){ setTimeout(function(){ talkEvent({id:rid,text:window.__a,done:true}) },1300) }") }
  function fresh(){ E("talkOpen(false)"); run(260); E("document.getElementById('tkNew').onclick()"); run(60) }
  var fell=0; function askNow(s){ fresh(); ans(s); send('오늘 뭐부터 하면 좋을까?'); fell=0; var n=run(1400,function(){ if(E('balls.some(function(b){ return b.path&&b.path.fall })')) fell=1; return !(E('talkOn')&&wet()) }); return n<1400 }
  function shutIn(sec){ return run(sec*60,function(){ return E('talkOn') })/60 }
  function near(v,w,d){ return Math.abs(v-w)<=d }
  E('noDraw=true'); run(150);
  // 1 움직임 1.5배: 무작위를 묶어 두고 예전 빠르기(SLOW 1)와 지금(1.5)을 같은 장면에서 잰다
  var R=Math.random, S=E('SLOW'); o.slow_is=S===1.5;
  send('고객 상담 일정표 만들어줘, 방학 연수 찾아봐줘'); run(900);
  E("D.talk.push({id:'q1',role:'me',text:'비 와?',done:true,at:'16:00'},{id:'r1',role:'hub',text:'예시 화면이에요.',done:true,at:'16:00'});talkRender()");
  Math.random=function(){ return .5 }; E("lifePick=function(){ return 'blink' }");   // 값이 늘 같으면 쉬는 몸짓 고르기(지난번과 다른 것)가 끝나지 않으니 하나로 정해 둔다
  var FE="balls.filter(function(b){ return b.free&&(b.melt||b.path&&b.path.ez) })";
  function times(s){ var t={}, n; E('SLOW='+s);
    ['tap','twice','round','bounce'].forEach(function(kd){ fx(kd,'drip'); E('talkOpen(true)'); t['open_'+kd]=run(400,function(){ return !E('D.jobs.every(function(j){ return !j._ball||j._ball.av===0 })') }); run(200);
      E('talkOpen(false)'); var seen=-1; t['shut_'+kd]=run(500,function(i){ var h=E(FE+'.length'); if(h&&seen<0) seen=i; return !(seen>=0&&!h) }); run(260) });
    fx('tap','drip'); E('talkOpen(true)'); t.well=run(400,function(){ return !wet() }); run(200); E('talkOpen(false)'); run(3); t.back=run(400,function(){ return E('D.jobs.some(function(j){ return j._ball.path||j._ball.aw })') }); run(260); return t }
  function pops(s){ var t={}; E('SLOW='+s); ['drip','again','tear','spit','twin'].forEach(function(kd){ fx('tap',kd); E("document.getElementById('tkNew').onclick()"); run(40); send('오늘 날씨 어때?'); var t0=-1, land=-1;
      run(900,function(i){ var f=E('balls.some(function(b){ return b.path&&b.path.fall })'); if(t0<0&&f) t0=i; if(t0>=0&&!f&&E('!balls.some(function(b){ return b.any&&b.free })')){ land=i; return false } }); t['pop_'+kd]=land-t0; run(300) }); return t }
  var a=times(1), b=times(1.5); E('SLOW=1.5'); E("D.jobs.slice().forEach(function(j){ complete(j,'gone') });layout()"); run(260); E('talkOpen(true)'); run(200);
  var c=pops(1), d=pops(1.5); Object.keys(c).forEach(function(k){ a[k]=c[k]; b[k]=d[k] });
  Object.keys(a).forEach(function(k){ var r=b[k]/a[k]; o['x15_'+k]=r>=1.38&&r<=1.62; o['x15_'+k+'_v']=[a[k],b[k],+r.toFixed(2)] });
  Math.random=R; E('window.plopFx=null');
  // 2 짧은 답은 7초, 더 긴 답은 글자 수에 맞춰 머문다. 만진 뒤에도 같은 길이로 다시 센다.
  o.asked=askNow('예시 답이에요.'); o.falls_from_home=!!fell; var s=shutIn(12); o.keep7=near(s,7,.5); o.keep7_v=s;
  var line='전시 준비를 해요.';
  o.asked100=askNow(line.repeat(10)); s=shutIn(20); o.keep100=near(s,17,.5); o.keep100_v=s;
  o.asked200=askNow(line.repeat(20)); run(300);
  E('tkLog').dispatchEvent(new PointerEvent('pointerdown',{bubbles:true}));
  s=shutIn(35); o.restart200=near(s,32,.5); o.restart200_v=s;
  // 3 큰 방울을 누르면 바로
  o.asked3=askNow('예시 답이에요.'); run(60); document.getElementById('tkDrop').click(); o.tap=!E('talkOn'); run(260); o.tap_clean=E('balls.filter(function(b){ return b.melt||(b.free&&b!==tail&&!b.frag&&!b.lobe) }).length')===0;
  // 4 밀어 올리면 바로, 조금만 밀면 돌아온다
  o.asked4=askNow('예시 답이에요.'); run(60); var L=E('tkLog'), stamp=0;
  function tev(t,y){ var T=new Touch({identifier:1,target:L,clientX:200,clientY:y}), e=new TouchEvent(t,{bubbles:true,cancelable:true,touches:t==='touchend'?[]:[T],targetTouches:t==='touchend'?[]:[T],changedTouches:[T]}), v=(stamp+=50); Object.defineProperty(e,'timeStamp',{get:function(){ return v }}); L.dispatchEvent(e) }
  function drag(dy){ tev('touchstart',500); for(var i=1;i<=10;i++){ tev('touchmove',500-dy*i/10); run(3) } var tr=L.style.transform; tev('touchend',500-dy); return tr }
  o.small_follows=/translateY\(-/.test(drag(40)); o.small_stays=E('talkOn')&&L.style.transform===''; run(40);
  o.down_nothing=drag(-80)===''&&E('talkOn'); run(20); drag(120); o.push=!E('talkOn'); run(120); o.push_cleared=L.style.transform===''; run(200);
  // 5 만지면 다시 세고, 글을 쓰는 동안에는 세지 않는다
  o.asked5=askNow('예시 답이에요.'); run(300); L.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true})); s=shutIn(12); o.touch_again=near(s,7,.5); o.touch_again_v=s;
  o.asked6=askNow('예시 답이에요.'); E("ta.value='이어서'"); s=shutIn(10); o.typing_holds=s>9.9; E("ta.value=''"); s=shutIn(12); o.typed_then7=near(s,7,.5);
  // 6 직접 연 대화는 넣을 때까지 그대로
  run(300); E('tkChip').click(); run(60); o.opened=E('talkOn'); s=shutIn(12); o.own_stays=s>11.9;
  // 7 긴 답: 첫 줄(질문)부터 보이고, 더 있다고 알리고, 끝을 본 뒤에야 시간이 흐른다(최대 1분)
  var long=''; for(var i=1;i<=60;i++) long+=i+'째 줄이에요. 길어도 잘리지 않아요.\n'; o.asked7=askNow(long+'끝'); run(90);
  var lr=L.getBoundingClientRect(), q=document.querySelector('.tk-me').getBoundingClientRect(); o.from_start=q.top>=lr.top-1&&L.scrollTop<40; o.more=E("tkMore.classList.contains('on')"); o.roomy=lr.height>300; s=shutIn(10); o.unread_stays=s>9.9;
  L.scrollTop=1e6; L.dispatchEvent(new Event('scroll')); run(20); var plop=document.querySelector('.tk-plop').getBoundingClientRect(); o.to_the_end=plop.bottom<=lr.bottom&&E("!tkMore.classList.contains('on')"); s=shutIn(63); o.read_then60=near(s,59.7,.6); o.read_then60_v=s;
  run(300); o.no_nan=E('balls.every(function(b){ return isFinite(b.x+b.y+b.r) })');
  }catch(e){ o={error:false,why:String(e&&e.stack||e)} }
  document.getElementById('__out').textContent=JSON.stringify(o) },1500);
</script>"""
with tempfile.TemporaryDirectory(prefix="plop-keep-") as d:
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
print("짧은 답 %.2f초, 100자 %.2f초, 200자 만진 뒤 %.2f초, 긴 답 끝까지 내린 뒤 %.2f초" %
      (out['keep7_v'], out['keep100_v'], out['restart200_v'], out['read_then60_v'] + 20/60))
print("ok 1.5배·길이별 시간·직접 넣기·긴 답 %d가지" % len([k for k in out if not k.endswith("_v")]))
