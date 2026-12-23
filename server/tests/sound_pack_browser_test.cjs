// Run against the local web bundle and an empty stream. Capture AudioBuffer
// data before output so the test never makes a sound on the user's speakers.
const fs = require('node:fs'), assert = require('node:assert/strict');
const {chromium,webkit} = require(process.env.PW || 'playwright-core');
const web = __dirname + '/../web';
const state = {asks:[], jobs:[], done:[], worker:'idle', msgs:[], talk:[], mine:[],
  today:[], agents:[], inbox:{count:0,pending:[]}, report_level:'mid'};
(async () => {
  const browser = process.env.WK ? await webkit.launch({executablePath:process.env.WK})
    : await chromium.launch({executablePath:process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try {
    for (const width of [320, 768, 980, 1440]) {
      const page = await browser.newPage({viewport:{width,height:860}});
      const errors = [];
      let offline = false;
      page.setDefaultTimeout(15000);
      page.on('pageerror', e => errors.push(e.message));
      await page.addInitScript(require('./stream_fixture.cjs'),state);
      await page.addInitScript(() => {
        localStorage.setItem('plopSetG','look');
        window.played = [];
        window.stops = 0;
        AudioBufferSourceNode.prototype.stop = function(){ stops++ };
        AudioBufferSourceNode.prototype.start = function() {
          const b = this.buffer;
          if (!b) return;
          const pcm = b.getChannelData(0);
          window.played.push([b.duration,pcm.reduce((p,x)=>Math.max(p,Math.abs(x)),0)]);
        };
      });
      await page.route('**/*', async r => {
        const u = new URL(r.request().url()), k = u.pathname;
        if (u.origin !== 'http://plop.test') return r.abort();
        if (offline && k.startsWith('/sounds/')) return r.fulfill({status:503,body:''});
        if (k === '/') return r.fulfill({path:process.env.PLOP_HTML||web+'/index.html'});
        if (/^\/sounds\//.test(k)) await new Promise(resolve=>setTimeout(resolve,120));
        if (/^\/(sounds\/|fonts\/|[\w-]+\.(css|js)$)/.test(k) && fs.existsSync(web+k)) return r.fulfill({path:web+k});
        return r.fulfill({json:k==='/state'?state:{}});
      });
      const packs = page.locator('#wdS .s3packs');
      // 물방울의 마지막 방울은 242ms에 시작한다. 다른 완료음은 각 테마의 가락을 쓴다.
      const doneSeconds=id=>id==='gpt' ? .242+expected.gpt.table.poke[1]/22050:expected[id].table.done[1]/22050;
      const expected=JSON.parse(fs.readFileSync(web+'/index.html','utf8').match(/^var SPACK=(.+);$/m)[1]);
      const signature = {gpt:.337+expected.gpt.table.join[1]/22050,
        acorn:.252+(expected.acorn.table.answer[1]/22050-.082)/1.09,
        island:.155+expected.island.table.answer[1]/22050};
      async function verifyPreview(id){
        await page.waitForFunction(()=>played.length>0);
        const output=await page.evaluate(()=>played);
        assert.equal(output.length,1,id+': one phrase per click');
        assert(Math.abs(output[0][0]-signature[id])<.001,id+': selected theme');
        assert(output[0][1]>.13 && output[0][1]<.163,id+': audible, limited');
      }
      const select=id=>packs.getByText(expected[id].label,{exact:true});
      async function open() {
        await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
        await page.waitForFunction(()=>window.plopWide?.go);
        await page.evaluate(()=>window.plopWide.go('set'));
        if(width<=900) await page.locator('#wd .settings-rail [data-v="look"]').click();
        await select('gpt').waitFor();
        await page.waitForTimeout(280);
      }
      await open();
      assert.deepEqual(await packs.locator('button').allTextContents(),Object.values(expected).map(v=>v.label));
      assert(await packs.evaluate(el=>[el,...el.children].every(b=>b.scrollWidth<=b.clientWidth+1 && b.getBoundingClientRect().right<=innerWidth)));
      assert.equal(await page.evaluate(()=>__plop.snd().set.pk),'gpt');
      assert.deepEqual(await packs.evaluate(el=>{
        const lines={};
        for(const b of el.children){const top=b.offsetTop;lines[top]=(lines[top]||0)+1}
        return Object.values(lines)
      }),[3]);
      await page.evaluate(pk=>{localStorage.plop9snd=JSON.stringify({pk,s:'low',night:1,ui:0})},width===320?'pudding':width===768?'candy':'wood');
      await open();
      const old=await page.evaluate(()=>JSON.parse(localStorage.plop9snd));
      assert.deepEqual([old.pk,old.s,old.night,old.ui],['gpt','low',1,0]);
      offline=width===1440;
      await page.evaluate(w=>{
        played.length=0;
        __plop.sndSet('pk','acorn');
        if(w===320)__plop.sndSet('s','off');
        else if(w===1440)__plop.sfx('send');
        else __plop.sndSet('pk','island');
      },width);
      await page.waitForTimeout(550);
      const sounds=await page.evaluate(()=>played);
      assert.deepEqual(sounds,[]);
      offline=false;
      await page.evaluate(()=>localStorage.removeItem('plop9snd'));
      await open();
      assert.deepEqual(await page.evaluate(()=>played),[]);
      await page.evaluate(()=>__plop.sndSet('h','off'));
      // Slow decode: retain only the last choice. The old theme must not chime later.
      await page.evaluate(()=>{
        for(const id of ['acorn','island','gpt']) document.querySelector('[data-sn="pk:'+id+'"]').click();
      });
      await page.waitForTimeout(520);
      await verifyPreview('gpt');
      for(const id of Object.keys(expected)){
        await page.evaluate(()=>played.length=0);
        await select(id).click();
        await page.waitForFunction(()=>__plop.snd().state==='running');
        await verifyPreview(id);
        await page.waitForTimeout(610); // 알림은 연속 호출 제한을 적용한다.
        await page.evaluate(()=>__plop.sfx('done',null,'alert'));
        await page.waitForFunction(n=>played.some(([t,pk])=>Math.abs(t-n)<.001&&pk>.01&&pk<.31),doneSeconds(id));
        assert.equal(await page.evaluate(()=>JSON.parse(localStorage.plop9snd).pk),id);
        assert.equal(await select(id).getAttribute('aria-pressed'),'true');
      }
      if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/sound-'+width+'.png'});
      await open();
      assert.equal(await select('island').getAttribute('aria-pressed'),'true');
      await select('island').click();
      await verifyPreview('island');
      await page.evaluate(()=>{played.length=0});
      await select('island').click();
      await verifyPreview('island');
      assert.ok(await page.evaluate(()=>stops>0));
      await page.evaluate(()=>{played.length=0});
      await page.evaluate(()=>{
        __plop.sndSet('ui',1);
        for(const cue of ['tab','tick','tap','open','shut','sheet','sheetx','on','off','ok','no','warn','answer','step','send','think','gulp','join','land','pinch']){
          __plop.sfx(cue);
        }
        __plop.sfx('warn',null,'drop');
        __plop.sfx('press',null,'alert');
      });
      await page.waitForTimeout(340);
      assert.deepEqual(await page.evaluate(()=>played),[]);
      await page.evaluate(()=>__plop.sfx('press',null,'drop'));
      await page.waitForFunction(()=>played.some(([d,pk])=>d>0&&pk>.004));
      assert.deepEqual(await page.evaluate(()=>__plop.snd().log.map(x=>x[1])),['press']);
      await page.locator('#wdS .s3g[aria-label="소리"]').getByText('끔',{exact:true}).click();
      await page.evaluate(()=>played.length=0);
      await select('gpt').click();
      await page.evaluate(()=>{__plop.sfx('press',null,'drop');__plop.sfx('done',null,'alert')});
      await page.waitForTimeout(325);
      assert.deepEqual(await page.evaluate(()=>played),[]);
      assert.deepEqual(errors,[]);
      console.log('PASS',width);
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(e=>{ console.error(e); process.exitCode=1; });
