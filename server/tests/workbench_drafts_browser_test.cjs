// Isolated tabs share only an in-memory HTTP server. Events carry a thread ID, never text.
const http=require('node:http'),fs=require('node:fs'),os=require('node:os'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8');
const out=fs.mkdtempSync(os.tmpdir()+'/plop-revisions-');
const streams=new Set(),saves=[],errors=[],checks=[];
const thread={id:7,title:'팀 소식지 문구 검토',project:'모임',phase:'done',updated:Date.now()/1000,pinned:false};
const item={...thread,engine:'local',model:'',sub:'',rev:1,draft:'처음 글'};
const state={webver:1,asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
let mode='normal',finish,reads=0,unexpected=0;
function notify(){for(const s of streams)s.write('event: workbench\ndata: {"id":7}\n\n')}
function change(text){item.draft=text;item.rev++;notify()}
const server=http.createServer(async(req,res)=>{
 const path=new URL(req.url,'http://localhost').pathname;
 const json=(x,status=200)=>{res.writeHead(status,{'Content-Type':'application/json','Cache-Control':'no-store'});res.end(JSON.stringify(x))};
 if(req.method==='POST'){
   if(path!=='/workbench/7/draft'){unexpected++;return json({},403)}
   let raw='';for await(const part of req)raw+=part;
   const body=JSON.parse(raw);saves.push({...body,initial:item.rev});
   const how=mode;mode='normal';
   if(how==='different')change('저장 직전에 온 새 문장');
   if(how==='invalid')return json({text:body.text,rev:body.rev});
   if(how==='down')return json({error:'연결이 끊겼어요.'},503);
   if(body.rev!==item.rev)return json({error:'버전 충돌'},409);
   change(body.text.trim()?body.text:'');
   const receipt={text:item.draft,rev:item.rev};
   if(how==='late'){finish=()=>json(receipt);return}
   if(how==='gateway')return json({error:'응답 유실'},502);
   if(how==='lost'){res.writeHead(200,{'Content-Type':'application/json'});res.end('{"rev":');return}
   return json(receipt);
 }
 if(path==='/'){res.writeHead(200,{'Content-Type':'text/html; charset=utf-8'});res.end(html.replace('<head>','<head><script>window.HUB_API=""</script>'));return}
 if(['/i18n.js','/fonts/pretendard-variable.woff2'].includes(path)){
   res.writeHead(200,{'Content-Type':path.endsWith('js')?'application/javascript':'font/woff2'});res.end(fs.readFileSync(web+path));return;
 }
 if(path==='/events'){
   res.writeHead(200,{'Content-Type':'text/event-stream'});
   res.write('event: state\ndata: '+JSON.stringify(state)+'\n\n');streams.add(res);res.on('close',()=>streams.delete(res));return;
 }
 if(path==='/workbench'){reads++;return json({version:1,items:[item]})}
 if(path==='/state')return json(state);
 if(path==='/projects/cards')return json({projects:[{name:'모임',threads:[thread]}]});
 if(path==='/threads')return json({threads:[thread]});
 if(path==='/inbox')return json({count:0,me:[],new:[]});
 json({ok:true});
});
async function wait(f){for(let i=0;i<160;i++){if(await f())return;await new Promise(done=>setTimeout(done,50))}throw Error('timeout')}
const field=(p,x)=>p.locator('#wd '+x+':visible').first();
const input=p=>field(p,'#wb-dialog textarea'),remote=p=>field(p,'.wb-remote p'),save=p=>field(p,'#wb-save');
async function open(p,width){
 p.on('pageerror',e=>errors.push(e.message));p.setDefaultTimeout(5000);
 const origin='http://127.0.0.1:'+server.address().port;
 await p.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 await p.goto(origin+'/',{waitUntil:'domcontentloaded'});await p.waitForFunction(()=>!!window.plopWide);
 await p.evaluate(()=>window.plopWide.go('workbench'));
 await edit(p,width);
}
async function edit(p,width){
 if(width<600){
  await field(p,'[data-act=wbActions]').click();
  await p.locator('#wd #ctx.wb-menu button:visible').filter({hasText:'초안'}).click();
 }else await field(p,'[data-act=wbEdit]').click();
 await input(p).waitFor();
}
async function refresh(){
 const old=reads;notify();await wait(()=>reads>=old+2);
 await new Promise(done=>setTimeout(done,180));
}
async function pending(p){await p.locator('#wd #wb-dialog[open] textarea[readonly]').waitFor({state:'hidden'})}
function check(label,pass){checks.push(pass);console.log(pass?'PASS':'FAIL',label)}
(async()=>{
 await new Promise(ok=>server.listen(0,'127.0.0.1',ok));
 const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK,headless:true}):
   await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 console.log('Screenshots',out);
 try{
  const a=await browser.newPage({viewport:{width:1440,height:860}}),b=await browser.newPage({viewport:{width:320,height:740},colorScheme:'dark'});
  await open(a,1440);await open(b,320);await wait(()=>streams.size===2);
  async function fresh(){
    for(const [p,w] of [[a,1440],[b,320]])if(await input(p).isVisible())await field(p,'#wb-cancel').click();
    await refresh();await edit(a,1440);await edit(b,320);
  }
  await input(a).fill('돌아온 버전에 이어 쓰기');
  change('다른 문장');await refresh();change('처음 글');await refresh();
  await save(a).click();await pending(a);
  check('same text restored at new revision uses current rev',saves.at(-1).rev===3&&!(await input(a).isVisible()));
  if(await input(a).isVisible()){await save(a).click();await pending(a);console.log('retry rev',saves.at(-1).rev,'stored',item.rev)}
  await fresh();
  await input(b).fill('창에 남겨 둘 내 글');mode='late';await save(b).click();
  await wait(()=>finish);await refresh();
  await input(a).fill('나중에 바꾼 글');
  a.once('dialog',d=>d.accept());await save(a).click();await pending(a);await refresh();
  finish();await pending(b);
  check('late acknowledgement keeps current editor, latest version and original text',
   await input(b).isVisible()&&await remote(b).isVisible()&&await remote(b).innerText()==='나중에 바꾼 글'&&await input(b).inputValue()==='창에 남겨 둘 내 글');
  await b.screenshot({path:out+'/late.png'});
  await fresh();
  await input(a).fill('손실된 응답');mode='lost';const old=saves.length;
  await save(a).click();await pending(a);
  check('lost response verified without another POST',saves.length===old+1&&!(await input(a).isVisible())&&item.draft==='손실된 응답');
  await fresh();
  await input(a).fill('아직 저장되지 않은 글');mode='invalid';await save(a).click();await pending(a);
  check('unchanged rev does not count as a save',await input(a).isVisible()&&await input(a).inputValue()==='아직 저장되지 않은 글'&&item.draft==='손실된 응답');
  await fresh();
  await input(b).fill('내가 작성한 줄');mode='different';await save(b).click();await pending(b);
  check('409 preserves both edits',await remote(b).innerText()==='저장 직전에 온 새 문장'&&await input(b).inputValue()==='내가 작성한 줄');
  const accept=field(b,'#wb-adopt');
  if(await accept.isVisible()){
   const n=saves.length;b.once('dialog',d=>d.dismiss());await accept.click();
   check('cancel adoption preserves selection',await input(b).inputValue()==='내가 작성한 줄');
   b.once('dialog',d=>d.accept());await accept.click();
   check('adopt latest is local only',await input(b).inputValue()===item.draft&&await save(b).isDisabled()&&saves.length===n);
   await input(b).fill('충돌 후 작성한 글');change('다음 버전');await refresh();
   await field(b,'#wb-join').click();await save(b).click();await pending(b);
   check('merge once with latest revision',item.draft==='다음 버전\n\n충돌 후 작성한 글'&&saves.length===n+1);
  }else check('adopt latest is available',false);
  await fresh();
  await input(a).fill('네트워크 복구 뒤 다시 저장');mode='down';await save(a).click();await pending(a);
  check('uncommitted loss keeps editor',await input(a).isVisible()&&await input(a).inputValue()==='네트워크 복구 뒤 다시 저장'&&await save(a).isEnabled());
  await save(a).click();await pending(a);
  check('manual retry saves',item.draft==='네트워크 복구 뒤 다시 저장');
  await fresh();
  const count=saves.length;
  await input(a).fill('응답 처리 전에 저장된 글');mode='gateway';await save(a).click();await pending(a);
  check('502 after commit verified without replay',saves.length===count+1&&item.draft==='응답 처리 전에 저장된 글'&&!(await input(a).isVisible()));
  check('no other writes or page errors',unexpected===0&&errors.length===0);
  console.log('request revisions',saves.map(s=>s.rev).join(','),'unexpected writes',unexpected,'errors',errors);
  assert(checks.every(Boolean));
 }finally{await browser.close();server.close()}
})().catch(e=>{console.error(String(e.stack).slice(0,550));process.exitCode=1});
