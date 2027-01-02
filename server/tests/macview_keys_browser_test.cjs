// 다른 Mac 화면 창: 한글을 조합하다가 다른 곳을 누르거나 키 단추를 눌러도, 새 자리의 글자를 지우지 않는다.
// 화면 그리는 쪽(noVNC)만 흉내 내고 상대에게 보낸 것을 차례대로 적어 견준다.
const assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const at='http://127.0.0.1:8966/macview/';
const fake=`
  window.sent=[];window.all=[];
  const name={0xff08:'지움',0xff0d:'엔터',0xff51:'왼쪽',0xffe1:'⇧',0xffe9:'⌥',0xffeb:'⌘',0xffe7:'⌘',0x20:'빈칸'};
  const put=t=>{sent.push(t);all.push(t)};
  export class RFB extends EventTarget{
    static messages={pointerEvent:(s,x,y,m)=>{if(m!==s.mask){s.mask=m;put(m?'누름':'뗌')}},fbUpdateRequest(){}};
    constructor(box){super();this._sock={mask:0};window.rfb=this;
      const c=document.createElement('canvas');c.width=1000;c.height=600;box.append(c);
      setTimeout(()=>this.dispatchEvent(new Event('connect')),20);}
    sendKey(k,code,down){const t=name[k]||String.fromCodePoint(k&0xffffff);if('⌘⇧⌥'.includes(t))put((down?'+':'-')+t);else if(down)put(t)}
    disconnect(){} focus(){}
  }`;
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  const open=async(more)=>{
    const ctx=await browser.newContext({viewport:{width:1100,height:760},serviceWorkers:'block',...more});
    const page=await ctx.newPage(), errors=[];
    page.setDefaultTimeout(5000);
    page.on('pageerror',e=>errors.push(e.message));
    await page.route('**/*',r=>{
      const u=new URL(r.request().url()), path=u.pathname;
      if(u.origin!=='http://127.0.0.1:8966')return r.abort();
      if(path==='/macview/novnc.js')return r.fulfill({contentType:'text/javascript',body:fake});
      if(path==='/macview/status')return r.fulfill({json:{ok:true,keys:{cmd:0xffeb,opt:0xffe9}}});
      if(path==='/i18n.js'||/^\/macview\/[a-z]+\.(html|js|css|svg)$/.test(path))return r.fulfill({path:web+path});
      return r.fulfill({json:{ok:false},status:404});
    });
    await page.goto(at+'index.html');
    await page.waitForFunction(()=>document.body.dataset.state==='connected');
    const cdp=await ctx.newCDPSession(page);
    return {
      page, cdp, errors,
      mark:t=>cdp.send('Input.imeSetComposition',{text:t,selectionStart:t.length,selectionEnd:t.length}),
      done:t=>cdp.send('Input.insertText',{text:t}),
      sent:()=>page.evaluate(()=>new Promise(r=>setTimeout(()=>r(window.sent.splice(0).join(' ')),90))),
      close:()=>ctx.close(),
    };
  };
  try{
    const m=await open();
    const na=async()=>{await m.mark('ㄴ');await m.mark('나');assert.equal(await m.sent(),'ㄴ 지움 나')};
    // 조합을 이어 가면 앞 글자를 고친다
    await na();await m.mark('난');assert.equal(await m.sent(),'지움 난');await m.done('난');await m.sent();
    // 다른 곳을 누르면 거기서 끝나고, 새 자리에는 새 글자만 간다
    await na();await m.page.mouse.click(700,400);
    assert.equal(await m.sent(),'누름 뗌');
    await m.mark('ㄴ');await m.mark('너');await m.done('너');
    assert.equal(await m.sent(),'ㄴ 지움 너');
    assert.equal(await m.page.evaluate(()=>document.activeElement.id),'kbd');
    // 키 단추도 같다. 눌러 둔 ⌘ 가 지움과 함께 가지 않는다
    await m.page.click('#btnKeys');
    for(const [button,want] of [['[data-key=Left]','왼쪽'],['[data-combo="cmd+space"]','+⌘ 빈칸 -⌘'],['[data-mod=cmd]','+⌘']]){
      await na();await m.page.click(button);assert.equal(await m.sent(),want);
      await m.mark('ㄴ');await m.done('ㄴ');
      const next=await m.sent();
      assert.ok(!next.includes('지움')&&next.includes('ㄴ'),button+': '+next);
    }
    // 조합 중에 누른 단축키와 화살표는 빠지지 않고, 그 뒤의 글자도 새로 시작한다
    await na();await m.page.keyboard.press('Meta+c');
    assert.equal(await m.sent(),'+⌘ c -⌘');
    await m.mark('ㄴ');await m.done('ㄴ');assert.equal(await m.sent(),'ㄴ');
    await m.page.keyboard.press('ArrowLeft');assert.equal(await m.sent(),'왼쪽');
    // 조합을 끝내는 줄바꿈과 화살표에 함께 누른 ⇧·⌥·⌘ 도 간다(⇧⏎ 이 그냥 ⏎ 이 되면 쓰던 글이 보내진다)
    const ime=(key,modifiers)=>m.cdp.send('Input.dispatchKeyEvent',{type:'rawKeyDown',key,code:key,windowsVirtualKeyCode:229,modifiers});
    await na();await ime('Enter',8);await m.done('나');await m.done('\n');assert.equal(await m.sent(),'+⇧ 엔터 -⇧');
    await na();await ime('Enter',0);await m.done('나');await m.done('\n');assert.equal(await m.sent(),'엔터');
    await na();await ime('ArrowLeft',1);await m.done('나');assert.equal(await m.sent(),'+⌥ 왼쪽 -⌥');
    await na();await ime('ArrowLeft',4);assert.equal(await m.sent(),'+⌘ 왼쪽');
    await m.page.keyboard.up('Meta');assert.equal(await m.sent(),'-⌘');
    // 저절로 다시 이어진 뒤에도 앞 글자를 지우지 않는다
    await na();await m.page.evaluate(()=>rfb.dispatchEvent(new Event('connect')));
    await m.mark('ㄴ');await m.done('ㄴ');
    assert.equal(await m.sent(),'ㄴ');
    // 누른 적이 없으면 친 글자는 그대로 이어지고 하나도 빠지지 않는다
    await m.page.keyboard.type('ab');assert.equal(await m.sent(),'a b');
    assert.deepEqual(m.errors,[]);await m.close();

    // 손가락으로 쓰는 기기: 아이폰 한글 키보드는 조합을 알리지 않고 앞 글자를 지웠다 다시 쓴다
    const t=await open({viewport:{width:390,height:780},hasTouch:true,isMobile:true});
    await t.page.click('#btnKbd');await t.sent();
    await t.done('나');assert.equal(await t.sent(),'나');
    await t.page.touchscreen.tap(200,300);
    assert.equal(await t.sent(),'누름 뗌');
    assert.deepEqual(await t.page.evaluate(()=>[document.activeElement.id,document.getElementById('kbd').value.includes('나')]),['kbd',false]);
    await t.mark('나');await t.sent();await t.page.touchscreen.tap(200,300);
    assert.equal(await t.sent(),'누름 뗌');
    await t.mark('ㄴ');assert.equal(await t.sent(),'ㄴ');
    assert.deepEqual(t.errors,[]);await t.close();
    console.log('ok macview_keys');
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
