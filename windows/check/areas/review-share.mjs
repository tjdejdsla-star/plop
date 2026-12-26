// 결과를 링크로 보내기: 기간 고르기, 주소 복사, 보낸 링크에서 다시 복사하고 닫기. 중계는 이 컴퓨터에 세운 흉내다.
import { createServer } from 'node:http';
import { does } from '../hand.mjs';
import { open, view } from '../panel.mjs';

export const title = '링크로 보내기';
const MENU = '.sb-menu.on [role=menuitem]', LINKS = '#ctx [role=menuitem]', SETTINGS = '#wdS ';
/// 결과 카드의 … 에서 링크로 보내기를 눌러 기간을 고르는 데까지.
async function share(t, line) {
  await open(t, line);
  await t.press('#messages .rc [data-rc=more]');
  await t.press(t.page.locator(MENU, { hasText: '링크로 보내기' }));
  await t.sees(t.page.locator(MENU, { hasText: '하루' }));
}

/// 중계인 척하는 것. 받은 것을 heard 에 적고, down 이면 받지 않는다.
export async function relay() {
  const it = { heard: [], down: false };
  it.server = createServer(async (q, r) => {
    let body = '';
    for await (const part of q) body += part;
    it.heard.push({ path: q.url, body: body ? JSON.parse(body) : {} });
    const days = it.heard.at(-1).body.days;
    r.writeHead(it.down ? 503 : 200, { 'Content-Type': 'application/json' });
    r.end(JSON.stringify(it.down ? { ok: false, error: 'full' } : q.url.endsWith('/put') ? { ok: true, id: String(it.heard.length).padStart(22, 'a'), until: Date.now() + days * 86400e3 } : { ok: true }));
  });
  await new Promise(ok => it.server.listen(0, '127.0.0.1', ok));
  it.url = `http://127.0.0.1:${it.server.address().port}`;
  return it;
}

export async function run(t) {
  const far = await relay();
  try {
    await t.start({ config: { ram_gate: false, link: { relay: far.url } } });
    t.acts([{ when: '초대 글', plan: { title: '초대 글 쓰기' }, do: [{ write: '초대.md', text: '# 우리 집에 놀러 오세요' }, { end: '요약: 썼어요.\n파일: {file}' }] }]);
    await view(t, 'expert');
    const line = await t.give('초대 글 써 줘');
    await make(t, line, far);
    await sent(t, far);
  } finally { far.server.close(); }
  t.cannot('링크로 보낸 결과를 다른 사람의 기기에서 열기', '점검은 진짜 중계 서버에 올리지 않아서, 받은 사람의 화면은 볼 수 없어요');
}

const copied = t => t.page.evaluate(() => navigator.clipboard.readText());
const puts = far => far.heard.filter(h => h.path === '/v1/share/put');

async function make(t, line, far) {
  for (const [name, days] of [['하루', 1], ['7일', 7], ['30일', 30]]) {
    await t.check(`링크로 보내기 › ${name}: 그동안 열리는 주소가 만들어져 복사됨`, async () => {
      const had = puts(far).length;
      await share(t, line);
      await t.press(t.page.locator(MENU, { hasText: name }).first());
      await t.until(() => puts(far).length === had + 1, '중계에 올라가지 않아요', 20);
      if (puts(far).at(-1).body.days !== days) throw Error('기간이 달라요: ' + puts(far).at(-1).body.days);
      if (JSON.stringify(puts(far).at(-1).body).includes('놀러 오세요')) throw Error('결과가 잠기지 않은 채 올라가요');
      const url = new RegExp(`^${far.url}/s/${String(far.heard.length).padStart(22, 'a')}#\\S+$`);
      await t.until(async () => url.test(await copied(t)), '주소가 복사되지 않아요');
      await t.sees(/링크를 복사했어요/);
    });
  }
  await t.check('링크로 보내기 › Esc: 만들지 않고 닫힘', async () => {
    const had = puts(far).length;
    await share(t, line);
    await t.keys('Escape');
    await t.gone(MENU);
    if (puts(far).length !== had) throw Error('닫았는데 만들어졌어요');
  });
  await t.check('중계가 받지 않을 때: 복사했다고 하지 않고, 받지 않았다고 알림', async () => {
    far.down = true;
    try {
      await share(t, line);
      await t.press(t.page.locator(MENU, { hasText: '하루' }).first());
      await t.sees(/중계가 받지 않았어요/, 20);
    } finally { far.down = false; }
  }, { fine: /502|503/ });
}

/// 설정의 보낸 링크.
async function sent(t, far) {
  const row = SETTINGS + '[data-shid]';
  await t.check('설정 › 보낸 링크: 열려 있는 것이 모두 나오고, 다시 복사할 수 있음', async () => {
    await t.press('#rail ' + does('preferences'));
    await t.press('[data-act=gs][data-v=mac]');
    await t.press(SETTINGS + '[data-s3=more]');
    await t.press(SETTINGS + '[data-s3=shares]');
    await t.same(() => t.count(row), 3, '보낸 링크의 수가 달라요');
    await t.page.evaluate(() => navigator.clipboard.writeText('비움'));
    await t.press(SETTINGS + '[data-s3=shback]');
    await t.gone(row);
    await t.press(SETTINGS + '[data-s3=shares]');
    await t.press(row + ' [data-s3=shcopy]');
    await t.until(async () => (await copied(t)).startsWith(far.url + '/s/'), '주소가 복사되지 않아요');
  });
  await t.check('설정 › 보낸 링크 › 닫기: 중계에서도 닫히고 목록에서 빠짐', async () => {
    for (let left = 2; left >= 0; left--) {
      await t.press(row + ' [data-s3=shmenu]');
      await t.press(t.page.locator(LINKS, { hasText: '닫기' }));
      if (left) await t.same(() => t.count(row), left, '목록에서 빠지지 않아요');
      await t.until(() => far.heard.filter(h => h.path === '/v1/share/stop').length === 3 - left, '중계에 닫으라고 하지 않아요');
    }
    await t.until(async () => !(await t.get('/shares')).items.some(i => i.live), '아직 열려 있는 링크가 있어요');
  });
}
