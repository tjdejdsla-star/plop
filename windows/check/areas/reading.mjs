// 인터넷에서 온 것을 미리 읽어 두기: 답에 띄우는 웹 사진, 던진 인스타그램·핀터레스트·유튜브 주소. 사이트들은 가짜 인터넷이 맡는다(web.mjs).
import { statSync } from 'node:fs';
import { Web } from '../web.mjs';
import { does } from '../hand.mjs';

export const title = '인터넷의 사진과 주소 읽기';
const SAY = '#home-say';
const THUMB = 'search1.daumcdn.net/argon/320x320_85_c/', card = n => `{ndid64:"${n}",url:"https://${THUMB}Panda-${n}",docurl:"https://zoo.example/${n}",thumbnail:"x"}`;
const COVER = 'scontent.cdninstagram.com/', PIN = 'i.pinimg.com/';
const post = { owner: { username: 'garden' }, display_url: `https://${COVER}1.jpg`, edge_media_to_caption: { edges: [{ node: { text: '봄 화분 고르기' } }] },
  edge_sidecar_to_children: { edges: [1, 2].map(n => ({ node: { display_url: `https://${COVER}${n}.jpg` } })) } };
const embed = `<script>x({"contextJSON":${JSON.stringify(JSON.stringify({ gql_data: { shortcode_media: post } }))},"b":1})</script>`;
const board = '<meta property="og:title" content="Pinterest 상의 겨울"><script id="__PWS_INITIAL_PROPS__" type="application/json">{"a":[{"url":"/me/winter/","name":"겨울 옷","pin_count":7,"owner":{"full_name":"모으는 이"}}]}</script>';
const feed = '<rss><item><title>스웨터</title><link>https://www.pinterest.com/pin/111/</link><description>&lt;img src="https://i.pinimg.com/236x/8e/ff/54/a.jpg"&gt;줄무늬</description></item></rss>';
const film = '<script>x={"shortDescription":"흙을 고르고 뿌리를 터는 차례를 보여 줍니다."}</script>';
const PAGES = {
  'search.daum.net/search': [1, 2, 3].map(card).join(','),
  'www.instagram.com/p/AbCdEfGh1/embed/captioned/': embed,
  'www.pinterest.com/me/winter/': board,
  'www.pinterest.com/me/winter.rss': ['application/rss+xml', feed],
  'www.youtube.com/watch': film,
  'www.youtube.com/oembed': ['application/json', '{"title":"화분 갈이","author_name":"정원"}'],
};

export async function run(t) {
  const web = new Web(t.plop.port + 9, PAGES, [THUMB, COVER, PIN]);
  await web.open();
  try {
    await t.start({ env: { PLOP_FAKE_WEB: String(web.port) } });
    await pictures(t, web);
    await addresses(t, web);
  } finally {
    web.close();
  }
}

/// 홈에서 한 말에 그 답이 올 때까지.
async function talk(t, said, answer) {
  await t.write('#entry', said);
  await t.keys('Enter');
  await t.until(async () => (await t.state()).talk.some(m => m.role !== 'me' && m.done && m.text.includes(answer)), '답이 오지 않아요', 20);
}

/// 사진에 딸린 두 가지: 내려받기와 출처.
async function around(t, where) {
  const got = await t.download(() => t.press(`${where} [aria-label$=".png 내려받기"]`));
  if (!got.endsWith('.png') || !statSync(got).size) throw Error('받은 것이 사진이 아니에요: ' + got);
  await t.outside(() => t.press(`${where} a:text-is("출처 1")`), /zoo\.example\/1/);
}

async function pictures(t, web) {
  await t.check('인터넷의 사진 보여 달라기: 받은 사진과 출처가 답에 함께 나오고, 사람이 말한 낱말만 검색함', async () => {
    t.acts([{ when: /레서판다/, talk: '찾아볼게요.\n[보여주기] 웹 사진: 레서판다 김민수 | 2' }]);
    await talk(t, '레서판다 사진 보여 줘', '레서판다 사진 2장이에요.');
    await t.sees(SAY, 40);
    await t.until(() => t.page.locator(SAY + ' img').evaluateAll(l => l.length === 2 && l.every(i => i.naturalWidth > 0)), '말풍선에 사진 두 장이 보이지 않아요', 15);
    const asked = web.asked.find(a => a.startsWith('search.daum.net'));
    if (!asked?.endsWith('q=레서판다')) throw Error('검색에 다른 낱말이 나갔어요: ' + asked);
  });
  await t.check('답의 사진: 내려받으면 그 사진이고, 출처를 누르면 그 사진이 있던 곳이 브라우저에 열림', () => around(t, SAY));
  await t.check('사진을 누르면 크게 보이고, 확대, 축소, 화면 맞춤, 저장, 닫기가 됨', async () => {
    const tool = name => t.press(`#pane .vw button:text-is("${name}")`), wide = async () => (await t.find('#pane .vw img').first().boundingBox()).width;
    await t.press(SAY + ' img');
    await t.until(() => t.page.locator('.vw img').evaluateAll(l => l.some(i => i.naturalWidth > 0)), '크게 보이지 않아요', 10);
    const first = await wide();
    await tool('확대');
    await tool('확대');
    const big = await t.until(async () => { const w = await wide(); return w > first * 1.9 && w; }, '커지지 않아요');
    await tool('축소');
    await t.until(async () => await wide() < big * 0.8, '작아지지 않아요');
    await tool('화면 맞춤');
    await t.until(async () => Math.abs(await wide() - first) < 1, '처음 크기로 돌아오지 않아요');
    const got = await t.download(() => tool('저장'));
    if (!statSync(got).size) throw Error('저장한 것이 비어 있어요');
    await tool('닫기');
    await t.gone('.vw img');
    await t.press('#home-drop');
    await t.gone(SAY);
  });
  const side = k => '#side-tabs ' + does('home-side', { k });
  await t.check('지난 대화에도 그 사진이 남아 있고, 거기서도 내려받고 출처를 열고 크게 볼 수 있음', async () => {
    await t.press(side('talk'));
    await t.until(() => t.page.locator('#side-body img').evaluateAll(l => l.length === 2 && l.every(i => i.naturalWidth > 0)), '지난 대화에 사진이 없어요', 10);
    await around(t, '#side-body');
    await t.press('#side-body [aria-label$=" 크게 보기"]');
    await t.sees('.vw img');
    await t.keys('Escape');
    await t.gone('.vw img');
  });
  await t.check('새 말이 와도 앞 답의 사진과 굵은 글씨는 다시 그려지지 않음', async () => {
    t.acts([{ when: /이름/, talk: '**너구리판다**라고도 해요.' }, { when: /어디/, talk: '히말라야에 살아요.' }]);
    await talk(t, '다른 이름은 뭐야?', '너구리판다');
    await t.sees('#side-body b >> text=너구리판다', 10);
    const drawn = await t.page.locator('#side-body img, #side-body .answer b').elementHandles();
    await talk(t, '어디 살아?', '히말라야');
    await t.sees('#side-body >> text=히말라야에 살아요', 10);
    const kept = await Promise.all(drawn.map(el => el.evaluate(n => n.isConnected)));
    if (kept.join() !== 'true,true,true') throw Error('다시 그렸어요: ' + kept);
    await t.press(side('todo'));
  });
}

async function addresses(t, web) {
  const thrown = async (address, answer, ...wants) => {
    t.acts([{ when: /https/, talk: answer }]);
    await talk(t, address + ' 이거 봐 줘', answer);
    const heard = t.told('chat').findLast(l => l.text.endsWith(address + ' 이거 봐 줘')).text;
    for (const want of wants) if (!heard.includes(want)) throw Error(`AI 가 받은 말에 없어요: ${want}\n${heard.slice(0, 1500)}`);
  };
  await t.check('인스타그램 주소 던지기: 올린 이와 글, 받아 둔 그림이 AI 에게 감', () =>
    thrown('https://www.instagram.com/p/AbCdEfGh1/?igsh=x', '화분을 고르는 글이에요.', '올린 계정: @garden', '봄 화분 고르기', '받아 둔 그림 2장'));
  await t.check('핀터레스트 보드 던지기: 보드의 이름과 핀, 그림이 AI 에게 감', () =>
    thrown('https://www.pinterest.com/me/winter/', '겨울 옷을 모은 보드예요.', '핀터레스트 보드: 겨울 옷', '1. 스웨터 - 받아 둔 그림'));
  await t.check('유튜브 주소 던지기: 적어도 제목과 설명은 AI 에게 감', () =>
    thrown('https://youtu.be/abcdefghijk', '화분을 가는 영상이에요.', '화분 갈이', '흙을 고르고 뿌리를 터는'));
  await t.check('같은 인스타그램 주소를 다시 던지면 다시 받지 않고 읽어 둔 것을 씀', async () => {
    const before = web.asked.length;
    await thrown('https://www.instagram.com/p/AbCdEfGh1/', '아까 그 글이에요.', '봄 화분 고르기');
    if (web.asked.length !== before) throw Error('다시 받았어요: ' + web.asked.slice(before).join(' '));
  });
}
