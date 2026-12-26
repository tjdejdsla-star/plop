// 좁은 창의 대화에서 답장 칸: 이번 요청의 권한과 작업 폴더, 사진 붙였다 빼기, 글쇠로 보내기. 고른 것은 이번 한 번만이어야 한다.
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { WIN } from '../hand.mjs';
import { answer } from './asks.mjs';
import { openTalk, SMALL } from '../narrow.mjs';
import { BLUE } from '../panel.mjs';

export const title = '좁은 창: 답장 칸';
export const size = SMALL;

const ROOM = '제주 여행', JOB = '제주 2박 3일 여행 일정 짜기';
const LEVEL = '#mn [data-act^="lvpick"]', FOLDER = '#mn [aria-label^="작업 폴더"]', BOX = '#mn textarea';
const label = (t, what) => t.attr(what, 'aria-label');
const NOTE = { name: '준비물.txt', mimeType: 'text/plain', buffer: Buffer.from('수영복, 모자') };
const PICTURE = { name: '바다.png', mimeType: 'image/png', buffer: Buffer.from(BLUE, 'base64') };

async function open(t, name = JOB) {
  await openTalk(t, name);
  await t.press(BOX);
}
/// 보내고, 그 말을 받은 AI 의 명령줄까지 준다.
async function say(t, text) {
  await t.write(BOX, text);
  await t.press('#mn [data-act="send"]');
  await t.heard(text);
  await t.until(async () => !(await t.threads()).some(l => l.phase === 'run'), '이어서 한 일이 끝나지 않아요', 30);
  return t.told('work').find(l => l.text.includes(text));
}

export async function run(t) {
  await t.start();
  mkdirSync(join(WIN ? t.plop.work : join(t.plop.box, 'home', 'Documents'), '여행 사진'), { recursive: true });
  t.acts([
    { when: /도구로 (살펴|고쳐)/, do: [{ ask: 'winget install --id Test.Map', why: '지도를 그리려고' }, { end: '요약: 지도 도구를 깔았어요.\n파일: 없음', refused: '요약: 깔지 않고 읽기만 했어요.\n파일: 없음' }] },
    { when: /(이어서|그대로|사진도) /, do: [{ end: '요약: 말한 대로 고쳤어요.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: ROOM });
  await t.give('제주 2박 3일 일정 짜 줘', { room: ROOM });
  await level(t);
  await folder(t);
  await picture(t);
  await paper(t);
  await typing(t);
}

async function level(t) {
  await t.check('답장의 이번 요청 권한: 다섯을 하나씩 고르면 단추의 이름이 바뀌고, Esc 하면 그대로 닫힘', async () => {
    await open(t);
    for (const name of ['Manual', 'Auto', 'Super', '읽기 전용', 'Basic']) {
      await t.press(LEVEL);
      await t.press(`#ctx button:has-text("${name}")`);
      if (name === 'Super') await t.press('#ctx button:has-text("이번 요청에 Super 사용")');   // 무엇이 열리는지 알리고 한 번 더 묻는다
      await t.same(async () => (await label(t, LEVEL)).split(', ')[1], name, '고른 권한이 아니에요');
    }
    await t.press(LEVEL);
    await t.keys('Escape');
    await t.gone('#ctx');
    await t.same(async () => (await label(t, LEVEL)).split(', ')[1], 'Basic', '닫기만 했는데 바뀌었어요');
  });
  await t.check('읽기 전용을 골라 보내면: 그 말에만 쓰이고, 다음 말은 다시 하던 권한으로 감', async () => {
    await open(t);
    await t.press(LEVEL);
    await t.press('#ctx button:has-text("읽기 전용")');
    await say(t, '지도 도구로 살펴봐 줘');
    await t.sees(/깔지 않고 읽기만 했어요/, 20);   // 묻지도 않고 막혔다
    await open(t);
    await t.same(async () => (await label(t, LEVEL)).split(', ')[1], 'Basic', '보낸 뒤에도 읽기 전용이 남아 있어요');
    await t.write(BOX, '이제 지도 도구로 고쳐 줘');
    await t.press('#mn [data-act="send"]');
    await t.until(async () => (await t.state()).asks.length === 1, '다음 말까지 읽기 전용이라 묻지 않아요', 30);
    await t.press('#mn ' + answer('거절'));
    await t.until(async () => !(await t.threads()).some(l => ['run', 'me'].includes(l.phase)), '거절한 뒤 끝나지 않아요', 30);
  });
}

async function folder(t) {
  await t.check('답장의 작업 폴더: 이름으로 찾아 고르면 그 폴더에서 하고, 자동 찾기로 되돌릴 수 있음', async () => {
    await open(t);
    await t.press(FOLDER);
    await t.sees('#fp-list');
    await t.write('.folder-picker input[type=search]', '여행 사진');
    await t.press('#fp-list [data-act="pick"]');
    await t.same(async () => /여행 사진/.test(await label(t, FOLDER)), true, '고른 폴더가 보이지 않아요');
    const heard = await say(t, '이어서 사진 이름을 정리해 줘');
    if (!(heard.told + heard.text).includes('여행 사진')) throw Error('AI 가 폴더를 받지 못했어요');
  });
}

async function picture(t) {
  const add = async () => {
    await t.press('#mn [data-act="attachment"]');
    const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press('.media-menu button >> text=사진')]);
    await chooser.setFiles(PICTURE);
    await t.sees(t.page.getByRole('button', { name: '바다.png 빼기' }));
  };
  await t.check('답장에 사진 붙이기: 누르면 크게 보이고, 빼면 사라지고, 다시 붙여 보내면 AI 가 받음', async () => {
    await open(t);
    await add();
    await t.press(t.page.getByRole('button', { name: /첨부 확인, 바다/ }));
    await t.sees('.attachment-review img');
    for (const [name, then] of [['사진 확대', '사진 축소'], ['사진 축소', '사진 확대']]) {
      await t.press(t.page.getByRole('button', { name, exact: true }));
      await t.sees(t.page.getByRole('button', { name: then, exact: true }));
    }
    await t.keys('Escape');
    await t.press(t.page.getByRole('button', { name: '바다.png 빼기' }));
    await t.gone(t.page.getByRole('button', { name: '바다.png 빼기' }));
    await add();
    const heard = await say(t, '사진도 넣어 줘');
    if (!heard.text.includes('[첨부]')) throw Error('AI 가 사진을 받지 못했어요');
  });
}

async function paper(t) {
  await t.check('답장에 파일 붙이기: 붙인 파일이 보이고, 빼면 사라지고, 다시 붙여 보내면 AI 가 말과 함께 받음', async () => {
    const add = async () => {
      await t.press('#mn [data-act="attachment"]');
      const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press('.media-menu button >> text=파일')]);
      await chooser.setFiles(NOTE);
    };
    await open(t);
    await add();
    await t.press('.picked .remove-picked');
    await t.gone('.picked');
    await add();
    await t.press('.picked .inspect');
    await t.press('.attachment-review .review-close');
    await t.sees('.picked >> text=준비물');
    const heard = await say(t, '이어서 준비물도 넣어 줘');
    if (!heard.text.includes('[첨부]')) throw Error('AI 가 파일을 받지 못했어요');
  });
}

async function typing(t) {
  await t.check('답장의 글쇠: Shift+Enter 는 줄을 바꾸고 Enter 는 보냄', async () => {
    await open(t);
    await t.write(BOX, '그대로 두되');
    await t.keys('Shift+Enter');
    await t.page.keyboard.type('마지막 줄만 줄여 줘');
    await t.same(() => t.find(BOX).inputValue(), '그대로 두되\n마지막 줄만 줄여 줘', '줄이 바뀌지 않아요');
    await t.keys('Enter');
    await t.heard('마지막 줄만 줄여 줘');
    await t.same(() => t.find(BOX).inputValue(), '', '보낸 뒤에도 글이 남아 있어요');
  });
}
