"""플롭-332: 새로 더한 화면 요소가 이름을 적지 않아도 큰 방울 뒤로 비치는가(방울이 굴절시켜 보여 주는 화면 사본에 담기는가).
쓰는 법: python3 tests/mirror_web_test.py   (Chrome 이 없으면 건너뜀. 바깥으로는 아무것도 보내지 않고, 시험 쪽은 스스로 끝난다)"""
import json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
if not os.path.exists(CHROME):
    print("Chrome 없음, 건너뜀"); sys.exit(0)
src = open(os.path.join(HERE, "..", "web", "index.html"), encoding="utf-8").read()
# Inspect the observer installed by the production page.
tap = "window.__t={mirOps:mirOps,get dirty(){return mirDirty},set dirty(v){mirDirty=v;mirUntil=0}};\n"
at = src.index("window.__plop={")
SCENE = r"""
<pre id="__out" style="display:none"></pre>
<script>
(function(){
  var css=document.createElement('style');
  css.textContent='.zz-any{position:absolute;left:40px;top:300px;width:200px;height:90px;background:rgb(120,120,120);border:2px solid rgb(90,90,90);border-radius:20px}'
    +'.zz-line{position:absolute;left:10px;top:10px;width:30px;height:30px;border-top:2px solid rgb(90,90,90)}'
    +'.zz-dot::after{content:"";position:absolute;left:60px;top:20px;width:9px;height:9px;background:rgb(90,90,90)}'
    +'.zz-chev{position:absolute;left:100px;top:20px;width:20px;height:20px}.zz-chev::before{content:"";display:block;width:7px;height:7px;border-top:2px solid rgb(90,90,90);border-right:2px solid rgb(90,90,90);transform:rotate(45deg)}'
    +'.zz-sh{position:absolute;left:130px;top:40px;width:30px;height:20px;box-shadow:0 0 0 1px rgba(90,90,90,.8)}'
    +'.zz-hid{position:absolute;left:5px;top:60px;width:33px;height:11px;background:rgb(90,90,90);opacity:0}'
    +'.zz-above{position:absolute;left:0;top:500px;width:77px;height:9px;background:rgb(90,90,90);z-index:99}';
  document.head.appendChild(css);
  setTimeout(function(){ var t=window.__t, o={};
    t.dirty=false;
    var e=document.createElement('div'); e.className='zz-any';
    e.innerHTML='<b class="lab tuck" style="opacity:1">접힌글</b>새기능글<i class="zz-line"></i><i class="zz-dot"></i><i class="zz-chev"></i><i class="zz-sh"></i><i class="zz-hid"></i><svg style="position:absolute;left:70px;top:50px" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#555"><path d="M1 2L3 5"/></svg>';
    document.getElementById('v-flow').appendChild(e);
    var ab=document.createElement('div'); ab.className='zz-above'; document.querySelector('.views').appendChild(ab);
    Promise.resolve().then(function(){ o.dirty=t.dirty; e.style.transition='none';
      var ops=t.mirOps(null), by=function(k,f){ return ops.some(function(x){ return x[0]===k&&f(x) }) };
      // Convert CSS pixels to the same scene units as the water shader, rounded to .01.
      var ratio=e.getBoundingClientRect().width;
      var measured=ops.find(x=>x[0]==='r'&&Math.abs(x[5]-ratio)<2&&Math.abs(x[6]-90)<2);
      var scale=measured?measured[5]/ratio:1;
      function size(x,w,h){return Math.abs(x[5]-scale*w)<.025&&Math.abs(x[6]-scale*h)<.025}
      o.flat=ops.every(function(x){ return x.every(function(v){ return typeof v!=='object' }) });
      o.text=by('t',function(x){ return x[9]==='새기능글' });
      o.ground=by('r',function(x){ return Math.abs(x[5]-204)<2||Math.abs(x[5]-200)<2 });
      o.border=by('s',function(x){ return x[3]===2 });
      o.line=by('l',function(x){ return x[3]===2 });
      o.pseudo=by('r',function(x){ return size(x,9,9) });
      o.chevron=by('l',function(x){ return x.length>12 });
      o.shadow=by('b',function(x){ return size(x,30,20) });
      o.icon=by('p',function(x){ return x[1]==='M1 2L3 5' });
      o.hidden_left_out=!by('r',function(x){ return size(x,33,11) });
      o.above_left_out=!by('r',function(x){ return size(x,77,9) });
      o.tucked_left_out=!by('t',function(x){ return x[9]==='접힌글' });
      o.typed=by('t',function(x){ return x[9]===document.getElementById('ta').placeholder });
      document.getElementById('__out').textContent=JSON.stringify(o) }) },1500);
})();
</script>"""
with tempfile.TemporaryDirectory(prefix="plop-mirror-") as d:
    page = os.path.join(d, "t.html")
    with open(page, "w", encoding="utf-8") as f:
        f.write(src[:at] + tap + src[at:] + SCENE)
    r = subprocess.run([CHROME, "--headless=new", "--use-mock-keychain", "--no-first-run", "--mute-audio", "--host-resolver-rules=MAP * ~NOTFOUND", "--user-data-dir=" + os.path.join(d, "p"),
                        "--window-size=430,932", "--virtual-time-budget=4000", "--dump-dom", "file://" + page + "#demo"], capture_output=True, text=True)
m = re.findall(r'<pre id="__out"[^>]*>(\{[^<]*)', r.stdout)
assert m, "화면이 열리지 않음: " + r.stderr[-300:]
out = json.loads(m[-1])
bad = [k for k, v in out.items() if not v]
assert not bad, "방울 뒤로 비치지 않는 것: %s" % bad
print("ok 방울 뒤 비침 %d가지" % len(out))
