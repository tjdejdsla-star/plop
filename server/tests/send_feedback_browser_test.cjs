// Local-only fixture: check the same pending -> confirmed handoff in the phone
// layout, studio and the Windows WebView bundle. No external requests are made.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const sample=require('./draft_skip_browser_test.cjs'),stream=require('./stream_fixture.cjs');
const src=path.resolve(__dirname,'../web'),web=path.resolve(process.argv[2]||src);
const origin='https://plop.test';
const save=async(page,name)=>{if(process.env.SHOTS)await page.screenshot({path:path.join(process.env.SHOTS,name+'.png')})};
// 확인이 돌아오는 도중 한 프레임만 튀어도 놓치지 않게 매번 새 말풍선을 찾는다.
async function watchLanding(mine){
  await mine.last().evaluate(async el=>{
    const arrival=el.getAnimations().find(a=>a.effect.getKeyframes().some(f=>f.transform?.startsWith('translateY')));
    if(arrival)await arrival.finished;
    const root=el.getRootNode(),selector=['.th-me','.rm-me','.tk-me'].find(s=>el.matches(s))||'#messages .user>div';
    const count=root.querySelectorAll(selector).length;
    const y=el.getBoundingClientRect().bottom;
    const s=window.landing={y,drift:0,count,minOpacity:1};
    function sample(){
      const list=root.querySelectorAll(selector);
      if(list.length!==count)s.count=list.length;
      const last=list[list.length-1];
      if(last)s.minOpacity=Math.min(s.minOpacity,Number(getComputedStyle(last).opacity));
      const bottom=last?.getBoundingClientRect().bottom;
      s.drift=Math.max(s.drift,Math.abs(bottom-y));
      s.frame=requestAnimationFrame(sample);
    }
    sample();
  });
}
async function checkLanding(page,count=2){
  const s=await page.evaluate(()=>{cancelAnimationFrame(window.landing.frame);return window.landing});
  assert.equal(s.count,count);
  assert.equal(s.minOpacity,1,'도착한 말풍선은 전송 확인 전후에 흐려지면 안 돼요');
  assert(s.drift<1,JSON.stringify(s));
}
async function run(browser,width,mode){
  const wide=width>900,home=mode==='home',reduce=mode==='reduce',name=width+'-'+mode;
  const long=mode.startsWith('multiline'),room=mode.startsWith('multiline-room'),memo=mode==='multiline-memo';
  const lateRoom=mode==='multiline-room-late',restoreRoom=mode==='multiline-room-restore';
  const projectOnly=mode==='multiline-project',stale=mode==='multiline-stale';
  const msg=long?'포스터를 수정해 줘.\n제목은 크게\n날짜는 그 아래에\n시간은 한 줄로\n장소는 맨 아래에':'두 번째 문장으로 바꿔 줘';
  const {data,state,ask}=sample();ask(null);
  if(memo)data['/dig']={art:'none',on:false,found:[],installed:[],past:{kept:[],installed:[]},bin:[],
    kept:[{key:'m7',memo:7,kind:'메모',title:'여름 음악회',say:'음악회 포스터',kept:true,talk:[]}]};
  const now=Math.floor(Date.now()/1000),items=[
    {kind:'talk',who:'me',id:50,text:msg,at:now-15,done:true},
    {kind:'talk',who:'plop',id:51,text:'기존 그림은 그대로 두고 글자만 바꿨어요.',at:room?now:now-12,done:true}];
  data['/threads/3'].items=items;
  if(long)items.unshift(...Array.from({length:24},(_,i)=>({
    kind:'talk',who:'plop',id:i+1,text:(i+1)+'번째 시안을 준비했어요.',at:now-60+i,done:true
  })));
  const project=data['/threads/3'].project;
  const roomPath='/project/'+project+'/room';
  const listRoomMessage=()=>data[roomPath].items.push({k:'me',text:msg,at:Date.now()/1000,entry:101,via:'room'});
  if(room)data[roomPath].items=items.map(i=>({
    k:i.who==='me'?'me':'reply',text:i.text,at:i.at,id:i.id
  }));
  const folders=mode==='folders'||mode==='folderfail'||mode.startsWith('multiline-');
  const pick=mode==='multiline-pick',file=mode==='multiline-file',early=mode==='multiline-early';
  const next=mode==='multiline-next'||mode==='multiline-restore';
  data['/desktop'].workfolders=folders?1:0;
  if(folders){
    data['/health']={ok:true,features:{workfolders:1,lineopt:1}};
    data['/workfolders']={state:pick?'pick':'none',items:[]};
  }
  const dark=reduce||mode==='folders'||((home||room)&&width===320);
  const page=await browser.newPage({viewport:{width,height:865},colorScheme:dark?'dark':'light',hasTouch:!wide,
    serviceWorkers:'block',reducedMotion:reduce?'reduce':'no-preference'});
  const errors=[],requests=[];
  page.on('pageerror',e=>errors.push(String(e.stack||e.message)));
  page.setDefaultTimeout(5200);
  await page.addInitScript(stream,state);
  // 바로 수신한 대화에서는 외부에서 조회하는 동안 이미 모션이 끝날 수 있다.
  // 입력과 체크를 같은 브라우저의 시계로 재서 한 프레임이라도 일찍 뜨면 잡는다.
  const instantRoom=room&&!lateRoom&&!restoreRoom;
  if(instantRoom)await page.addInitScript(key=>{
    const receipt=window.roomReceipt={};
    window.addEventListener(key?'keydown':'pointerdown',e=>{
      if(receipt.down!==undefined)return;
      if(key ? e.key!=='Enter'||e.shiftKey : !e.composedPath().some(n=>n.matches?.('.snd')))return;
      receipt.down=performance.now();
      const watch=new MutationObserver(()=>{
        if(document.querySelector('.plop-sent')){
          receipt.shown=performance.now();
          watch.disconnect();
        }
      });
      watch.observe(document,{childList:true,subtree:true});
    },true);
  },mode==='multiline-room-key');
  let ack,allowLookup;
  const lookup=pick?new Promise(resolve=>{allowLookup=resolve}):null;
  await page.route('**/*', async r=>{
    const u=new URL(r.request().url()),p=decodeURIComponent(u.pathname);
    if(u.origin!==origin)return r.abort();
    if(['/','/app.js','/i18n.js'].includes(p)&&fs.existsSync(web+(p==='/'?'/index.html':p)))return r.fulfill({path:web+(p==='/'?'/index.html':p)});
    if(p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:src+p});
    if(pick&&p==='/workfolders')await lookup;
    if(memo&&(p==='/memos/7/note'||p==='/dig/m7/note')){
      const body=r.request().postDataJSON();
      requests.push(body);
      Object.assign(data['/dig'].kept[0],{wait:true,talk:[{me:body.text,re:''}]});
      return r.fulfill({json:{ok:true}});
    }
    if(p==='/capture' && r.request().method()==='POST'){
      requests.push(r.request().postDataJSON());
      if(room){
        if(lateRoom||restoreRoom)return new Promise(resolve=>{
          ack=async success=>{
            await r.fulfill({json:success?{ok:true,entry:101,mode:'job',id:6}:{ok:false,error:'받지 못했어요'}});
            resolve();
          }
        });
        listRoomMessage();
        return r.fulfill({json:{ok:true,mode:'job',id:6}});
      }
      return new Promise(resolve=>{
        ack=async success=>{
          if(!success){await r.fulfill({json:{ok:false,error:'받지 못했어요'}});resolve();return}
          const id=100+requests.length;
          if(!early&&!stale)items.push({kind:'talk',id,who:'me',text:msg,at:Date.now()/1000,done:true});
          if(mode==='hidden'||mode==='reduce'){
            const lines=Array.from({length:40},(_,j)=>(j+1)+'번 사진의 배경과 글자 색을 맞췄어요.');
            items.push({kind:'result',job:203,latest:true,head:'사진과 글자 색 비교',body:lines.join('\n\n'),
              blocks:lines.map(text=>({t:'p',text})),at:now+12});
          }
          await r.fulfill({json:{ok:true,parts:[],talk:home?{id,reply_id:id+1}:{id},route:{to:'talk',me_id:id}}});resolve();
        }
      });
    }
    return r.fulfill({json:data[p]||{ok:true}});
  });
  try{
    await page.goto(origin);
    if(memo){
      if(wide)await page.locator('#studio #rail [data-do=memo]').click();
      else await page.evaluate(()=>window.plopWide.go('memo'));
      await page.locator(wide?'#studio [data-do=memo-one][data-id=m7]':'#wd [data-dg=m7]').click();
      const field=page.locator(wide?'#studio .dig-ask #auto-ask':'#wd .dg-one [data-in]');
      const lines=msg.split('\n');
      await field.fill(lines.slice(0,-1).join('\n'));
      await field.press('Shift+Enter');
      await page.keyboard.insertText(lines.at(-1));
      assert.equal(await field.inputValue(),msg);
      assert(await field.evaluate(el=>el.clientHeight>80));
      if(wide)await field.press('Enter');
      else await page.locator('#wd .dg-one .snd').tap();
      const mine=page.locator('.dig-me:visible');
      await mine.waitFor();
      await page.waitForTimeout(480);
      assert.deepEqual(requests.map(r=>r.text),[msg]);
      assert.equal(await field.inputValue(),'');
      assert.equal(await mine.innerText(),msg);
      assert.equal(await mine.evaluate(el=>getComputedStyle(el).opacity),'1');
      assert.deepEqual(errors,[]);
      console.log(name,'ok');return;
    }
    if(home){
      await page.evaluate(()=>window.plopWide.go('plop'));
      await page.locator('#wd [data-act=talk]:visible').first().click();
      await page.locator('#talk.on').waitFor();
      await page.locator('#ta').fill(msg);
      await page.locator('#send').tap();
      const mine=page.locator('#tkLog .tk-me');
      await page.locator('#tkLog .tk-me.sending').waitFor();
      await watchLanding(mine);
      await ack(true);
      await page.locator('#tkLog .tk-me[data-id="101"]:not(.sending)').waitFor();
      await page.waitForTimeout(600);
      await checkLanding(page,1);
      assert.equal(requests.length,1);
      assert.deepEqual(errors,[]);
      console.log(name,'ok');return;
    }
    if(wide){
      await page.locator('#studio #rail [data-do=main]').click();
      await page.locator('#studio .leaf[data-id="3"]').click();
    }else if(room||projectOnly){
      await page.evaluate(()=>window.plopWide.go('projects'));
      const search=page.locator('#wd .projs .phone-find input:visible');
      await search.waitFor();
      await page.keyboard.press('n'); // '그 밖의 일'에 맡기기를 바로 여는 단축키
      const projectDraft=page.locator('#wd .projs .comp [data-in^="pj:"]:visible');
      await projectDraft.fill(msg);
      assert.equal(await projectDraft.inputValue(),msg);
      assert(await projectDraft.evaluate(el=>el.clientHeight>80));
      if(projectOnly){
        const button=page.locator('#wd .projs .comp .snd:visible');
        await button.tap();
        await page.waitForTimeout(480);
        assert.equal(requests.length,1);
        assert(await projectDraft.evaluate(el=>el.clientHeight>80));
        assert.equal(await projectDraft.inputValue(),msg);
        await ack(false);
        await page.locator('#wd .projs .comp .snd:enabled:visible').waitFor();
        assert.equal(await projectDraft.inputValue(),msg);
        assert(await projectDraft.evaluate(el=>el.clientHeight>80));
        assert.deepEqual(errors,[]);
        console.log(name,'ok');return;
      }
      await projectDraft.fill('');
      await page.locator('#wd .pjgo[data-act=pjroom][data-v="'+project+'"]').click();
      await page.locator('#wd .rm-pg [data-in]:focus').waitFor();
    }else await page.waitForFunction(()=>window.plopWide?.openJob(103));
    const mine=page.locator(wide?'#studio #messages .user>div:visible':room?'.rm-me:visible':'.th-me:visible');
    await mine.last().waitFor();await page.evaluate(()=>document.fonts.ready);
    const pg=room?'.rm-pg':'.th-pg';
    const field=page.locator(wide?'#studio #entry:visible':'#wd '+pg+' .comp [data-in]:visible');
    const submit=page.locator(wide?'#studio #composer [data-do=send]:visible':'#wd '+pg+' .snd:visible');
    if(process.env.DIAG)console.log(name,await page.locator('textarea:visible,[contenteditable=true]:visible,button[aria-label*=보내기]:visible').evaluateAll(els=>els.map(x=>[x.id,x.className,x.placeholder,x.dataset.do])));
    const key=(wide && mode==='folders')||mode==='multiline-key'||mode==='multiline-room-key';
    await page.evaluate(()=>{
      window.sentMotion=[];
      const play=Element.prototype.animate;
      Element.prototype.animate=function(...args){
        const anim=play.apply(this,args);
        if(this.matches('.th-me,.rm-me,.message.user>div')){
          const frames=anim.effect.getKeyframes();
          const pane=this.closest('#log,.rm-pg .bd') || this.closest('.wd-host')?.assignedSlot?.closest('.th-bd');
          window.sentMotion.push({
            duration:anim.effect.getTiming().duration,
            easing:anim.effect.getTiming().easing.replaceAll(' ',''),
            offsets:frames.map(f=>new DOMMatrix(f.transform).m42),
            opacity:frames.map(f=>Number(f.opacity)),
            bottom:pane?.getBoundingClientRect().bottom,
            remaining:pane.scrollHeight-pane.clientHeight-pane.scrollTop,
            button:[...(pane?.closest('.pg')?.querySelectorAll('.ft .comp :is(.snd,.phone-go)')||[])]
              .find(b=>b.getClientRects().length)?.getBoundingClientRect().top,
            start:this.getBoundingClientRect().bottom
          });
        }
        return anim;
      };
    });
    const scroll=page.locator(wide?'#studio #log:visible':pg+' .bd:visible').last();
    await field.fill(msg);
    if(room){
      assert.equal(await field.inputValue(),msg);
      assert(await field.evaluate(el=>el.clientHeight>80));
    }
    if(file){
      await page.locator('#wd .th-pg .add-media:visible').click();
      const [chooser]=await Promise.all([page.waitForEvent('filechooser'),page.locator('#wd [data-media=clip]:visible').click()]);
      await chooser.setFiles({name:'자료.txt',mimeType:'text/plain',buffer:Buffer.from('공연 안내')});
      await page.locator('#wd .th-pg .draft-media .inspect:enabled').waitFor();
    }
    if(long){
      await scroll.evaluate(n=>{n.scrollTop=n.scrollHeight});
      assert(await scroll.evaluate(n=>n.scrollTop>0),'history must overflow');
    }
    if(pick){
      await submit.tap();
      await page.waitForTimeout(320);
      assert(await field.evaluate(el=>el.clientHeight>80),'폴더를 찾으면서 초안이 한 줄로 접히면 안 돼요');
      assert.equal(await mine.count(),1);
      allowLookup();
      await page.locator('.folder-picker [data-act=close]').click();
      assert.equal(await field.inputValue(),msg);
      assert.equal(await mine.count(),1);
      assert.equal(requests.length,0);
    }
    if(key)await field.press('Enter');
    else if(wide)await submit.click();
    else await submit.tap();
    if(pick)await page.locator('.folder-picker [data-act=reset]').click();
    await page.waitForTimeout(96);
    assert.equal(requests.length,1,'exactly one request');
    assert.equal(await field.inputValue(),'','보낸 글은 말풍선에만 보여야 해요');
    if(file)assert.equal(requests[0].files.length,1);
    if(!instantRoom)assert.equal(await page.locator('.plop-sent').count(),0);
    const motion=await page.evaluate(()=>window.sentMotion);
    assert.equal(motion.length,reduce?0:1,'only the new bubble moves');
    assert.equal(await page.locator('.plop-tok').count(),0);
    if(room){
      assert.equal(requests[0].room,project);
      assert(requests[0].text.startsWith(msg));
      assert.equal(await mine.last().innerText(),msg);
      assert.equal(await page.locator('.rm-me.wait').count(),1);
      await watchLanding(mine);
    }
    if(!reduce){
      const m=motion[0];
      if(process.env.DIAG)console.log(name,m);
      assert.equal(m.duration,key?100:wide?250:300);
      assert.equal(m.easing,'cubic-bezier(0.2,0.8,0.2,1)');
      assert(m.offsets[0]>0 && m.offsets[1]===0,JSON.stringify(m));
      assert.deepEqual(m.opacity,[0,1]);
      assert(Math.abs(m.start-Math.min(m.bottom,m.button??Infinity))<2,JSON.stringify(m));
      if(long){
        assert(Math.abs(m.remaining)<2,JSON.stringify(m));
        if(!room)await page.waitForTimeout(m.duration);
        const end=await mine.last().boundingBox();
        assert(end.height>100,'multiple lines');
        assert(Math.abs(m.start-m.offsets[0]-end.y-end.height)<2,JSON.stringify({m,end}));
        assert(Math.abs(await scroll.evaluate(n=>n.scrollHeight-n.clientHeight-n.scrollTop))<2);
      }
    }
    if(lateRoom||restoreRoom){
      await page.waitForTimeout(480);
      assert.equal(await page.locator('.plop-sent').count(),0);
      assert.equal(await field.inputValue(),'');
      assert.equal(await mine.count(),2);
      if(restoreRoom){
        const draft=width===390?'새로 쓴 글':'';
        if(draft)await field.fill(draft);
        await ack(false);
        await page.locator('.rm-me.wait').waitFor({state:'detached'});
        assert.equal(await mine.count(),1);
        assert.equal(await field.inputValue(),draft?msg+'\n'+draft:msg);
        assert(await field.evaluate(el=>el.clientHeight>80));
        assert.equal(await page.locator('.plop-sent').count(),0);
        assert.deepEqual(errors,[]);
        console.log(name,'ok');return;
      }
      await ack(true);
    }
    if(next)await field.fill(mode==='multiline-next'?msg:'새로 쓴 글');
    if(mode==='multiline-restore'){
      await ack(false);
      await page.locator('.th-me[data-sending]').waitFor({state:'detached'});
      assert.equal(await field.inputValue(),msg+'\n새로 쓴 글');
      assert.equal(await mine.count(),1);
      assert.deepEqual(errors,[]);
      console.log(name,'ok');return;
    }
    if(mode==='fail'||mode==='folderfail'||file){
      await ack(false);
      await page.waitForTimeout(610);
      assert.equal(await page.locator('.plop-sent').count(),0);
      if(file){
        await page.locator('#wd .th-pg .draft-media .inspect:enabled').waitFor();
        assert(await field.evaluate(el=>el.clientHeight>80),'실패 뒤 여러 줄 초안이 펼쳐져야 해요');
      }
      if(wide||folders){assert.equal(await field.inputValue(),msg);await submit.click()}
      else await page.getByRole('button',{name:'다시 보내기',exact:true}).last().click();
      await page.waitForTimeout(130);
      assert.equal(requests.length,2);
      if(file){
        assert.deepEqual(requests[0].files,requests[1].files);
        assert.equal(await field.inputValue(),'');
        await page.waitForTimeout(340);
      }
      if(!folders||wide)assert.equal(requests[0].rid,requests[1].rid);
    }
    if(!room){
      if(mode==='reduce')await page.waitForTimeout(445);
      assert.equal(await page.locator('.plop-sent').count(),0);
      if(long&&!next)await watchLanding(mine);
      async function listMessage(){
        items.push({kind:'talk',id:101,who:'me',text:msg,at:Date.now()/1000,done:true});
        await page.evaluate(()=>window.dispatchEvent(new Event('plop-reconnected')));
        await page.locator(wide?'#studio #messages .user>div[data-talk="101"]':'.th-me[data-read="talk-101"]').waitFor();
        assert.equal(await mine.count(),2,'대화 기록이 먼저 와도 보낸 말은 한 번만 보여요');
      }
      if(early){
        await listMessage();
        assert.equal(await page.locator('.plop-sent').count(),0);
      }
      await ack(true);
      await page.waitForTimeout(938);
      if(stale){
        assert.equal(await mine.count(),2,'이전 목록이 다시 와도 새 말풍선이 남아야 해요');
        await listMessage();
      }
      if(next)assert.equal(await field.inputValue(),msg,'확인 중에 같은 글을 다시 써도 남아야 해요');
      if(long&&!next)await checkLanding(page);
    }
    const mark=page.locator('.plop-sent.sent-mark'),find=page.locator('.plop-sent.sent-find');
    if(mode==='hidden'||mode==='reduce'){
      await scroll.evaluate(n=>{n.scrollTop=n.scrollHeight});
      await find.waitFor({timeout:1600});
      await save(page,name+'-hidden');
      assert.equal(await find.innerText(),msg);
      assert.equal(await mark.count(),0);
      assert.equal(await page.locator('.thread-latest:visible,#reading .jump:visible').count(),0);
      if(!wide)await scroll.evaluate(box=>{
        const trip=window.receiptTrip={start:box.scrollTop,low:box.scrollTop,backslide:0};
        box.addEventListener('scroll',()=>{
          trip.backslide=Math.max(trip.backslide,box.scrollTop-trip.low);
          trip.low=Math.min(trip.low,box.scrollTop);
        },{passive:true});
      });
      await find.click();
    }
    await mark.waitFor({timeout:1800});
    if(instantRoom){
      const {shown,down}=await page.evaluate(()=>window.roomReceipt);
      const elapsed=shown-down;
      if(process.env.DIAG)console.log(name,'receipt',elapsed);
      assert(elapsed>=motion[0].duration-4,JSON.stringify({shown,down,elapsed}));
      assert.equal(requests.length,1,'확인 표시가 나올 때까지 한 번만 전송');
    }
    assert.equal(await find.count(),0);
    assert.equal(await mine.count(),2,'older identical message must remain');
    assert.equal(await mine.last().evaluate(el=>getComputedStyle(el).opacity),'1');
    await page.waitForTimeout(120);
    assert.equal(await page.evaluate(()=>window.sentMotion.length),reduce?0:requests.length,'confirmation must not replay');
    // 같은 프레임에서 보냄 표시와 말풍선을 잰 다음 사진을 저장한다. 저장 도중 표시가 사라질 수 있다.
    const [m,b]=await mine.evaluateAll(nodes=>{
      const rect=n=>n.getBoundingClientRect().toJSON();
      return [rect(document.querySelector('.plop-sent.sent-mark')),rect(nodes[nodes.length-1])];
    });
    assert(Math.abs(m.y+9-b.y-b.height)<12,JSON.stringify({m,b}));
    assert(!await mine.last().evaluate(n=>n.getAnimations().some(a=>a.effect.getKeyframes().some(f=>f.transform?.startsWith('translateY')))));
    await save(page,name+'-mark');
    // 대화방은 보냄 표시가 먼저 뜨고, 기록을 다시 불러올 때 임시 말풍선이 교체된다.
    if(room){
      if(lateRoom){
        await page.waitForResponse(r=>decodeURIComponent(new URL(r.url()).pathname)===roomPath);
        await page.waitForTimeout(120);
        assert.equal(await mine.count(),2);
        assert.equal(await page.locator('.rm-me.wait').count(),1);
        listRoomMessage();
      }
      await page.locator('.rm-me.wait').waitFor({state:'detached'});
      await page.waitForTimeout(320);
      await checkLanding(page);
      assert(Math.abs(await scroll.evaluate(n=>n.scrollHeight-n.clientHeight-n.scrollTop))<2);
      assert.equal(await mine.count(),2);
      assert.equal(await page.evaluate(()=>window.sentMotion.length),1);
    }
    await mark.waitFor({state:'detached',timeout:4700});
    if(!wide&&(mode==='hidden'||mode==='reduce')){
      const trip=await page.evaluate(()=>window.receiptTrip);
      assert(trip.start>trip.low&&trip.backslide<2,'보낸 말로 돌아가는 중에 아래로 다시 튀면 안 돼요 '+JSON.stringify(trip));
    }
    assert.equal(await page.locator('.plop-sent').count(),0);
    assert.deepEqual(errors,[]);
    console.log(name,'ok');
  }catch(e){
    await save(page,name+'-error');
    console.error(name,errors.slice(0,2),String(e.stack).slice(0,475));
    process.exitCode=1;
  }finally{allowLookup?.();await page.close()}
}
(async()=>{
  const browser=await chromium.launch({channel:process.env.PW_CHANNEL});
  const widths={'multiline-folders':[320,390,768,1440],'multiline-room':[320,390],home:[320,390],'multiline-key':[390],
    'multiline-room-key':[320,390],'multiline-memo':[390,1440],'multiline-pick':[320],'multiline-next':[390],'multiline-restore':[390],'multiline-file':[320],
    'multiline-early':[320,390,1440],'multiline-stale':[390,1440],'multiline-project':[320,390],
    'multiline-room-late':[320,390],'multiline-room-restore':[320,390]};
  try {for(const mode of process.argv.slice(3).length?process.argv.slice(3):['visible','hidden','fail','reduce','folders','folderfail','multiline',...Object.keys(widths)])
    await Promise.all((widths[mode]||[390,1440]).map(w=>run(browser,w,mode)))}
  finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
