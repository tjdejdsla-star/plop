// 파일: 맡긴 폴더를 둘러보고, 글에서 찾고, 줄을 짚어 부탁하고, 그 자리에서 고친다.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { does } from '../hand.mjs';
import { chosen, ground, heard, open, place, RED, settled, view } from '../panel.mjs';

export const title = '파일 보기와 고치기';
const OUT = '#output ', FOOT = '#inspect-footer ', NAME = OUT + '.file-bar b';
const LONG = Array.from({ length: 900 }, (_, i) => (i === 699 ? '여기에 숨은 말이 있어요' : `${i + 1}번째 줄`)).join('\n');
const FILES = {
  '안내.md': '# 가게 안내\n\n여는 때: 아침 9시\n',
  '고칠 글.txt': '첫 줄\r\n둘째 줄\r\n',
  '버릴 글.txt': '처음 글\n',
  '함께 고치는 글.txt': '처음 글\n',
  '긴 글.txt': LONG,
  '메뉴/커피.txt': '아메리카노 3000\n',
  '메뉴/차/녹차.txt': '녹차 5000\n',
  '로고.png': Buffer.from(RED, 'base64'),
  '.env': 'KEY=1\n',
};

export async function run(t) {
  await t.start({ config: { ram_gate: false } });
  t.acts([
    { when: '9시를 8시로', do: [{ end: '요약: 8시로 고쳤어요.\n파일: 없음' }] },
    { when: '가게 자료 살펴보기', plan: { title: '가게 자료 살펴보기' }, do: [{ end: '요약: 살펴봤어요.\n파일: 없음' }] },
  ]);
  await view(t, 'expert');
  const folder = place(ground(t, '가게 자료'), FILES);
  mkdirSync(join(folder, '빈 폴더'));
  const line = await t.give('가게 자료 살펴보기', { folder: await chosen(t, folder) });
  const show = async name => { await open(t, line, 'files'); if (name) { await row(t, name); await t.same(() => t.text(NAME), name, '다른 파일이 열려요'); } };
  await around(t, line, show);
  await words(t, line, show);
  await edit(t, folder, show);
}

const row = (t, name) => t.press(t.page.locator(OUT + '.file', { hasText: name }));
const names = t => t.page.locator(OUT + '.file span').allInnerTexts();

async function around(t, line, show) {
  await t.check('파일 갈래: 맡긴 폴더의 폴더와 파일이 나오고, 폴더에 들어갔다 나올 수 있음', async () => {
    await open(t, line, 'files');
    await t.sees(OUT + '.file >> text=안내.md');
    const all = await names(t);
    for (const n of ['메뉴', '빈 폴더', '안내.md', '로고.png']) if (!all.includes(n)) throw Error(`${n} 이 없어요: ${all}`);
    await row(t, '메뉴');
    await t.same(() => t.text(NAME), '메뉴', '폴더가 열리지 않아요');
    await row(t, '차');
    await t.sees(OUT + '.file >> text=녹차.txt');
    await t.press(OUT + '.file-bar ' + does('browse'));
    await t.same(() => t.text(NAME), '메뉴', '위 폴더로 나오지 않아요');
    await t.press(OUT + '.file-bar ' + does('browse'));
    await t.sees(OUT + '.file >> text=안내.md');
  });
  await t.check('빈 폴더: 비었다고 알림', async () => {
    await open(t, line, 'files');
    await row(t, '빈 폴더');
    await t.sees(OUT + '>> text=/^빈 폴더$/ >> nth=-1');
    await t.same(() => t.count(OUT + '.file'), 0, '없는 파일이 나와요');
  });
  await t.check('파일 열기: 글이 줄 번호와 함께 보이고, 목록으로 돌아올 수 있음', async () => {
    await show('안내.md');
    await t.same(() => t.text(OUT + '.source .code-line >> nth=2'), '3\n여는 때: 아침 9시', '글이 달라요');
    await t.press(FOOT + does('browse'));
    await t.sees(OUT + '.file >> text=안내.md');
  });
  await t.check('비밀 파일: 보호됨이라고 나오고 열리지 않음', async () => {
    await open(t, line, 'files');
    const secret = t.page.locator(OUT + '.file', { hasText: '.env' });
    await t.same(() => secret.innerText(), '.env\n보호됨', '보호되지 않아요');
    if (await secret.isEnabled()) throw Error('눌러서 열 수 있어요');
  });
  await t.check('글이 아닌 파일: 볼 수 없다고 알리고, 경로를 답장 칸에 넣을 수 있음', async () => {
    await show('로고.png');
    await t.sees(OUT + '>> text=글로 볼 수 없는 파일이에요');
    await t.press(OUT + does('add-path'));
    await t.same(async () => (await t.page.inputValue('#entry')).trim(), '로고.png', '경로가 적히지 않아요');
    await t.write('#entry', ' ');
    await t.keys('Backspace');
  });
}

async function words(t, line, show) {
  await t.check('줄에 수정 요청: 누른 줄이 답장 칸에 적히고, 보내면 AI 가 받음', async () => {
    await show('안내.md');
    await t.press(OUT + does('file-line', { n: 3 }));
    await t.same(() => t.page.inputValue('#entry'), '안내.md · 3행\n> 여는 때: 아침 9시\n', '누른 줄이 적히지 않아요');
    await t.page.keyboard.type('9시를 8시로 고쳐 줘');
    await t.keys('Enter');
    await heard(t, '안내.md · 3행', '9시를 8시로 고쳐 줘');
    await settled(t, line);
  });
  await t.check('파일 내용 검색: 찾은 줄을 누르면 그 파일의 그 줄이 보임', async () => {
    await open(t, line, 'files');
    await t.press(OUT + does('file-search'));
    await t.page.keyboard.type('숨은 말');
    await t.press('#hits ' + does('hit'));
    await t.same(() => t.text(NAME), '긴 글.txt', '파일이 열리지 않아요');
    await t.same(() => t.text(OUT + '.source .chosen'), '700\n여기에 숨은 말이 있어요', '그 줄이 골라지지 않아요');
    const at = await t.find(OUT + '.source .chosen').boundingBox(), box = await t.find('#output').boundingBox();
    if (at.y < box.y || at.y > box.y + box.height) throw Error('찾은 줄이 보이는 자리에 없어요');
  });
  await t.check('파일 내용 검색: 없는 말은 없다고 알리고, Esc 로 닫힘', async () => {
    await open(t, line, 'files');
    await t.press(OUT + does('file-search'));
    await t.page.keyboard.type('세상에없는말');
    await t.sees('#hits >> text=찾은 것이 없어요');
    await t.keys('Escape');
    await t.gone('#query');
  });
}

async function edit(t, folder, show) {
  const text = name => readFileSync(join(folder, name), 'utf8'), EDITOR = '.sheet .editor', save = '.sheet ' + does('save-file');
  const start = async name => { await show(name); await t.press(FOOT + does('file-edit')); await t.sees(EDITOR); };
  await t.check('편집하고 저장: 파일이 바뀌고, 고친 글이 바로 보이고, 줄 끝은 그대로', async () => {
    await start('고칠 글.txt');
    await t.write(EDITOR, '첫 줄\n고친 둘째 줄\n');
    await t.press(save);
    await t.sees(OUT + '>> text=고친 둘째 줄');
    if (text('고칠 글.txt') !== '첫 줄\r\n고친 둘째 줄\r\n') throw Error('적힌 글이 달라요: ' + JSON.stringify(text('고칠 글.txt')));
  });
  await t.check('편집하고 Ctrl+S: 저장됨', async () => {
    await start('고칠 글.txt');
    await t.write(EDITOR, '자판으로 저장한 글\n');
    await t.keys('Control+s');
    await t.sees(OUT + '>> text=자판으로 저장한 글');
    await t.same(async () => text('고칠 글.txt'), '자판으로 저장한 글\r\n', '파일이 바뀌지 않았어요');
  });
  await t.check('저장하지 않고 닫기: 적던 글이 남고, 초안 버리기를 두 번 누르면 원본으로 돌아감', async () => {
    await start('버릴 글.txt');
    await t.write(EDITOR, '쓰다 만 글');
    await t.keys('Escape');
    await t.gone(EDITOR);
    if (text('버릴 글.txt') !== FILES['버릴 글.txt']) throw Error('저장하지 않은 글이 파일에 적혔어요');
    await start('버릴 글.txt');
    await t.same(() => t.page.inputValue(EDITOR), '쓰다 만 글', '적던 글이 사라졌어요');
    await t.sees('.sheet >> text=저장하지 않은 내용');
    await t.press('.sheet ' + does('discard-edit'));
    await t.same(() => t.page.inputValue(EDITOR), '쓰다 만 글', '한 번 눌렀는데 버려졌어요');
    await t.press('.sheet ' + does('discard-edit'));
    await t.same(() => t.page.inputValue(EDITOR), FILES['버릴 글.txt'], '원본으로 돌아가지 않아요');
    await t.keys('Escape');
  });
  await t.check('고치는 사이 바깥에서 바뀐 파일: 덮어쓰지 않고 알리고, 적은 글은 남음', async () => {
    await start('함께 고치는 글.txt');
    await t.write(EDITOR, '내가 고친 글');
    writeFileSync(join(folder, '함께 고치는 글.txt'), '다른 프로그램이 고친 글\n');
    await t.press(save);
    await t.sees(/다른 곳에서 파일이 바뀌었어요/);
    if (text('함께 고치는 글.txt') !== '다른 프로그램이 고친 글\n') throw Error('바깥에서 고친 글을 덮어썼어요');
    await t.same(() => t.page.inputValue(EDITOR), '내가 고친 글', '적은 글이 사라졌어요');
    await t.keys('Escape');
    await start('함께 고치는 글.txt');
    await t.sees('.sheet >> text=다른 곳에서 파일이 바뀌었어요');
    if (await t.find(save).isEnabled()) throw Error('바뀐 파일 위에 저장할 수 있어요');
    await t.press('.sheet ' + does('discard-edit'));
    await t.press('.sheet ' + does('discard-edit'));
    await t.same(() => t.page.inputValue(EDITOR), '다른 프로그램이 고친 글\n', '새 글이 열리지 않아요');
    await t.keys('Escape');
  }, { fine: /409/ });
  await t.check('편집 창의 취소: 고치지 않고 닫힘', async () => {
    await start('안내.md');
    await t.press('.sheet ' + does('dismiss') + ' >> nth=-1');
    await t.gone(EDITOR);
    if (text('안내.md') !== FILES['안내.md']) throw Error('파일이 바뀌었어요');
  });
}
