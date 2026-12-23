// 시험용 HTML 안에서만 실행. 실제 등록 목록과 전환 함수를 사용한다.
window.addEventListener('load', () => setTimeout(() => {
  const errors = [];
  const check = (ok, why) => { if (!ok) errors.push(why); };
  const all = selector => Array.from(document.querySelectorAll(selector));
  const ids = [];
  try {
    const {order, show, dockRoom} = window.screenProbe;
    const views = all('.view, .views > section, [id^="v-"]');
    const tabs = all('#pill [data-v]').map(b => b.dataset.v);
    const names = views.map(v => v.id.slice(2));
    for (const key of new Set([...order, ...tabs, ...names])) {
      const one = list => list.filter(k => k === key).length === 1;
      check(key && one(order) && one(tabs) && one(names), key + ' 화면·전환 순서·탭 누락 또는 중복');
    }
    check(order.includes('flow') && order.length > 1, '기본 화면 누락');
    if (typeof window.PLOP_API === 'string') {
      check(order.includes('th') && order.includes('memo'), '넓은 창의 추가 화면 초기화 실패');
    }
    const box = document.getElementById('composer');
    for (const v of views) {
      const key = v.id.slice(2);
      ids.push(key);
      const label = v.getAttribute('aria-label')?.trim();
      check(v.id === 'v-' + key && v.matches('#screen .views > .view') &&
            label && label !== 'undefined', v.id + ' 공통 목록 구조 또는 화면 이름 누락');
      if (!order.includes(key) || !tabs.includes(key)) continue;
      show(key, true);
      const active = all('.view.on');
      check(active.length === 1 && active[0] === v && v.clientHeight > 0 &&
            getComputedStyle(v).visibility === 'visible' && +getComputedStyle(v).opacity > 0 &&
            document.querySelector('#pill [aria-selected="true"]')?.dataset.v === key,
            key + ' 화면 열기 또는 선택 표시 실패');
      if (key === 'flow') continue; // 홈은 스크롤 목록이 아닌 물방울 무대
      const filler = document.createElement('div'), last = document.createElement('div');
      filler.style.cssText = 'height:200vh;flex:none';
      last.textContent = '끝 줄 확인';
      last.style.cssText = 'height:32px;flex:none';
      v.append(filler, last);
      const min = box.style.minHeight;
      const h = box.offsetHeight;
      for (const tall of [false, true]) {
        if (tall) box.style.minHeight = (h + 110) + 'px';
        dockRoom();
        v.scrollTop = v.scrollHeight;
        const end = last.getBoundingClientRect(), input = box.getBoundingClientRect();
        const area = v.getBoundingClientRect();
        check(h > 0 && (!tall || box.offsetHeight > h) && input.height > 0 &&
              ['auto','scroll'].includes(getComputedStyle(v).overflowY) && v.scrollTop > 0 &&
              end.height > 0 && end.top >= Math.max(0, area.top) - 1 &&
              end.bottom <= Math.min(innerHeight, area.bottom, input.top) + 1,
              key + (tall ? ' 늘어난' : ' 기본') + ' 입력창에서 끝 줄 가림 또는 스크롤 불가');
      }
      box.style.minHeight = min;
      dockRoom();
      filler.remove();
      last.remove();
      show('flow', true);
      check(document.querySelector('.view.on')?.id === 'v-flow', key + ' 홈 복귀 실패');
    }
  } catch (e) {
    errors.push('화면 시험 중 오류 ' + e.name + ' ' + String(e.message).slice(0, 100));
  }
  const out = document.createElement('pre');
  out.id = 'screen-check-result';
  out.textContent = JSON.stringify({width:innerWidth, ids, errors});
  parent.document.body.appendChild(out);
}, 1200));
