// 주소로 연 스레드: 컴퓨터가 바빠 한 번 못 받아도 다시 받아 열고, 없는 스레드는 세 번만 물어본다. 서버 없이 지은 화면만 연다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web',O='http://plop.test';
const html=fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8').replace('<head>','<head><script>window.PLOP_API=""</script>');
const thread={id:7,title:'주소로 연 스레드',project:'사진',phase:'done',state:'끝남',updated:1764000000,ai:['gemini'],last:'',sub:'',steps:[],links:[],need:null,items:[
  {kind:'talk',who:'me',text:'주소로 여는 말',at:1764000000,done:true}]};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
  // miss: 처음 이만큼은 못 준다
  const visit=async miss=>{
    const page=await browser.newPage({viewport:{width:1440,height:860},serviceWorkers:'block'}),got={page,asked:0};
    await page.addInitScript(()=>{window.EventSource=class extends EventTarget{constructor(){super();queueMicrotask(()=>this.onopen?.())}close(){}}});
    await page.route('**/*',r=>{
      const u=new URL(r.request().url()),k=u.pathname;if(u.origin!==O)return r.abort();
      if(k==='/')return r.fulfill({body:html,contentType:'text/html'});
      if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
      if(k==='/threads/7'&&got.asked++<miss)return r.fulfill({status:503,body:''});
      return r.fulfill({json:k==='/threads/7'?thread:k==='/firstrun'?{done_at:1}:{asks:[],jobs:[],done:[],talk:[],mine:[],today:[],agents:[],msgs:[],threads:[],projects:[],items:[]}});
    });
    await page.goto(O+'/#open=thread:7',{waitUntil:'domcontentloaded'});
    return got;
  };
  const once=await visit(1);await once.page.getByText('주소로 여는 말').first().waitFor({timeout:12000});await once.page.close();
  const never=await visit(1e9);await never.page.waitForTimeout(9000);assert.equal(never.asked,3,'세 번까지만');
  console.log('open_link_browser: ok');
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
