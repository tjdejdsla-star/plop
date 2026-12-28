// 변경: 맡긴 일이 고친 것을 파일마다 보고, 확인 표시를 하고, 줄을 짚어 더 부탁하고, 되돌린다.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { does } from '../hand.mjs';
import { BLUE, chosen, ground, open, RED, repo, settled, view } from '../panel.mjs';

export const title = '바뀐 것 보기';
const ROOM = '가게 일', OUT = '#output ', RESULT = '#messages .rc ', FOOT = '#inspect-footer ';
const png = base64 => Buffer.from(base64, 'base64');
/// 고치기 전의 가게 홈페이지
const SHOP = {
  '안내.md': '# 가게 안내\n\n여는 때: 아침 9시\n닫는 때: 저녁 6시\n',
  '메뉴/커피.txt': '아메리카노 3000\n라테 4000\n',
  '지울 글.txt': '오래된 소식\n',
  '로고.png': png(RED),
};
const LONG = Array.from({ length: 14000 }, (_, i) => `${i + 1}번째 손님 이름과 주문한 것`).join('\n') + '\n';

export async function run(t) {
  await t.start({ config: { ram_gate: false } });
  const code = (name, steps) => ({ when: name, plan: { title: name, body: name, need: 'code' }, do: [...steps, { end: `요약: ${name} 다 했어요.\n파일: 없음` }] });
  t.acts([
    { when: '아침 8시가 아니라 7시', do: [{ end: '요약: 7시로 고쳤어요.\n파일: 없음' }] },
    code('가게 안내 고치기', [
      { write: '', at: '안내.md', text: SHOP['안내.md'].replace('9시', '8시') }, { write: '', at: '새 소식.md', text: '# 새 소식\n\n봄 메뉴가 나왔어요\n' },
      { remove: '지울 글.txt' }, { write: '', at: '로고.png', base64: BLUE }]),
    code('손님 자료 넣기', [{ write: '', at: '가나다.txt', text: '짧은 글\n' }, { write: '', at: '손님.txt', text: LONG }]),
    { when: '그냥 글', plan: { title: '그냥 글 쓰기' }, do: [{ write: '글.md', text: '# 글' }, { end: '요약: 썼어요.\n파일: {file}' }] },
  ]);
  await view(t, 'expert');
  const shop = repo(ground(t, '가게 홈페이지'), SHOP), folder = await chosen(t, shop);
  await t.post('/projects', { name: ROOM });
  const line = await t.give('가게 안내 고치기', { room: ROOM, folder });
  await look(t, line);
  await mark(t, line);
  await ask(t, line);
  await long(t, await t.give('손님 자료 넣기', { folder }));
  await none(t, await t.give('그냥 글 쓰기'));
  await undo(t, line, shop);
}

/// 파일마다의 줄에서 이름과, 몇 줄이 바뀌었는지. 그 사이에는 무엇을 고쳤는지 AI 가 쓴 한 줄이 올 수 있다
const list = t => t.page.locator(OUT + does('change')).evaluateAll(l => l.map(b => [b.querySelector('b'), b.querySelector('small')].map(e => e?.textContent.replace(/\s+/g, ' ').trim()).join(' ')));
const pick = (t, name) => t.press(t.page.locator(OUT + does('change'), { hasText: name }));
const lines = (t, kind) => t.page.locator(OUT + `.diff .code-line${kind} code`).allInnerTexts();
const shown = t => t.text(OUT + '.change.chosen b');

async function look(t, line) {
  await t.check('변경 갈래: 고친 파일이 모두 나오고, 몇 줄이 바뀌었는지 보임', async () => {
    await open(t, line, 'changes');
    await t.press('#inspect-tabs ' + does('meta'));
    await t.sees('#layer >> text=작업 정보');
    await t.keys('Escape');
    await t.gone('#layer >> text=작업 정보');
    await t.same(() => t.count(OUT + does('change')), 4, '고친 파일의 수가 달라요');
    const rows = await list(t);
    for (const want of ['안내.md +1 −1', '새 소식.md +3 −0', '지울 글.txt +0 −1', '로고.png']) if (!rows.some(r => r.startsWith(want))) throw Error(`${want} 이 없어요: ${rows.join(' | ')}`);
    await t.sees('#inspect-tabs ' + does('inspect-tab', { tab: 'changes' }) + ' >> text=4');
  });
  await t.check('고친 파일: 지운 줄과 더한 줄이 줄 번호와 함께 보임', async () => {
    await open(t, line, 'changes');
    await pick(t, '안내.md');
    await t.same(() => shown(t), '안내.md', '다른 파일이 보여요');
    await t.same(async () => (await lines(t, '.remove')).join(), '-여는 때: 아침 9시', '지운 줄이 달라요');
    await t.same(async () => (await lines(t, '.add')).join(), '+여는 때: 아침 8시', '더한 줄이 달라요');
  });
  await t.check('새로 생긴 파일: 모든 줄이 더한 줄로 보임', async () => {
    await open(t, line, 'changes');
    await pick(t, '새 소식.md');
    await t.same(async () => (await lines(t, '.add')).join('|'), '+# 새 소식|+|+봄 메뉴가 나왔어요', '더한 줄이 달라요');
  });
  await t.check('지운 파일: 모든 줄이 지운 줄로 보임', async () => {
    await open(t, line, 'changes');
    await pick(t, '지울 글.txt');
    await t.same(async () => (await lines(t, '.remove')).join('|'), '-오래된 소식', '지운 줄이 달라요');
  });
  await t.check('바뀐 그림: 고치기 앞과 뒤의 그림이 나란히 보임', async () => {
    await open(t, line, 'changes');
    await pick(t, '로고.png');
    const color = i => { const c = document.createElement('canvas'), g = c.getContext('2d'); g.drawImage(i, 0, 0); return [...g.getImageData(5, 5, 1, 1).data].join(); };
    await t.until(() => t.page.locator(OUT + '.compare-images img').evaluateAll(l => l.length === 2 && l.every(i => i.complete && i.naturalWidth === 39)), '그림이 그려지지 않아요');
    const [a, b] = [await t.page.locator(OUT + '.compare-images img').nth(0).evaluate(color), await t.page.locator(OUT + '.compare-images img').nth(1).evaluate(color)];
    if (a === b) throw Error('앞과 뒤가 같은 그림이에요: ' + a);
  });
}

async function mark(t, line) {
  const button = OUT + does('checked'), sum = () => t.text(FOOT + 'span');
  await t.check('파일 확인: 누르면 확인한 수가 오르고, 다른 갈래에 다녀와도 남고, 다시 누르면 풀림', async () => {
    await open(t, line, 'changes');
    await pick(t, '안내.md');
    await t.same(sum, '확인한 파일 0 / 4', '셈이 달라요');
    await t.press(button);
    await t.same(sum, '확인한 파일 1 / 4', '셈이 오르지 않아요');
    await t.same(() => t.text(button), '확인함', '확인했다고 보이지 않아요');
    await open(t, line, 'preview');
    await open(t, line, 'changes');
    await t.same(sum, '확인한 파일 1 / 4', '확인한 것이 사라졌어요');
    if (!await t.count(button)) await pick(t, '안내.md');
    await t.press(button);
    await t.same(sum, '확인한 파일 0 / 4', '확인이 풀리지 않아요');
  });
  await t.check('파일을 다시 누르면 접히고, 다른 파일을 누르면 그것만 펼쳐짐', async () => {
    await pick(t, '안내.md');
    await t.gone(OUT + '.file-open');
    for (const name of ['새 소식.md', '안내.md']) {
      await pick(t, name);
      await t.same(() => shown(t), name, '다른 파일이 펼쳐져요');
      await t.same(() => t.count(OUT + '.file-open'), 1, '여럿이 펼쳐져요');
    }
  });
}

async function ask(t, line) {
  const box = OUT + '.line-note textarea', send = FOOT + does('notes-send'), kept = say => `${OUT}.line-note >> text=${say}`;
  const note = async (which, say) => { await t.press(OUT + which); await t.write(box, say); await t.press(OUT + does('note-keep')); await t.sees(kept(say)); };
  await t.check('줄에 메모: 그 줄 아래에 적는 칸이 나오고, 취소하면 걷히고, 남긴 것은 다시 열어도 있고 지울 수 있음', async () => {
    await open(t, line, 'changes');
    if (!await t.count(OUT + '.file-open')) await pick(t, '안내.md');
    await t.press(OUT + '.code-line.add');
    await t.press(OUT + does('note-off'));
    await t.gone(box);
    await note('.code-line.add', '아침 8시가 아니라 7시로 해 줘');
    await note('.code-line.remove', '지울 메모');
    await t.same(() => t.text(send), '메모 2개 보내기', '메모의 수가 달라요');
    await t.press(t.page.locator(OUT + '.line-note', { hasText: '지울 메모' }).locator(does('note-drop')));
    await t.gone(kept('지울 메모'));
    await t.reload();
    await open(t, line, 'changes');
    await t.sees(OUT + '.memos >> text=메모 1');
  });
  await t.check('메모 보내기: 짚은 파일과 줄, 적은 말이 함께 AI 에게 가고 단추가 걷힘', async () => {
    await t.press(send);
    await t.heard('안내.md', '여는 때: 아침 8시', '아침 8시가 아니라 7시로 해 줘');
    await t.gone(send);
    await settled(t, line);
  });
}

async function long(t, line) {
  await t.check('아주 많이 바뀐 일: 다 보이는 파일은 확인할 수 있고, 잘린 파일만 일부라고 알림', async () => {
    await open(t, line, 'changes');
    await pick(t, '손님.txt');
    await t.sees(OUT + '>> text=일부만 표시');
    if (await t.count(OUT + does('checked'))) throw Error('다 보이지 않는 파일을 확인했다고 할 수 있어요');
    await pick(t, '가나다.txt');
    await t.gone(OUT + '>> text=일부만 표시');
    await t.sees(OUT + does('checked'));
  });
}

async function none(t, line) {
  await t.check('고친 파일이 없는 일: 없다고 알리고, 파일 보기로 넘어갈 수 있음', async () => {
    await open(t, line, 'changes');
    await t.sees(OUT + '>> text=바뀐 파일이 없어요');
    await t.press(OUT + does('inspect-tab', { tab: 'files' }));
    await t.sees(OUT + '.file-bar');
  });
}

async function undo(t, line, shop) {
  await t.check('이 파일 되돌리기: 한 번 묻고, 되돌리면 그 파일만 고치기 전으로 돌아감', async () => {
    await open(t, line, 'changes');
    if (!await t.count(OUT + does('file-back'))) await pick(t, '안내.md');
    await t.press(OUT + does('file-back'));
    await t.press('#layer >> text=취소');
    if (!readFileSync(join(shop, '안내.md'), 'utf8').includes('8시')) throw Error('묻는 중에 되돌렸어요');
    await t.press(OUT + does('file-back'));
    await t.press('#layer ' + does('sure'));
    await t.until(() => readFileSync(join(shop, '안내.md'), 'utf8').includes('9시'), '그 파일이 돌아오지 않아요', 20);
    if (existsSync(join(shop, '지울 글.txt'))) throw Error('다른 파일까지 돌아왔어요');
  });
  await t.check('커밋 기록: 그 프로젝트의 커밋이 새것부터 나옴', async () => {
    await t.press(FOOT + does('commits'));
    await t.sees('.sheet .commit >> text=처음');
    await t.keys('Escape');
    await t.gone('.sheet');
  });
  await t.check('되돌리기: 결과 카드에서 누르면 원본 폴더의 파일이 고치기 전으로 돌아감', async () => {
    await open(t, line, 'changes');
    if (existsSync(join(shop, '지울 글.txt'))) throw Error('고친 것이 원본에 들어가 있지 않아요');
    await t.press(RESULT + '[data-rc^="act:"]:has-text("되돌리기")');
    await t.until(() => existsSync(join(shop, '지울 글.txt')) && readFileSync(join(shop, '안내.md'), 'utf8').includes('9시'), '원본이 돌아오지 않아요', 20);
    if (!readFileSync(join(shop, '로고.png')).equals(SHOP['로고.png'])) throw Error('그림이 돌아오지 않았어요');
  });
  await t.check('결과 카드의 바뀐 파일: 누르면 변경 갈래가 열림', async () => {
    await open(t, line);
    await t.press(RESULT + '[data-rc^=changes]');
    await t.sees(OUT + does('change'));
  });
  await t.check('다시 합치기: 누르면 고친 것이 원본 폴더에 다시 들어가고, 그 앞에 따로 되돌린 파일은 그대로임', async () => {
    await t.press(RESULT + '[data-rc^="act:"]:has-text("다시 합치기")');
    await t.until(() => !existsSync(join(shop, '지울 글.txt')), '다시 들어가지 않아요', 20);
    if (!readFileSync(join(shop, '안내.md'), 'utf8').includes('9시')) throw Error('따로 되돌려 둔 파일까지 바뀌었어요');
    await t.sees(RESULT + '[data-rc^="act:"]:has-text("되돌리기")');
  });
}
