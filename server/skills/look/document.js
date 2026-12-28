/* 문서 안에서 묶음마다 읽을 방향을 정한다. 원문, 순서, 초점은 그대로 둔다. */
;(() => {
  'use strict';
  const selector = '.sequence, .tbl-wrap, [data-layout]';
  const pen = document.createElement('canvas').getContext('2d');
  const px = x => parseFloat(x) || 0;
  const text = el => el.textContent.replace(/\s+/g, ' ').trim();
  const put = (el, key, value) => {
    if (el.dataset[key] !== value) el.dataset[key] = value;
  };
  // 한글과 좁은 영문, 크기를 키운 글을 같은 글자 수로 가늠하지 않는다.
  function measure(el, value = text(el)) {
    const s = getComputedStyle(el);
    const em = px(s.fontSize);
    if (!pen) return value.length * em;
    pen.font = s.fontWeight + ' ' + s.fontSize + ' ' + s.fontFamily;
    return Math.ceil(pen.measureText(value).width + value.length * px(s.letterSpacing));
  }
  function kind(el, items) {
    if (el.matches('.tbl-wrap')) return 'compare';
    if (el.matches('.sequence')) return 'steps';
    const hint = el.dataset.layout;
    if (hint && hint !== 'auto') return hint;
    if (items.some(x => x.querySelector('input,textarea,select'))) return 'list';
    if (items.every(x => x.querySelector('time'))) return 'schedule';
    if (el.matches('ol')) return 'steps';
    if (items.every(x => x.matches('button,a[href]'))) return 'actions';
    if (items.every(x => x.querySelector('data,meter,output'))) return 'metrics';
    if (items.every(x => x.matches('figure') && x.querySelector('img,picture'))) return 'gallery';
    return 'list';
  }

  // 표 머리 하나로 설명할 수 있는 표만 바꾼다. 병합한 표와 숫자 행렬은 열의 관계를 남긴다.
  function table(box, width, em) {
    const t = box.querySelector(':scope > table');
    if (!t || t.tHead?.rows.length !== 1 || t.querySelector('table')) return;
    const headers = Array.from(t.tHead.rows[0].cells);
    const rows = Array.from(t.tBodies).flatMap(group => Array.from(group.rows));
    const n = headers.length;
    if (n < 2 || !rows.length || headers.slice(1).some(h => !text(h)) ||
        rows.some(row => row.cells.length !== n) || t.querySelector('[colspan],[rowspan]')) {
      box.classList.remove('by-row');
      put(box, 'fit', 'table');
      return;
    }
    const labels = headers.map(text);
    const need = headers.map(h => Math.max(3 * em, Math.min(measure(h), 12 * em)));
    let compact = true;
    for (const row of rows) {
      for (let i = 0; i < n; i++) {
        const cell = row.cells[i];
        const value = text(cell);
        const len = measure(cell, value);
        if (len <= need[i] && len <= 5 * em) continue;
        if (i && len > 5 * em) compact = false;
        // 긴 문장은 2~3줄로, 한 단어와 짧은 날짜·금액은 한 줄로 읽을 여유를 둔다.
        const token = value.split(' ').reduce((a,b) => a.length > b.length ? a : b, '');
        const line = Math.min(len, Math.min(14 * em, Math.max(9 * em, len / 2.5)));
        const min = len <= 7 * em ? len : Math.max(measure(cell, token), line);
        need[i] = Math.max(need[i], min);
      }
    }
    const space = need.reduce((sum, size) => sum + size + (width < 600 ? 16 : 32), 8);
    const stack = space > width && !(compact && n > 4);
    if (stack) for (const row of rows) Array.from(row.cells).forEach((cell,i) => put(cell,'label',labels[i]));
    box.classList.toggle('by-row', stack);
    put(box,'fit',stack ? 'rows' : 'table');
  }

  function fit(el) {
    if (!el.isConnected || !el.clientWidth || el.closest('[data-layout="fixed"]')) return;
    const items = Array.from(el.children).filter(x => !x.hidden && x.getClientRects().length);
    if (!items.length) return;
    const style = getComputedStyle(el);
    const width = el.clientWidth - px(style.paddingLeft) - px(style.paddingRight);
    const em = px(style.fontSize) || 16;
    const type = kind(el, items);
    const count = items.length;
    if (type === 'compare') return table(el, width, em);
    if (type === 'schedule') {
      const time = Math.max(...items.map(x => measure(x.querySelector('time') || x)));
      put(el, 'fit', time < width * .38 && width - time > em * 10 ? 'agenda' : 'list');
      return;
    }
    // 글과 체크리스트는 한 단. 순서와 단추는 한 줄에 모두 담기거나 한 열이어야 한다.
    const steps = type === 'steps';
    const actions = type === 'actions';
    const independent = ['choices','gallery','metrics'].includes(type);
    if (count < 2 || (!steps && !actions && !independent)) {
      put(el, 'fit', 'list');
      return;
    }
    const minimum = {steps: 8, actions: 5, metrics: 6, gallery: 8, choices: 10}[type] * em;
    let cell = minimum;
    for (const item of items) {
      const title = item.querySelector('.step-name, h2, h3, strong, data, output, figcaption') || item;
      let want = measure(title) + 32;
      if (item.querySelector('p')) want = Math.max(want, Math.min(20 * em, measure(item.querySelector('p')) / 3 + 32));
      if (actions && item.querySelector('svg,img')) want += 28;
      cell = Math.max(cell, want);
    }
    const slots = Math.max(1, Math.floor((width + 12) / (cell + 12)));
    if (!independent) {
      const wide = !steps || (width >= 36 * em && window.matchMedia('(min-width: 721px)').matches);
      put(el,'fit',wide && slots >= count ? 'across' : 'list');
      return;
    }
    // 가능한 열 수 안에서 마지막 한 칸만 남는 경우를 줄인다.
    let cols = Math.min(count, slots);
    if (cols > 2 && count % cols === 1 && count % (cols - 1) !== 1) cols--;
    if (el.style.getPropertyValue('--columns') !== String(cols)) el.style.setProperty('--columns',cols);
    put(el,'fit',cols > 1 ? 'grid' : 'list');
  }

  let frame = 0;
  const observed = new Set();
  const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(queue) : null;
  function queue() {
    if (!frame) frame = requestAnimationFrame(refresh);
  }
  function refresh() {
    frame = 0;
    const groups = new Set(document.querySelectorAll(selector));
    for (const el of observed) if (!groups.has(el)) {
      resize?.unobserve(el);
      observed.delete(el);
    }
    for (const el of groups) {
      if (!observed.has(el)) { resize?.observe(el); observed.add(el); }
      fit(el);
    }
  }
  function start() {
    refresh();
    window.addEventListener('resize', queue);
    document.fonts?.ready.then(queue);
    document.fonts?.addEventListener?.('loadingdone', queue);
    new MutationObserver(queue).observe(document.body, {
      subtree: true, childList: true, characterData: true, attributes: true,
      attributeFilter: ['hidden','data-layout','style','class','open']
    });
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, {once:true});
  else start();
})();
