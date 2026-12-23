// Render a changing element underneath the real foreground canvas. Nothing in the app knows its type.
const fs = require('node:fs'), assert = require('node:assert/strict');
const { chromium } = require(process.env.PW || 'playwright-core');
const root=process.env.PLOP_ROOT || __dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML || root+'/web/index.html','utf8');
const state={worker:'idle',jobs:[],asks:[],done:[],msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]}};
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--disable-background-networking']});
  try {
    for(const mode of ['webgl','fallback']) for(const colorScheme of ['dark','light']){
      const page=await browser.newPage({viewport:{width:390,height:844},serviceWorkers:'block',colorScheme});
      const errors=[];
      page.on('pageerror',e=>errors.push(e.message));
      await page.addInitScript(require(root+'/tests/stream_fixture.cjs'),state);
      if(mode==='fallback')await page.addInitScript(()=>{
        const get=HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext=function(k,...args){return this.id==='gl'&&k.includes('webgl')?null:get.call(this,k,...args)};
      });
      await page.route('**/*',r=>{
        const u=new URL(r.request().url()), p=u.pathname;
        if (u.origin!=='http://plop.test')return r.abort();
        if(p==='/')return r.fulfill({contentType:'text/html', body:html.replace('window.__plop={',`
          window.__glassSample=()=>{
            const rect=cv.getBoundingClientRect();
            return {x:rect.left+main.x*rect.width/W,y:rect.top+main.y*rect.height/H,
              radius:main.r*rect.width/W,mode:gl?'webgl':'fallback',dark};
          }; window.__plop={`)});
        if(/^\/(fonts\/|sounds\/|[\w-]+\.(css|js)$)/.test(p)&&fs.existsSync(root+'/web'+p))return r.fulfill({path:root+'/web'+p});
        return r.fulfill({json:p==='/state'?state:p==='/threads'?{threads:[]}:p==='/projects/cards'?{projects:[]}:{}});
      });
      await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.__glassSample?.().radius>28,undefined,{timeout:9000});
      await page.waitForTimeout(900);
      const point=await page.evaluate(()=>{
        const p=window.__glassSample();
        const cv=document.getElementById('gl');
        const node=document.createElement('div');
        node.id='unregistered-artwork';
        const r=cv.getBoundingClientRect();
        node.style.cssText='position:absolute;z-index:17;pointer-events:none;display:grid;place-items:center;border-radius:16px;font:600 19px sans-serif;color:#fff;width:236px;height:56px;left:'+(p.x-r.left-118)+'px;top:'+(p.y-r.top-28)+'px';
        cv.before(node);
        return p;
      });
      assert.equal(point.mode,mode);
      assert.equal(!!point.dark,colorScheme==='dark');
      const sample=async color=>{
        await page.locator('#unregistered-artwork').evaluate((el,c)=>el.style.background=c,color);
        const png=await page.screenshot({clip:{x:Math.round(point.x)-5,y:Math.round(point.y)-5,width:10,height:10}});
        return page.evaluate(async data=>{
          const img=new Image(); img.src='data:image/png;base64,'+data;await img.decode();
          const ctx=document.createElement('canvas').getContext('2d');ctx.drawImage(img,0,0);
          const buf=ctx.getImageData(0,0,10,10).data;
          return [0,1,2].map(i=>Math.round(buf.reduce((a,n,k)=>a+(k%4===i?n:0),0)/100));
        },png.toString('base64'));
      };
      const red=await sample('rgb(240,30,40)'),blue=await sample('rgb(20,55,245)');
      console.log(mode,colorScheme,'through center',red,blue);
      assert(red[0]-blue[0]>130&&blue[2]-red[2]>130,'live content was masked');
      if(mode==='webgl'){
        const artwork=async fill=>{
          await page.locator('#unregistered-artwork').evaluate(async (el,c)=>{
            const image=new Image(), canvas=document.createElement('canvas');
            canvas.width=220;canvas.height=56;
            const ctx=canvas.getContext('2d');ctx.fillStyle=c;ctx.fillRect(0,0,220,56);
            image.src=canvas.toDataURL();await image.decode();el.replaceChildren(image);
          },fill);
          await page.waitForTimeout(350);
          return sample('transparent');
        };
        const img1=await artwork('#f01e28'),img2=await artwork('#1437f5');
        console.log('image through',colorScheme,img1,img2);
        assert(img1[0]-img2[0]>130&&img2[2]-img1[2]>130,'image was masked');
        // The vertical lines are 14px apart before refraction. Measure two central gaps in the live image.
        await page.locator('#unregistered-artwork').evaluate((el,c)=>{
          el.style.background='transparent';
          el.style.color=c==='dark'?'white':'black';
          const bars=document.createElement('div');
          bars.style.cssText='width:180px;height:94px;position:relative';
          for(let i=0;i<13;++i){
            const bar=document.createElement('div');
            bar.style.cssText='position:absolute;top:0;width:2px;height:94px;background:currentColor';
            bar.style.left=(5+i*14)+'px';
            bars.appendChild(bar);
          }
          el.replaceChildren(bars);
        },colorScheme);
        await page.waitForTimeout(550);
        const png=await page.screenshot({clip:{x:Math.round(point.x)-38,y:Math.round(point.y)-2,width:76,height:4}});
        const runs=await page.evaluate(async ([data,dark])=>{
          const img=new Image(); img.src='data:image/png;base64,'+data;await img.decode();
          const ctx=document.createElement('canvas').getContext('2d');ctx.drawImage(img,0,0);
          const dataRow=ctx.getImageData(0,2,76,1).data;
          const xs=[];
          let inside=false;
          for(let i=0;i<76;i++){
            const on=dark?dataRow[i*4]>160:dataRow[i*4]<108;
            if(on&&!inside)xs.push(i);
            inside=on;
          }
          return xs;
        },[png.toString('base64'),!!point.dark]);
        console.log('bent grid',colorScheme,runs);
        assert(runs.length>=3&&runs.some((x,i)=>i>=2&&x-runs[i-2]>32),'the page must bend under the drop');
      }
      if(process.env.PLOP_SHOTS){
        await page.locator('#unregistered-artwork').evaluate(el=>{
          el.style.background='linear-gradient(90deg,#5a4379,#125e81)';
          el.textContent='큰 방울 뒤의 글자';
        });
        await page.waitForTimeout(300);
        await page.screenshot({path:process.env.PLOP_SHOTS+'/through-'+mode+'-'+colorScheme+'.png'});
      }
      assert.deepEqual(errors,[]);
      await page.close();
    }
  } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
