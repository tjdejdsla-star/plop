// Run the assembled web sender in a real secure origin. The network is a local fixture.
const assert=require('node:assert/strict'),fs=require('node:fs');
const {chromium}=require(process.env.PW||'playwright-core');
const code=fs.readFileSync(process.env.PLOP_JS||__dirname+'/../web/index.html','utf8');
const slice=code.slice(code.indexOf('// start capture-ticket.js'),code.indexOf('var first=true, askSig'));
assert(slice.includes('function post1(')&&slice.includes('function postWithTicket('));
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const page=await browser.newPage({serviceWorkers:'block'});
  let data={},requests=[];
  await page.route('**/*',r=>{
   if(r.request().url()==='https://plop.test/')return r.fulfill({contentType:'text/html',body:'<!doctype html><body></body>'});
   if(r.request().url()!=='https://plop.test/capture')return r.abort();
   requests.push(r.request().postDataJSON());
   return r.fulfill({json:data});
  });
  await page.addInitScript('const API="";'+slice+';window.send=post;');
  await page.goto('https://plop.test/');
  const send=fields=>page.evaluate(b=>window.send('/capture',b).then(()=>true,()=>false),fields);
  const initial={text:'회의록 확인',mac:'auto',files:[{name:'외부 문서',data:'QUJD'}],rid:'web-0000001'};
  assert.equal(await send(initial),false);
  const stored=await page.evaluate(()=>JSON.stringify(localStorage));
  for(const name of ['회의록','외부 문서','auto','QUJD']) assert(!stored.includes(name));
  await page.reload();
  data={parts:[]};
  const again={mac:'auto',files:[{data:'QUJD',name:'외부 문서'}],text:initial.text};
  const batch=await Promise.all(Array.from({length:8},(_,i)=>send({...again,rid:'web-test-'+i})));
  assert(batch.every(ok=>!ok));
  assert.equal(requests.length,9);
  assert(requests.every(b=>b.rid===initial.rid));
  for (const bad of [{route:{}},{talk:{}},{parts:[{id:true}]},{parts:[{id:0}],route:{me_id:9}},{parts:[{id:1.2}]}]){
    data=bad;
    assert.equal(await send(again),false);
    assert.equal(requests.at(-1).rid,initial.rid);
  }
  data={parts:[{id:3}]};
  for(const edit of [{text:'다른 문서'},{mac:'저기'},{files:[{name:'외부 문서',data:'AQID'}]}]){
    assert(await send({...again,...edit}));
    assert.notEqual(requests.at(-1).rid,initial.rid);
  }
  assert(await send(again));assert.equal(requests.at(-1).rid,initial.rid);
  assert(await send(again));assert.notEqual(requests.at(-1).rid,initial.rid);
  for(const good of [{talk:{id:4}},{route:{trace_id:9}},{msg:{id:3}},{parts:[],talk:{reply_id:2}}]){
    data=good;
    assert(await send(again));
    assert.notEqual(requests.at(-1).rid,initial.rid);
  }
  assert.equal(await page.evaluate(()=>localStorage.length),0);
  assert(await send({mac:'here',rid:'web-unchanged'}));
  assert.equal(requests.at(-1).rid,'web-unchanged');
  console.log('PASS page reload + 8 simultaneous sends, changed content/file/destination, confirmed receipt, local request, no stored text');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
