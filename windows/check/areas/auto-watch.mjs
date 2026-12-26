// 지켜보기: 서버를 더하고, 꺼지면 묻고, 다시 켜지면 거두고, 빼고 되돌리기. 바뀌면 알려 달라고 한 페이지. 신호마다 묻기와 맡기기, 켜고 끄기.
import { createServer } from 'node:http';
import { does } from '../hand.mjs';
import { HERE, answer } from './asks.mjs';

export const title = '지켜보기';

const watch = t => t.get('/signals');
export const source = async (t, id) => (await watch(t)).sources.find(s => s.id === id);
export const rowOf = (t, words) => t.page.locator('#tool-list .item-row', { hasText: words });
const line = (t, words) => t.page.locator('#library .line', { hasText: words });

/// 켜고 끌 수 있는 작은 웹 서버
function site() {
  let server = null, port = 0;
  return {
    get port() { return port; },
    up: () => new Promise(ok => { server = createServer((q, r) => r.end('ok')).listen(port, '127.0.0.1', () => { port = server.address().port; ok(); }); }),
    down: () => new Promise(ok => { server?.closeAllConnections(); server ? server.close(ok) : ok(); server = null; }),
  };
}

export async function open(t, words) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  await t.press('#rail ' + does('auto'));
  await t.press(rowOf(t, words).locator(does('manage-auto')));
}

const FALLEN = { when: '서버.*꺼', plan: { title: '꺼진 서버 살피기' }, do: [{ end: '요약: 서버를 다시 켰어요.\n파일: 없음' }] };

export async function run(t) {
  const blog = site();
  await blog.up();
  await t.start({ env: { PLOP_SIGNALS: '1' }, config: { signals: { server: { every: 20 } } } });
  t.acts([FALLEN]);
  try {
    await sources(t);
    await adding(t, blog);
    await falling(t, blog);
    await removing(t, blog);
    await pages(t);
  } finally {
    await blog.down();
  }
}

export const flip = (t, name) => rowOf(t, name).locator(does('flip'));

async function sources(t) {
  const doing = async (id, name) => {
    const was = (await source(t, id)).do, other = was === 'ask' ? 'run' : 'ask';
    await t.press(does('au-do', { k: other }));
    await t.same(async () => (await source(t, id)).do, other, '생기면 할 일이 바뀌지 않았어요');
    await t.reload();
    await open(t, name);
    await t.same(() => t.attr(does('au-do', { k: other }), 'aria-pressed'), 'true', '다시 읽으니 돌아갔어요');
    await t.press(does('au-do', { k: was }));
    await t.same(async () => (await source(t, id)).do, was, '되돌아가지 않았어요');
  };
  await t.check('연결을 알아본 적이 없을 때 새 메일을 켜면: 그때 알아보기 시작함', async () => {
    await open(t, '새 메일이 오면');
    await t.press(flip(t, '새 메일이 오면'));
    await t.sees(/연결을 아직 알아보지 못했어요\. 잠시 뒤/);
    await t.until(async () => (await t.get('/connectors')).at, '알아보지 않아요', 20);
  }, { fine: /409 POST \/signals\/source/ });
  for (const [id, name] of [['mail', '새 메일이 오면'], ['calendar', '일정이 다가오면']]) {
    await t.check(`${name}: 연결하지 않았으면 켜도 까닭을 말하고 꺼진 채로, 생기면 할 일은 바뀜`, async () => {
      await open(t, name);
      await t.press(flip(t, name));
      await t.sees(/아직 연결되지 않았어요/);
      await t.same(() => t.attr(flip(t, name), 'aria-checked'), 'false', '켜지지 않았는데 켜진 것처럼 보여요');
      if ((await source(t, id)).on) throw Error('안 되는 것이 켜졌어요');
      await doing(id, name);
    }, { fine: /409 POST \/signals\/source/ });
  }
  await t.check('다른 앱이 알리면: 켜고 끄기와 먼저 묻기·바로 맡기기가 바뀌고, 다시 읽어도 그대로', async () => {
    const name = '다른 앱이 알리면', was = (await source(t, 'hook')).on;
    await open(t, name);
    for (const on of [!was, was]) {
      await t.press(flip(t, name));
      await t.same(async () => (await source(t, 'hook')).on, on, '켜고 끄기가 바뀌지 않았어요');
      await t.same(() => t.attr(flip(t, name), 'aria-checked'), String(on), '스위치가 그대로예요');
    }
    await doing('hook', name);
  });
}

async function adding(t, blog) {
  await t.check('홈에서 "… 꺼지면 알려 줘": 지켜볼 서버로 더해지고 자동화에 줄이 생김', async () => {
    await t.press('#rail ' + does('home'));
    await t.write('#entry', `http://127.0.0.1:${blog.port} 꺼지면 알려 줘`);
    await t.keys('Enter');
    await t.until(async () => (await watch(t)).servers.some(s => s.url.includes(blog.port)), '지켜볼 서버가 생기지 않았어요', 20);
    await open(t, /서버가 .*(멈추|꺼지|응답)/);
    await t.sees(line(t, `포트 ${blog.port}`));
  });
  await t.check('말로 더하기: 주소를 적으면 목록에 더해짐', async () => {
    await open(t, /서버가 .*(멈추|꺼지|응답)/);
    await t.write('#auto-ask', '가게 http://shop.example.com 멈추면 알려 줘');
    await t.press(does('au-ask'));
    await t.sees(line(t, 'shop.example.com'));
    await t.same(() => t.page.inputValue('#auto-ask'), '', '보낸 뒤에도 글이 남아 있어요');
  });
}

async function falling(t, blog) {
  // 진짜 인터넷에서는 없는 주소(shop.example.com)도 꺼진 서버로 묻는다. 여기서는 끄고 켜는 것만 본다
  const { label } = (await watch(t)).servers.find(s => s.url.includes(blog.port));
  const ask = t.page.locator('#tool-list button', { hasText: label + ' 서버 꺼짐' });
  const asks = async () => (await t.threads()).filter(l => /서버 꺼짐|꺼진 서버/.test(l.title));
  await t.check('서버가 꺼지면: 1분 안팎에 내 차례로 묻고, 그 줄에 꺼짐이 보임', async () => {
    await blog.down();
    await t.until(async () => (await watch(t)).servers.find(s => s.url.includes(blog.port))?.down, '꺼진 것을 모르고 있어요', 75);
    await t.until(async () => (await asks()).length > 0, '묻지 않았어요', 10);
    await open(t, /서버가 .*(멈추|꺼지|응답)/);
    await t.sees(line(t, label).filter({ hasText: '꺼짐' }));
    await t.press('#rail ' + does('inbox'));
    await t.sees(ask);
  }, { seconds: 100 });
  await t.check('서버가 다시 켜지면: 물음을 스스로 거둠', async () => {
    await blog.up();
    await t.until(async () => !(await watch(t)).servers.find(s => s.url.includes(blog.port))?.down, '다시 켜진 것을 모르고 있어요', 45);
    await t.gone(ask, 10);
  }, { seconds: 60 });
  await t.check('또 꺼지면: 새로 묻고, 그 스레드의 맡기기를 누르면 AI 가 맡아 끝까지 함', async () => {
    await blog.down();
    const [line] = await t.until(async () => { const l = (await asks()).filter(l => l.phase === 'me'); return l.length && l; }, '다시 묻지 않아요', 75);
    await t.press('#rail ' + does('main'));
    await t.press('#tree ' + does('thread', { id: line.id }));
    await t.press(`${HERE} ${answer('맡기기')}`);
    await t.phase(line.id, 'new');
    await t.heard('꺼');
    await blog.up();
  }, { seconds: 110 });
}

async function removing(t, blog) {
  await t.check('빼기: 목록에서 빠지고, 되돌리기를 누르면 다시 지켜봄', async () => {
    await open(t, /서버가 .*(멈추|꺼지|응답)/);
    const row = line(t, '가게').filter({ has: t.page.locator(does('au-unwatch')) });   // 그사이 꺼진 것이 지난 기록에도 이름을 남긴다
    const shop = async () => (await watch(t)).servers.some(s => s.url.includes('shop.example.com'));
    await t.press(row.locator(does('au-unwatch')));
    await t.sees(/뺐어요/);
    await t.gone(row);
    if (await shop()) throw Error('아직 지켜보고 있어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(row);
    if (!(await shop())) throw Error('다시 지켜보지 않아요');
  });
}

async function pages(t) {
  const page = t.page.locator('#library .line', { hasText: '동아리 신청' });
  const kept = async () => (await watch(t)).pages.map(p => [p.url, p.want]);
  const mine = [['https://school.example.com/apply', '신청 열리면 알려 줘']];
  await t.check('지켜보는 페이지: 있을 때만 줄이 보이고, 빼고 되돌릴 수 있음', async () => {
    await t.press('#rail ' + does('auto'));
    await t.gone(rowOf(t, '페이지가 바뀌면'));
    await t.post('/signals/page', { url: mine[0][0], title: '동아리 신청', want: '2시간마다 보고 ' + mine[0][1] });
    await t.reload();
    await open(t, '페이지가 바뀌면');
    await t.sees(page.filter({ hasText: mine[0][1] }));
    if (await t.count(does('au-do', { k: 'run' }))) throw Error('알리기만 하는데 맡기기를 고르게 해요');
    await t.press(page.locator(does('au-unpage')));
    await t.gone(page);
    await t.same(async () => (await kept()).length, 0, '아직 지켜보고 있어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(page);
    await t.same(async () => JSON.stringify(await kept()), JSON.stringify(mine), '다시 지켜보지 않아요');
  });
}
