// The classic screen and the responsive settings panel use the same confirmed values.
// Do not replay a test push or a stale preference change after a proxy timeout.
const noticePrefs = {
  current: null,
  pending: new Set(),
  failed: new Map(),
  testing: false,
  testAfter: 0,
  receipt: '',
  changed: null,
  receive(value){
    if(!value || typeof value !== 'object') return;
    this.current = {...value};
    for(const [key, wanted] of this.failed) {
      if(this.current[key] === wanted) this.failed.delete(key);
    }
    this.paint();
  },
  paint(){
    const data = this.current || {};
    document.querySelectorAll('[data-nq]').forEach(b=>{
      const active = String(data.span === b.dataset.nq);
      if(b.getAttribute('aria-pressed') !== active) b.setAttribute('aria-pressed', active);
      const busy = this.pending.has('span');
      if(b.disabled !== busy) b.disabled = busy;
    });
    const text = document.getElementById('ntPush'), button = document.getElementById('ntTest');
    const info = this.receipt || data.push?.say || '확인하는 중';
    if(text && text.textContent !== info) text.textContent = info;
    const disabled = !live || this.testing || !data.push?.can_test;
    if(button && button.disabled !== disabled) button.disabled = disabled;
    this.changed?.();
  },
  async save(key,value){
    const field = key === 'quiet' ? 'span' : key;
    const before = this.current?.[field];
    if(this.pending.has(field) || before === value) return;
    if(!live){ this.receive({...this.current,[field]:value}); return; }
    if(before == null) return;
    this.pending.add(field);
    this.failed.delete(field);
    this.paint();
    try{
      const result = await post1('/notify/settings',{[key]:value});
      if(result?.[field] !== value) throw Error('미확인');
      // A stream update received during this POST wins over an older response.
      if(this.current[field] === before) this.current = {...this.current, [field]:value};
    }catch(_){
      if(this.current?.[field] !== value) this.failed.set(field,value);
    }finally{
      this.pending.delete(field);
      this.paint();
    }
  },
  async test(){
    if(!live || this.testing || performance.now() < this.testAfter || !this.current?.push?.can_test) return;
    this.testing = true;
    this.receipt = '';
    this.paint();
    try{
      const r = await post1('/push/test',{});
      if(r?.ok !== true || !Number.isSafeInteger(r.sent) || r.sent < 0) throw Error('미확인');
      this.receipt = r.sent ? '테스트 알림 '+r.sent+'건을 발송했어요.' :
        r.why ? '보내지 못했어요. '+r.why : '발송된 알림이 없어요. 기기 연결과 알림 권한을 확인해 주세요.';
    }catch(e){
      this.receipt = e?.plop ? '보내지 못했어요. '+e.message : '테스트 알림이 전송됐는지 확인하지 못했어요.';
    }finally{
      // A queued double tap may arrive just after the response repaints the control.
      this.testAfter = performance.now() + 750;
      this.testing = false;
      this.paint();
    }
  }
};
function ntSync(n){ if(n) noticePrefs.receive(n); else noticePrefs.paint(); }
document.addEventListener('click', async e=>{
  const b = e.target.closest?.('[data-nq],#ntTest');
  if(!b || b.disabled) return;
  haptic('light');
  if(b.id === 'ntTest') await noticePrefs.test();
  else {
    await noticePrefs.save('quiet', b.dataset.nq);
    if(noticePrefs.failed.has('span')) toast('조용한 시간을 저장하지 못했어요.');
  }
});
