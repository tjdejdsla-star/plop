// 화면에 보인 누를 것과 실제로 눌린 것을 적는다. 점검이 화면보다 먼저 넣는다. 그림자 뿌리 안까지 본다.
// 이름은 "자리 › 하는 일" 이다. 줄마다 다른 번호는 # 으로 바꿔, 같은 단추가 줄 수만큼 늘어나지 않게 한다.
(() => {
  if (top !== self || window.plopSeen) return;
  // 누름이 끝나지 않았을 때 화면이 멈춰 있었는지 알 수 있게 오래 붙잡은 일을 적어 둔다
  const held = window.plopHeld = [];
  new PerformanceObserver(l => held.push(...l.getEntries().map(e => [performance.timeOrigin + e.startTime, e.duration]))).observe({ type: 'longtask', buffered: true });
  const PRESS = 'button,a[href],input:not([type=hidden]),select,textarea,summary,[contenteditable=""],[contenteditable=true],[onclick],[tabindex="0"]:not(.rt-rail,.tc-more),'
    + ['button', 'switch', 'tab', 'menuitem', 'menuitemradio', 'menuitemcheckbox', 'option', 'link', 'separator', 'slider', 'checkbox', 'radio'].map(r => `[role=${r}]`).join();
  const DOES = ['data-do', 'data-s3', 'data-act', 'data-account', 'data-a', 'data-s'], WHICH = ['data-v', 'data-k', 'data-value', 'data-tab', 'data-page', 'data-level', 'data-view', 'data-key'];
  // 하는 일을 적어 두지 않은 줄. 글이 줄마다 달라서 종류의 이름으로 적는다
  const ROWS = {
    '#toast[data-note] > span[role=button]': '알림 닫기',
    'button.plop-sent.sent-find': '보낸 메시지로 이동',
    '.th-proc-hd': '과정 펼치기', '.th-proc-tg:not(.up)': '과정 보기', '.th-allow-hd': '허용한 것 펼치기', '.th-sl-btn': '단계 펼치기', '.th-sl-row': '단계의 일 열기', '.th-flow': '하는 중인 일 열기', '.th-job': '멈춘 일의 상자 열기', '.th-more': '결과 화면 열기', 'button.md-frow': '결과 파일 열기', '.th-ph>button': '과정의 걸음 펼치기', '.sh-st.tog, .sh-st.tog *': '일의 단계 펼치기',
    '.sh-said>button': 'AI 가 남긴 말 펼치기',
    '.rt-vd': '답의 영상 틀기', '.rt-it': '답의 카드 크게 보기', '.rt-lk': '답의 링크 열기', '.rt-copy': '답의 글 복사',
    '.picked .inspect': '첨부 확인', '.attachment-review [aria-label*="번째 첨부, "]': '첨부 고르기', '.picked .remove-picked, .attachment-review [aria-label$=" 빼기"], .at [aria-label$=" 빼기"]': '첨부 빼기', '[aria-label^="작업 폴더, "]': '작업 폴더 고르기', '[aria-label$=" · 답장"], [data-in^="inbox:"]': '답장 칸',
    '#pmBox .s3x .s3r': '권한 기록의 줄', '#pmBox [aria-label$=" 지우기"]': '허용한 것 지우기', '[data-instruction]': '스레드마다 적는 요청',
  };
  const roots = new Set([document]), KEPT = 'plopSeen';
  // 처음 안내처럼 다른 화면으로 넘어가도 앞에서 적은 것이 남게
  const { seen, used } = JSON.parse(sessionStorage.getItem(KEPT)) || { seen: {}, used: {} };
  const attach = Element.prototype.attachShadow;
  Element.prototype.attachShadow = function (how) {
    const root = attach.call(this, how);
    roots.add(root);
    root.addEventListener('change', note, true);   // 이것만은 그림자 뿌리 밖으로 나오지 않는다
    return root;
  };

  const up = e => e.parentElement || (e.getRootNode().host ?? null);
  const plain = s => (s || '').replace(/\s+/g, ' ').trim().replace(/\d+/g, '#').slice(0, 28);
  // 여러 줄 쓰는 칸의 글은 이름이 아니라 적어 둔 것이라, 붙은 제목으로 적는다
  const titled = e => e.matches('textarea') ? e.labels?.[0]?.firstElementChild?.innerText || '쓰는 칸' : '';
  const said = e => plain(e.getAttribute('aria-label') || e.title || e.placeholder || titled(e) || e.innerText || e.textContent);
  // 내 차례와 결과 카드는 어디에 놓여도 같은 카드다. 글이 일마다 다른 것(고르는 말, 스레드 이름, 파일)은 종류로 적는다
  const CARDS = { 'data-tc': '내 차례 카드', 'data-rc': '결과 카드' };
  const PARTS = { '.tc-links a': '내 차례 카드 › 바깥 주소 열기', '.tc-write input': '내 차례 카드 › 쓰는 칸', 'a.rc-file': '결과 카드 › 파일 내려받기', 'button.rc-file': '결과 카드 › 파일 열기',
    '.gr-lg button': '도표 › 선 하나만 보기', '.gr-sw': '도표 › 표로 바꾸기', '.gr-more': '도표 › 더 보기' };
  function onCard(e) {
    // 같은 동작을 아래 줄과 대화 본문에 함께 쓴다. 번호나 바뀌는 진행 문구와 무관하게 동작별로 확인한다.
    // 파일 검색은 data-line 에 행 번호를 싣는다. 진행 줄의 동작명과 나눠 기록한다.
    if (e.matches('#hits [data-do=hit][data-line]')) return '파일 내용 찾기 › 찾은 줄 열기';
    if (e.hasAttribute('data-line')) return '스레드 진행 줄 › ' + e.dataset.line.split(':')[0];
    const part = Object.keys(PARTS).find(c => e.matches(c));
    if (part) return PARTS[part];
    const at = Object.keys(CARDS).find(a => e.hasAttribute(a));
    if (!at) return '';
    const [kind] = e.getAttribute(at).split(':'), label = kind === 'act' || kind === 'next';
    return (e.closest('.rc-step') ? '하는 일 카드' : CARDS[at]) + ' › ' + (e.closest('.tc-pick') ? '하나 고르기' : label ? said(e).replace(/ ?#$/, '') : kind);
  }
  function name(e) {
    const card = onCard(e);
    if (card) return card;
    const does = DOES.find(a => e.getAttribute(a));
    const which = WHICH.map(a => e.getAttribute(a)).find(v => /^[a-z][\w:-]{0,24}$/i.test(v || '') && !/\d.*\d.*\d|[A-Z].*[A-Z].*[A-Z]|^(?=.*[A-Z\d])[\w-]{10,}$/.test(v));   // 숫자나 큰 글자가 여럿이거나 길게 섞였으면 줄마다 다른 번호다
    const call = (e.getAttribute('onclick') || '').match(/[\w.]+(?=\()/g)?.find(f => !/^(event|if|this)/.test(f));
    const row = Object.keys(ROWS).find(c => e.matches(c));
    const what = does ? e.getAttribute(does) : row ? ROWS[row] : call || (e.id ? '#' + e.id : '') || e.name || said(e) || e.tagName.toLowerCase();
    let place = up(e);
    while (place && !(place.id && !/^(ui|studio|app|main|shell|wd|wdS)$/.test(place.id))) place = up(place);
    return plain(place?.id) + ' › ' + plain(what) + (which && which !== what ? ' ' + plain(which) : '');
  }
  /// 그 자리를 누르면 이것이 눌리는가
  function onTop(e, x, y) {
    let hit = document.elementFromPoint(x, y);
    while (hit?.shadowRoot) { const in_ = hit.shadowRoot.elementFromPoint(x, y); if (!in_ || in_ === hit) break; hit = in_; }
    for (let p = hit; p; p = up(p)) if (p === e) return true;
    return hit ? e.contains(hit) : false;
  }
  /// 굴리면 나오는가. 굴리는 칸이 다른 화면 뒤에 깔려 있으면 굴릴 수 없다
  function canScrollTo(e) {
    for (let p = up(e); p; p = up(p)) {
      if (p.scrollHeight <= p.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(p).overflowY)) continue;
      const r = p.getBoundingClientRect(), mid = (a, b, most) => (Math.max(0, a) + Math.min(most, b)) / 2;
      return onTop(p, mid(r.left, r.right, innerWidth), mid(r.top, r.bottom, innerHeight));
    }
    return false;
  }
  /// 사람이 볼 수 있고 누를 수 있는가. 다른 것에 덮여 있으면 아니다
  function open(e) {
    if (e.disabled || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
    const r = e.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
    if (r.width < 2 || r.height < 2) return false;
    return x < 0 || y < 0 || x > innerWidth || y > innerHeight ? canScrollTo(e) : onTop(e, x, y);
  }
  function look() {
    for (const root of roots) for (const e of root.querySelectorAll(PRESS)) {
      const n = name(e);
      if (!(n in seen) && open(e)) seen[n] = said(e);
    }
  }
  function note(event) {
    for (const e of event.composedPath()) if (e instanceof Element && e.matches(PRESS)) { const n = name(e); used[n] = said(e); seen[n] ??= used[n]; return; }
  }
  for (const kind of ['click', 'input', 'change', 'contextmenu', 'keydown', 'drop']) addEventListener(kind, e => {
    // 적는 칸과 끄는 손잡이는 글쇠도 쓰는 것이다. 단추 위에서 누른 글쇠는 Enter 와 Space 만 누른 것으로 친다(그때는 click 이 따라온다)
    if (kind !== 'keydown' || e.composedPath()[0].matches?.('input,textarea,select,[contenteditable],[role=separator],[role=slider]')) note(e);
  }, true);
  setInterval(look, 200);
  // 메뉴는 떴다가 곧 눌려 사라진다. 누르기 바로 앞에도 보아 두어야 함께 있던 것을 돌 때마다 똑같이 적는다
  for (const kind of ['pointerdown', 'keydown']) addEventListener(kind, look, true);
  addEventListener('pagehide', () => sessionStorage.setItem(KEPT, JSON.stringify({ seen, used })));
  window.plopSeen = { take: () => { look(); return { seen, used }; } };
})();
