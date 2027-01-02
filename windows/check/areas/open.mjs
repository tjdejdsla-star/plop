// 알림이 가리키는 자리: 알림을 누르면 그 내용이 바로 열린다. plop 이 켜져 있을 때와 꺼져 있을 때 모두.
import { nap } from '../hand.mjs';

export const title = '알림에서 열기';

const TENT = { kind: '글', topic: '캠핑', title: '비 오는 날 텐트 치기', url: 'https://example.com/tent', why: '주말 캠핑에 바로 쓸 수 있어요', apply: '비 올 때 챙길 것 적기' };
const SCRIPT = [
  { when: /설치/, plan: { title: '사진 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이려고' }, { end: '요약: 도구를 깔았어요.\n파일: 없음' }] },
  { when: /우유/, plan: { title: '우유 값 알아보기' }, do: [{ end: '요약: 우유는 삼천 원이에요.\n파일: 없음' }] },
  { when: '제안 찾기', talk: JSON.stringify({ items: [TENT] }) },
];
const WIDE = {
  thread: '#messages >> text=우유는 삼천 원', ask: '#decision >> text=프로그램을 설치해도 될까요?', found: '.dig-text >> text=' + TENT.title,
  cards: '#tool-list', projects: '#rail [data-do=history][aria-current]',
};

/// 켜져 있을 때 한 번, 꺼져 있다가 켜지며 한 번.
export async function lands(t, key, what, at, fine) {
  const hash = '#open=' + encodeURIComponent(key);
  await t.check(`${what} › 켜져 있을 때 누르면 그 자리가 열림`, async () => {
    const go = to => t.page.evaluate(h => { location.hash = h; }, to);
    await go('#open=plop');   // 앞의 알림이 열어 둔 것을 보고 됐다고 하지 않게 첫 화면에서 누른다
    await t.gone(at + ' >> visible=true');
    await go(hash);
    await t.sees(at, 12);
  }, { fine });
  await t.check(`${what} › 꺼져 있을 때 누르면 켜지며 그 자리가 열림`, async () => {
    await t.page.evaluate(h => history.replaceState(null, '', h), hash);
    await t.reload();
    await t.sees(at, 20);
    await nap(700);   // 열린 뒤에 첫 화면이 덮지 않는지
    await t.sees(at, 1);
  }, { fine });
}

export async function every(t, screen) {
  await t.start({ config: { suggest: { on: true, tell: true, at: '23:59' } } });
  t.acts(SCRIPT);
  const milk = await t.give('우유 값 알아봐 줘');
  const tool = await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
  const news = (await t.post('/agent/send', { agent: 'diary', label: '일기 봇', text: '서버를 다시 켰어요\n3분 동안 멈췄고 지금은 괜찮아요.\n기록: https://example.com/log?a=1&b=2', kind: 'info' })).id;
  const asks = (await t.post('/agent/send', { agent: 'diary', label: '일기 봇', text: '몇 시에 쓸까요?', kind: 'ask', options: ['9시', '10시'], nid: 'd1' })).id;
  await t.post('/suggest/run');
  const found = await t.until(async () => (await t.get('/dig')).found[0], '자료를 찾지 못했어요', 30);
  const told = await t.until(async () => (await t.state()).msgs.find(m => m.to === 'memo'), '찾았다는 알림이 메모를 가리키지 않아요');

  await lands(t, 'msg:' + told.id, '메모를 찾아왔다는 알림', screen.found);
  await lands(t, 'memo:' + found.id, '자료 하나의 알림', screen.found);
  await lands(t, 'thread:' + milk.id, '스레드의 알림', screen.thread);
  await lands(t, 'job:' + milk.end.job, '끝난 일의 알림', screen.thread);
  await lands(t, tool.need.ref, '허용을 묻는 알림', screen.ask);
  await lands(t, 'msg:' + asks, '바깥 AI 가 묻는 알림', `${screen.cards} .tc[data-ref="msg:${asks}"]`);
  await lands(t, 'msg:' + news, '소식 알림', '.nt-text >> text=3분 동안 멈췄고');
  await t.check('소식 한 장: 주소만 눌러지고, 본 것으로 적힘', async () => {
    await t.same(() => t.attr('.nt-text a', 'href'), 'https://example.com/log?a=1&b=2', '주소가 달라요');
    await t.until(async () => !(await t.state()).msgs.find(m => m.id === news)?.unread, '본 것으로 적히지 않아요');
    await t.outside(() => t.press('.nt-text a'), /example\.com\/log\?a=1&b=2/);
    await t.shot('notice');
  });
  await lands(t, 'msg:999999', '지워진 알림', 'text=이 알림을 찾지 못했어요', /404 GET .msg.999999/);
  await lands(t, 'set:notify', '설정의 알림', '#wdS >> text=알림 종류');
  await lands(t, 'set:ai', '로그인이 풀렸다는 알림', '#wdS >> text=쓸 AI');
  await lands(t, 'projects', '밤사이 끝난 일의 알림', screen.projects);
}

export const run = t => every(t, WIDE);
