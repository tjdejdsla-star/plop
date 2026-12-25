// The page for someone who reads English, on the days the English texts come at an awkward moment.
// Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost';
const {strings}=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../locales/en.json'),'utf8'));

const cases={
 // The page keeps its own hint in the message box. It took the English hint for the original, put the Korean back, and the two took turns until the window froze.
 async 'they come before the page script runs'(open){
  const page=await open({early:true});
  assert.equal(await page.locator('#ta').getAttribute('placeholder'),'Type a message');
 },
 async 'the server misses the first few requests'(open){
  const page=await open({miss:2});
  await page.waitForFunction(()=>document.getElementById('ta').placeholder==='Type a message');
  assert.equal(await page.evaluate(()=>document.documentElement.lang),'en');
 },
 async 'something on the page keeps putting the original back'(open){
  const page=await open({});
  await page.evaluate(()=>{
   const el=document.body.appendChild(document.createElement('p')),back=()=>{if(el.textContent!=='설정')el.textContent='설정'};
   el.id='stubborn';new MutationObserver(back).observe(el,{childList:true,characterData:true,subtree:true});back();
  });
  assert.equal(await page.evaluate(()=>1+1),2);   // still answers
  await page.evaluate(()=>{const el=document.getElementById('stubborn');el.replaceWith(Object.assign(document.createElement('p'),{id:'calm',textContent:'설정'}))});
  await page.locator('#calm').getByText('Settings').waitFor({state:'attached'});
 },
 // The same as in i18n_1210_test.py: a label is translated, the words someone wrote are not turned into half English
 async 'what a person wrote stays as they wrote it'(open){
  const page=await open({}),t=list=>page.evaluate(list=>list.map(s=>plopI18n.t(s)),list);
  await page.waitForFunction(()=>plopI18n.t('설정')==='Settings');
  const own=['앞 판에서 적은 메모','지민이 상담 준비','오늘 회의 메모','택배 보내기','설문 결과 정리','약 먹었어요','치과 예약','일기','2층 화분 물 주기','금요일 회식','표를 그림으로 바꾸기','다음 주 월요일 회의'];
  assert.deepEqual(await t(own),own);
  assert.deepEqual(await t(['끝났어요 · 지민이 상담 준비','제목: 오늘 회의 메모','오늘 오전 9시','Claude 연결','받는 곳: api.example.com. 되돌리기 어려워요.']),['Done · 지민이 상담 준비','Title: 오늘 회의 메모','Today 9 AM','Claude connection','To: api.example.com. It’s hard to undo.']);
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 const only=process.argv.slice(2).join(' ');let bad=0;
 async function run(name,test){
  const errors=[];let context;
  async function open({early,miss=0}){
   context=await browser.newContext({viewport:{width:1280,height:800},serviceWorkers:'block',locale:'en-US',reducedMotion:'reduce'});
   const page=await context.newPage(),left={'/i18n':miss,'/i18n/en.json':miss};
   page.setDefaultTimeout(9000);page.on('pageerror',e=>errors.push(e.stack||String(e)));
   const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',ok:true}],firstrun:{show:false,todo:[{id:'send',done:true}]}};
   await page.addInitScript(require('./stream_fixture.cjs'),state);
   if(early)await page.addInitScript(strings=>{   // right after the message box is there, before the script that looks after it
    const real=window.fetch,give=json=>({ok:true,json:async()=>json});
    const there=new Promise(go=>{const seen=new MutationObserver(()=>{if(document.getElementById('ta')){seen.disconnect();go()}});seen.observe(document,{childList:true,subtree:true})});
    window.fetch=async(url,how)=>/\/i18n$/.test(url)&&!how?.method?give({lang:'en'}):/\/i18n\/en\.json$/.test(url)?(await there,give({strings})):real(url,how);
   },strings);
   await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;
    if(u.origin!==origin)return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
    if(left[k]-->0)return k==='/i18n'?r.fulfill({status:503,json:{}}):r.abort();
    if(k==='/i18n')return r.fulfill({json:{ok:true,lang:'en',home:'en'}});
    if(k==='/i18n/en.json')return r.fulfill({json:{ok:true,strings}});
    if(k==='/desktop')return r.fulfill({json:{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:[],assignmentLimit:12,projects:[]}});
    return r.fulfill({json:k==='/state'?state:{ok:true}});
   });
   await page.goto(origin+'/',{timeout:9000});await page.locator('#studio #home-drop').waitFor();
   return page;
  }
  const gone=ms=>new Promise(done=>setTimeout(done,ms));
  try{await Promise.race([test(open),gone(25000).then(()=>{throw Error('the page stopped answering')})]);assert.deepEqual(errors,[]);console.log('ok  ',name)}
  catch(e){bad++;console.log('FAIL',name,'\n',e.stack||e,errors.join('\n'))}
  await Promise.race([context?.close(),gone(3000)]);   // a frozen page does not close by itself
 }
 for(const c of Object.entries(cases).filter(([n])=>n.includes(only)))await run(...c);
 process.exitCode=bad?1:0;
 await Promise.race([browser.close(),new Promise(done=>setTimeout(done,3000))]);process.exit();
})();
