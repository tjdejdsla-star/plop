function todayHTML(m){ const days=weekDays(), d=days[selIdx()], n=dDiff(d.d), isT=n===0, F=isT?todayFacts():{facts:[]};
  const now=new Date(), nowM=now.getHours()*60+now.getMinutes(), mins=s=>{ const p=/^(\d{2}):(\d{2})/.exec(s||''); return p?+p[1]*60+ +p[2]:-1 };
  let nowPut=false; const evs=[];
  const events=d.ev.slice().sort((a,b)=>Number(b.all)-Number(a.all));
  events.forEach((e,i)=>{ if(isT&&!nowPut&&!e.all&&mins(e.a)>nowM){ evs.push(`<li class="nowl"><b>지금 ${String(now.getHours()).padStart(2,'0')}:${String(now.getMinutes()).padStart(2,'0')}</b><span></span></li>`); nowPut=true; }
    const sub=[e.s?esc(e.s):'', e.b&&e.b!==e.a&&!e.dl&&!e.all?esc(e.b)+'까지':''].filter(Boolean).join(' · ');
    const ed=e.sid&&S.evEdit===e.sid;
    evs.push(`<li class="${e.dl?'dl2':''}${isT&&!e.all&&mins(e.b||e.a)>=0&&mins(e.b||e.a)<nowM?' gone':''}${e.sid?' evr':''}${ed?' on':''}"${e.sid?` role="button" tabindex="0" data-act="evpick" data-id="${e.sid}" aria-expanded="${!!ed}" title="눌러서 고치기"`:''}><b>${e.all?(i?'':'종일'):e.dl?(e.a?e.a+' 마감':'마감'):esc(e.a)}</b><span>${esc(e.t)}${sub?`<small>${sub}</small>`:''}</span>${e.sid?ic('chev',ed?'rot':''):''}</li>`);
    if(ed){ const kt='evt:'+e.sid, kw='evw:'+e.sid, w0=`${d.mon}월 ${d.day}일${e.a?' '+e.a:''}`; evs.push(S.evAsk===e.sid?`<li class="eved"><div class="evf"><p class="quiet">'${esc(e.t)}' 일정을 지울까요? 알림도 함께 없어져요.</p><div class="memo-choices"><button class="btn w sm" data-act="evact" data-v="no" data-id="${e.sid}">취소</button><button class="btn k sm" data-act="evact" data-v="del" data-id="${e.sid}">지우기</button></div></div></li>`:`<li class="eved"><div class="evf"><label><span class="lab">이름</span><input data-ed="${kt}" value="${esc(ED[kt]??e.t)}" maxlength="80" autocomplete="off"></label><label><span class="lab">때</span><input data-ed="${kw}" value="${esc(ED[kw]??w0)}" maxlength="60" autocomplete="off" placeholder="12월 24일 저녁 7시"></label><div class="memo-choices"><button class="btn w sm" data-act="evact" data-v="ask" data-id="${e.sid}">지우기</button><span class="sp"></span><button class="btn w sm" data-act="evpick" data-id="${e.sid}">닫기</button><button class="btn k sm" data-act="evact" data-v="save" data-id="${e.sid}">저장</button></div></div></li>`); } });
  if(isT&&!nowPut&&d.ev.some(e=>e.a)) evs.push(`<li class="nowl"><b>지금 ${String(now.getHours()).padStart(2,'0')}:${String(now.getMinutes()).padStart(2,'0')}</b></li>`);
  const ev=evs.join('');
  const week=`<div class="wk" role="group" aria-label="날짜 선택">${days.map((x,i)=>`<button data-act="wk" data-v="${i}" aria-pressed="${selIdx()===i}"${dDiff(x.d)===0?' aria-current="date"':''} aria-label="${x.mon}월 ${x.day}일 ${x.w}요일" class="${dDiff(x.d)===0?'td ':''}${x.off?'off ':''}${dDiff(x.d)<0?'past':''}"><span>${x.w}</span><b>${x.day}</b><i class="${x.ev.length?'dot':''}"></i></button>`).join('')}</div>`;
  const wt=F.weather?`<em class="wx">${esc(F.weather.text||'')}${F.weather.temp!=null?` ${esc(String(F.weather.temp))}°`:''}</em>`:'';
  const year=d.d.getFullYear()!==TODAY().getFullYear()?d.d.getFullYear()+'년 ':'';
  const nar=narOn();
  const big=`${nar?`<div class="day-n" role="heading" aria-level="1" aria-live="polite"><b>${d.day}</b><span>${d.w}요일<small>${relDay(n)}${wt?' · '+wt:''}</small></span></div>`:''}<div class="today-h">${nar?`<div class="dayb"><b>${year}${d.mon}월</b></div>`:`<div class="dayb" role="heading" aria-level="1" aria-live="polite"><small>${relDay(n)}${wt?' · '+wt:''}</small><b>${year}${d.mon}월 ${d.day}일 ${d.w}요일</b></div>`}<span class="sp"></span>${S.wk||!isT?`<button class="btn w sm" data-act="wkgo" data-v="0" title="오늘로 (T)">오늘로</button>`:''}<button class="ib" data-act="wkgo" data-v="-1" aria-label="이전 날" title="이전 날">${ic('back')}</button><button class="ib fl" data-act="wkgo" data-v="1" aria-label="다음 날" title="다음 날">${ic('back')}</button></div>`;
  const facts=F.facts.length?`<section><div class="ch2"><b>오늘 알아 둘 것</b></div>${F.facts.map(f=>`<p class="meal"><b>${esc(f.label)}</b> ${esc([f.value].concat(f.more||[]).filter(Boolean).join(' · '))}${f.sub?`<small class="quiet"> ${esc(f.sub)}</small>`:''}</p>`).join('')}</section>`:'';
  const failed=!d.loaded&&calFailed[d.k];
  const evEmpty=`<li class="cal-status"><span class="quiet" role="status">${failed?'이날 일정을 받지 못했어요.':!d.loaded?'불러오는 중이에요.':d.off?'쉬는 날이에요.':'이날은 일정이 없어요.'}</span>${failed?'<button type="button" class="btn w sm" data-act="calRetry">다시 시도</button>':''}</li>`;
  const section=(title,count)=>`<div class="ch2" role="heading" aria-level="2"><b>${title}</b>${count?`<small>${count}</small>`:''}</div>`;
  return `<div class="pg today${m.w<760?' c':''}" data-day="${d.k}"><div class="bd"><div class="tpad">${big}${week}<div class="cols${facts?'':' one'}">
    <section>${section('일정',d.ev.length)}<ul class="sched">${ev||evEmpty}</ul>${isT&&!d.ev.length&&d.loaded?`<p class="hint">plop 에게 "금요일 3시에 도서관 책 반납"처럼 말하면 일정에 적고 알려 줘요.</p>`:''}</section>${facts}</div></div></div>${dockFoot()}</div>`; }

// Replacing a page also removes its focused control. Keep only small values from the
// active pane so an old network response can never reclaim focus from another page.
function calendarPosition(pane) {
  const page=pane.querySelector('.today[data-day]');
  if(!page) return null;
  const target=page.getRootNode().activeElement;
  const button=page.contains(target) ? target.closest('button[data-act]') : null;
  return {day:page.dataset.day, motion:page._motion, action:button?.dataset.act, value:button?.dataset.v};
}

function calendarRestore(pane, before) {
  if(!before) return;
  const page=pane.querySelector('.today[data-day]');
  if(!page) return;
  const day=page.dataset.day, changed=day!==before.day;
  const selected=page.querySelector('.wk [aria-pressed="true"]');
  // A fast response can replace the pane again during the same day change.
  // Continue the original 190 ms animation from its current position.
  const now=performance.now();
  const motion=changed?{start:now,step:day>before.day?'forward':'back',week:wkOf(day)!==wkOf(before.day)}:before.motion;
  if(motion && now-motion.start<190 && !document.hidden && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
    page._motion=motion;
    page.dataset.step=motion.step;
    page.style.setProperty('--cal-delay',(motion.start-now)+'ms');
    if(motion.week) page.dataset.weekChanged='true';
  }
  if(!before.action) return;
  const exact=[...page.querySelectorAll('button[data-act]')].find(b=>
    b.dataset.act===before.action && b.dataset.v===before.value);
  const target=before.action==='wk' && changed ? selected : (exact || selected);
  target?.focus({preventScroll:true});
}
