// 답의 모양: 갈 곳과 물건은 사진 카드로, 일정, 비교, 숫자, 차트, 영상은 저마다의 모양으로. 사진과 영상의 정보는 가짜 인터넷이 준다(web.mjs).
import { Web } from '../web.mjs';
import { nap } from '../plop.mjs';

export const title = '답의 모양';
const SAY = '#home-say', VIEW = '.vw.on';
const SHOWN = 'search1.daumcdn.net/argon/', card = (name, n) => `{ndid64:"${n}",url:"https://${SHOWN}320x320_85_c/${name}-${n}",docurl:"https://trip.example/${n}",org_title:"${name}",thumbnail:"https://${SHOWN}656x0_80_wr/${name}-${n}"}`;
const TUBE = 'abcdefghijk';
const PAGES = {
  'search.daum.net/search': [1, 2, 3, 4].map(n => card('Pic', n)).join(','),
  'www.youtube.com/oembed': ['application/json', '{"title":"느린 산책","author_name":"걷는 이"}'],
};
const fence = (kind, ...rows) => ['```' + kind, ...rows, '```'].join('\n');
const PLACES = fence('곳', '별빛온실 | 실내라 비가 와도 괜찮아요 | 별빛온실', '달마루 전망대 | 해 질 때 좋아요. [안내](https://moon.example/a) | 달마루 전망대', '구름다리 | 아이와 걷기 좋아요 | 구름다리');

export async function run(t) {
  const web = new Web(t.plop.port + 9, PAGES, [[SHOWN + '656x0_80_wr/', 656, 440], ['i.ytimg.com/vi/', 640, 360]]);
  await web.open();
  try {
    await t.start({ env: { PLOP_FAKE_WEB: String(web.port) } });
    await t.page.route(/youtube-nocookie\.com/, r => r.fulfill({ contentType: 'text/html', body: '' }));   // 영상을 트는 창은 주소까지만 본다
    await places(t, web);
    await viewer(t);
    await shapes(t);
    await charts(t);
    await glances(t);
    await film(t);
    await later(t);
    await slow(t, web);
    await room(t);
  } finally {
    web.close();
  }
}

/// 홈에서 한 말에 그 답이 올 때까지.
async function talk(t, said, answer, shown) {
  t.acts([{ when: said, talk: answer }]);
  await t.write('#entry', said);
  await t.keys('Enter');
  await t.sees(`${SAY} ${shown}`, 40);
}

const loaded = (t, where, n) => t.until(() => t.page.locator(where + ' img').evaluateAll((l, n) => l.length === n && l.every(i => i.naturalWidth > 0), n), `사진 ${n}장이 보이지 않아요: ${where}`, 15);

async function places(t, web) {
  await t.check('갈 곳을 물으면 사진 카드로 답하고, 사람이 말한 이름만 검색함', async () => {
    await talk(t, '별빛온실이랑 달마루 전망대 가운데 어디가 좋아?', `비가 오면 **온실**이 나아요.\n\n${PLACES}\n\n차로 20분쯤 걸려요.`, '.rt-it >> text=별빛온실');
    await loaded(t, SAY, 2);
    const asked = web.asked.filter(a => a.startsWith('search.daum.net')).map(a => a.split('q=')[1]);
    if (asked.sort().join() !== '달마루 전망대,별빛온실') throw Error('검색에 다른 말이 나갔어요: ' + asked);
    const words = await t.text(SAY);
    if (/[|`]|\*\*|\]\(/.test(words)) throw Error('기호가 보여요: ' + words);
    if (words.split('별빛온실').length !== 2) throw Error('같은 말이 두 번 보여요: ' + words);
  });
}

async function room(t) {
  await t.check('프로젝트 대화의 답도 첫 화면의 답과 같은 모양: 사진 카드, 표, 차트, 주소, 영상', async () => {
    const LOG = '#messages .answer';
    t.acts([{ when: '방에서 물어', talk: `${PLACES}\n\n| 곳 | 값 |\n|---|---|\n| 온실 | 3천 원 |\n\n${fence('차트', '손님 | 명', '월 | 32', '화 | 41', '수 | 38', '목 | 57')}\n\n자세한 것은 https://guide.example/b 에 있고 영상 주소는 https://youtu.be/${TUBE} 예요.\n\nhttps://youtu.be/${TUBE}` }]);
    await t.post('/projects', { name: '나들이' });
    await t.post('/capture', { text: '별빛온실이랑 달마루 전망대, 방에서 물어 볼까?', from: 'windows', room: '나들이' });
    await t.reload();
    await t.press('#rail [data-do="main"]');
    await t.press('#tree [data-do="project"][data-p="나들이"]');
    await t.sees(LOG + ' .rt-it >> text=별빛온실', 40);
    await loaded(t, LOG + ' .rt-big', 2);
    for (const one of ['.md-tbl td >> text=3천 원', '.rt-ch >> text=57', '.rt-vd']) await t.sees(`${LOG} ${one}`);
    await t.outside(() => t.press(LOG + ' .tk-a:text-is("guide.example/b")'), /guide\.example\/b/);
    await t.outside(() => t.press(LOG + ' .tk-a:text-is("youtu.be/' + TUBE + '")'), new RegExp(TUBE));
    await play(t, LOG);
    const words = await t.text(LOG);
    if (/[|`]|\*\*|https:/.test(words)) throw Error('기호가 보여요: ' + words);
    await t.post('/capture', { text: '하나 더, 방에서 물어 볼까?', from: 'windows', room: '나들이' });
    await t.until(async () => await t.count(LOG + ' .rt-ch') === 2, '두 번째 답이 보이지 않아요', 20);
    await t.same(() => t.count(LOG + '.md.rt'), 2, '새 말이 온 뒤에 앞의 답이 글 꼴을 잃었어요');
  });
}

async function slow(t, web) {
  await t.check('사진을 찾는 데 오래 걸려도: 글과 카드가 먼저 나오고, 찾은 사진은 그 자리에 채워짐', async () => {
    // 새로 열린 홈의 말풍선이 나타나는 동안 사진을 먼저 보내 버리지 않는다.
    let release, pending = false;
    const read = new Promise(ok => { release = ok; });
    web.beforeAnswer = async at => {
      await nap(1500);
      if (at.startsWith(SHOWN)) {
        pending = true;
        await read;
      }
    };
    try {
      await talk(t, '은하수 온실은 어때?', `조용해서 좋아요.\n\n${fence('곳', '은하수 온실 | 저녁에도 열어요 | 은하수 온실')}`, '.rt-it >> text=저녁에도 열어요');
      await t.until(() => pending, '온실 사진을 요청하지 않았어요');
      const first = await t.page.locator(SAY).evaluate(box => ({ text: box.innerText, photo: !!box.querySelector('img') }));
      if (first.photo || !first.text.includes('조용해서 좋아요.')) throw Error('사진보다 먼저 보여야 할 글과 카드를 확인하지 못했어요');
      if (/[|`]/.test(first.text)) throw Error('기호가 보여요: ' + first.text);
    } finally {
      release();
      web.beforeAnswer = null;
    }
    await loaded(t, SAY + ' .rt-it:has-text("은하수 온실")', 1);
  });
}

async function viewer(t) {
  const link = say => `${VIEW} .rt-go a:text-is("${say}")`;
  await t.check('사진 카드를 누르면 사진이 크게 보이고 까닭과 갈 곳이 함께 나옴', async () => {
    await t.press(SAY + ' .rt-it:has-text("달마루 전망대")');
    await t.sees(VIEW + ' .rt-ab >> text=해 질 때 좋아요');
    await t.until(() => t.page.locator(VIEW + ' img').evaluateAll(l => l.some(i => i.naturalWidth > 600)), '크게 보이지 않아요', 10);
  });
  await t.check('같은 답의 사진은 옆으로 넘겨 봄: 단추로 가고 화살표 키로 돌아옴', async () => {
    const at = say => t.until(async () => (await t.text(VIEW + ' .vw-ct')) === say, '넘어가지 않아요: ' + say);
    await at('2 / 2');
    await t.press(VIEW + ' [aria-label="앞의 것"]');
    await at('1 / 2');
    await t.sees(VIEW + ' .rt-ab >> text=실내라 비가 와도 괜찮아요');
    await t.keys('ArrowRight');
    await at('2 / 2');
    await t.sees(VIEW + ' .rt-ab >> text=해 질 때 좋아요');
  });
  await t.check('지도, 자세히, 사진 출처는 브라우저에 열림', async () => {
    await t.outside(() => t.press(link('지도')), /map\.kakao\.com\/link\/search\//);
    await t.outside(() => t.press(link('자세히')), /moon\.example\/a/);
    await t.outside(() => t.press(link('사진 출처')), /trip\.example\/\d/);
    await t.keys('Escape');
    await t.gone(VIEW + ' .rt-ab');
  });
}

async function shapes(t) {
  await t.check('일정은 때를 따라 이어지고, 비교는 나란히, 숫자는 크게 나옴', async () => {
    const plan = fence('일정', '오전 10시 | 공원 걷기 | 해 들 때가 예뻐요', '12시 | 점심 | 근처 국숫집');
    const versus = fence('비교', ' | 달폰 | 별폰', '무게 | 170g | 190g', '배터리 | 20시간 | 26시간');
    await talk(t, '내일 일정과 달폰 별폰 견주기', [plan, versus, fence('숫자', '21도 | 내일 낮 | 오늘보다 따뜻해요')].join('\n\n'), '.rt-plan .rt-when >> text=오전 10시');
    await t.sees(SAY + ' .rt-vs >> text=26시간');
    await t.sees(SAY + ' .rt-st b:text-is("21도")');
  });
  await t.check('까닭 없이 이름만 있는 사진들은 옆으로 넘겨 봄', async () => {
    const names = ['치즈 고양이', '턱시도 고양이', '삼색 고양이'];
    await talk(t, names.join(', ') + ' 보여 줘', fence('카드 넘겨', ...names.map(n => `${n} |  | ${n}`)), '.rt-flip .rt-rail');
    await t.until(() => t.page.locator(SAY + ' .rt-dots i').count().then(n => n === 3), '점이 셋이 아니에요');
    await t.find(SAY + ' .rt-rail').first().evaluate(el => { el.scrollLeft = el.scrollWidth; });
    await t.sees(SAY + ' .rt-dots i:last-child.on');
  });
}

async function charts(t) {
  const CH = SAY + ' .rt-ch', said = CH + ' .gr-say.on';
  /// 도표의 그 자리를 짚는다. 말풍선이 물방울에서 나오는 동안은 자리가 움직인다
  const point = (on, x, want) => t.until(async () => {
    const at = await t.find(`${CH} ${on}`).first().boundingBox();
    await t.page.mouse.move(at.x + at.width * x, at.y + at.height / 2);
    return await t.count(said) && want.test(await t.text(said));
  }, '짚은 때의 값이 보이지 않아요: ' + want);
  await t.check('선 도표를 짚으면 그때의 값이 보이고, 떠나면 사라짐', async () => {
    await talk(t, '내일 기온 어때?', fence('차트', '내일 기온 | 도 | 선', '6시 | -9', '10시 | -3', '14시 | 1', '18시 | -2'), '.rt-ch svg');
    await point('.gr-p', .99, /18시.*[-−]2도/);
    await t.page.mouse.move(2, 2);
    await t.gone(said);
  });
  await t.check('선이 둘인 도표: 이름을 누르면 그 선만 또렷해지고, 표로 보기와 도표로 보기로 바뀜', async () => {
    const name = CH + ' .gr-lg button:has-text("온실")';
    await talk(t, '온실이랑 마당 온도 견줘 줘', fence('차트', '한 주 온도 | 도 | 선 | 온실 | 마당', '월 | 18 | 4', '화 | 19 | 6', '수 | 17 | 2', '목 | 20 | 5', '금 | 21 | 7'), '.rt-ch .gr-lg');
    await t.press(name);
    await t.same(() => t.attr(name, 'aria-pressed'), 'true', '선이 골라지지 않아요');
    await t.press(name);
    await t.press(CH + ' .gr-sw:text-is("표로 보기")');
    await t.sees(CH + ' .gr-tb td >> text=21');
    await t.gone(CH + ' .gr-b svg');
    await t.press(CH + ' .gr-sw:text-is("도표로 보기")');
    await t.sees(CH + ' .gr-b svg');
  });
  await t.check('줄이 많은 막대: 열만 보이다가 더 보기를 누르면 모두 보임', async () => {
    const rows = Array.from({ length: 14 }, (_, i) => `${i + 1}번 가게 | ${140 - i * 7}`);
    await talk(t, '가게마다 손님이 얼마나 와?', fence('차트', '손님 | 명 | 막대', ...rows), '.rt-ch .gr-more');
    await t.same(() => t.count(CH + ' .gr-row'), 10, '처음에 보이는 줄이 달라요');
    await t.press(CH + ' .gr-more');
    await t.same(() => t.count(CH + ' .gr-row'), 14, '모두 보이지 않아요');
  });
}

async function glances(t) {
  const GL = SAY + ' .gl-box', drew = n => t.until(() => t.page.locator(GL + ' .gl-ink path').count().then(c => c >= n), '도식의 면과 선이 그려지지 않았어요');
  await t.check('한눈에 도식: 적은 내용이 정해진 모양으로 그려지고, 기호는 보이지 않음', async () => {
    const change = fence('한눈에 전후', '겹친 일 합치기', '* 함께 도는 일 | 최대 3개 / 램 경고면 1개 | 최대 10개', '겹치는 일 | 8개만 봄 | 하는 중인 일 먼저', '> 12개로 해 봤어요.');
    const split = fence('한눈에 갈래', '부탁이 가는 길', '말하기 | 한 줄', '가르기', '- 바로 답 | 대화로', '- * 일로 맡김 | 알맞은 AI 에게');
    await talk(t, '뭐가 바뀌었는지 한눈에 보여 줘', `이렇게 바뀌었어요.\n\n${change}\n\n${split}`, '.gl-box >> text=하는 중인 일 먼저');
    await t.sees(GL + ' .gl-key >> text=최대 10개');
    await drew(6);
    const words = await t.text(SAY);
    if (/[|`*]|한눈에 전후/.test(words)) throw Error('기호가 보여요: ' + words);
  });
  await t.check('한눈에 도식: 어둡게에서는 칸을 더 진하게 칠함', async () => {
    const dark = colorScheme => t.page.emulateMedia({ colorScheme });
    await dark('dark');
    try {
      await t.same(() => t.page.locator(GL).first().evaluate(e => getComputedStyle(e).getPropertyValue('--gl-a').trim()), '8%', '칸이 바탕에 묻혀 보이지 않아요');
    } finally { await dark('light'); }
  });
  await t.check('흐름 블록도 같은 도식으로 그려짐', async () => {
    await talk(t, '일이 어떻게 흘러가?', fence('flow', '받기: 글을 읽어요 -> 나누기 -> 하기'), '.gl-box >> text=글을 읽어요');
    await drew(3);
  });
}

/// 영상을 눌러 튼 뒤 닫는다.
async function play(t, where) {
  await t.press(where + ' .rt-vd');
  await t.sees(`${VIEW} iframe[src*="youtube-nocookie.com/embed/${TUBE}"]`);
  await t.outside(() => t.press(VIEW + ' button:text-is("유튜브에서 열기")'), new RegExp(TUBE));
  await t.keys('Escape');
  await t.gone(VIEW + ' iframe');
}

async function film(t) {
  await t.check('유튜브 주소는 첫 장면과 제목으로 보이고, 누르면 그 자리에서 틀고 유튜브에서도 열림', async () => {
    await talk(t, '산책 영상 하나 골라 줘', `이 영상이 좋아요.\n\n[느린 산책](https://youtu.be/${TUBE})`, '.rt-vd >> text=느린 산책');
    await loaded(t, SAY + ' .rt-vd', 1);
    await play(t, SAY);
  });
  await t.check('줄 하나가 통째로 링크면 카드로 보이고, 누르면 브라우저에 열림', async () => {
    await talk(t, '안내 어디서 봐?', '여기예요.\n\n[겨울 안내](https://guide.example/a)', '.rt-lk >> text=겨울 안내');
    await t.outside(() => t.press(SAY + ' .rt-lk'), /guide\.example\/a/);
  });
}

async function later(t) {
  const PAST = '#side-body';
  await t.check('다시 열어도 지난 대화에 카드가 그대로 있고, 거기서도 눌림', async () => {
    await t.reload();
    await t.press('#side-tabs [data-do="home-side"][data-k="talk"]');
    await t.sees(PAST + ' .rt-it >> text=별빛온실', 15);
    await t.sees(PAST + ' .rt-ch svg');
    await loaded(t, PAST + ' .rt-big', 2);
    await t.press(PAST + ' .rt-it:has-text("별빛온실")');
    await t.sees(VIEW + ' .rt-ab >> text=비가 와도 괜찮아요');
    await t.keys('Escape');
    await play(t, PAST);
    await t.outside(() => t.press(PAST + ' .rt-lk'), /guide\.example\/a/);
  });
}
