// 자세히 보기에서만 나오는 것: 한 말을 고쳐서 다시 하기, 다른 앱에서 하던 대화, 고칠 자리와 여러 AI 에게 묻기, 프로젝트 규칙.
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { does, WIN } from '../hand.mjs';
import { chosen, ground, open, repo, view } from '../panel.mjs';

export const title = '작업실: 자세히 보기의 도구';
const ENTRY = '#entry', LAYER = '#layer ', BODY = '#dialog-body', CHIPS = '#attached ', ROOM = '꽃집';
const TALK = '5f0c1a52-7d1e-4a53-9b0e-1c2d3e4f5a6b';

export async function run(t) {
  await t.start();
  const said = (name, how = name) => ({ when: name, plan: { title: how }, do: [{ end: `요약: ${name} 다 했어요.\n파일: 없음` }] });
  t.acts([said('잎을 덜어'), said('잎을 더해'), said('노란 꽃으로'), said('빨간 꽃으로'), said('이어서 적어 줘'), said('꽃다발 그려', '꽃다발 그리기'), said('물 주는 때')]);
  await view(t, 'expert');
  await redo(t);
  await elsewhere(t);
  await extras(t);
  await rules(t);
}

const answered = (t, words) => t.sees(`#messages .rc >> text=${words} 다 했어요`, 30);
/// 내 말 위에 올려야 나오는 고쳐서 다시 하기를 누른다.
async function again(t, words) {
  const mine = t.page.locator('#messages .message.user', { hasText: words }).last();
  await mine.hover();
  await t.press(mine.locator(does('redo')));
}

async function redo(t) {
  const line = await t.give('꽃다발 그려 줘');
  await t.check('고쳐서 다시 하기 › 그만두기: 한 말이 칸에 들어왔다가, 쓰던 글로 돌아옴', async () => {
    await open(t, line);
    await t.write(ENTRY, '쓰던 글');
    await again(t, '꽃다발 그려 줘');
    await t.same(() => t.page.inputValue(ENTRY), '꽃다발 그려 줘', '한 말이 들어오지 않아요');
    await t.sees(CHIPS + '>> text=여기부터 다시 해요');
    await t.press(CHIPS + does('redo-off'));
    await t.same(() => t.page.inputValue(ENTRY), '쓰던 글', '쓰던 글이 사라졌어요');
  });
  await t.check('고쳐서 다시 하기: 그 자리부터 다시 하고, 앞의 결과는 보관한 스레드에 남음', async () => {
    await again(t, '꽃다발 그려 줘');
    await t.write(ENTRY, '빨간 꽃으로 해 줘');
    await t.keys('Enter');
    await answered(t, '빨간 꽃으로');
    await t.gone('#messages .message.user >> text=꽃다발 그려 줘');
    await t.sees('#messages >> text=/보관한 스레드 .되돌리기 전.에 있어요/');
    const kept = (await t.get('/threads/archived')).threads.find(l => l.title.startsWith('되돌리기 전'));
    if (!kept) throw Error('앞의 결과가 남은 스레드가 없어요');
  });
  await t.check('고쳐서 다시 하기 › 새 스레드에서: 있던 대화는 그대로 두고 새 스레드에서 함', async () => {
    await open(t, line);
    await again(t, '빨간 꽃으로');
    await t.press(CHIPS + does('redo-where'));
    await t.sees(CHIPS + '>> text=새 스레드에서 해 봐요');
    await t.write(ENTRY, '노란 꽃으로 해 줘');
    await t.keys('Enter');
    await answered(t, '노란 꽃으로');
    await open(t, line);
    await answered(t, '빨간 꽃으로');
  });
  await t.check('이어서 한 말을 고쳐서 다시 하면: 옮긴 차례가 한 줄로 남고, 누르면 보관한 스레드가 열림', async () => {
    await open(t, line);
    await t.write(ENTRY, '잎을 더해 줘');
    await t.keys('Enter');
    await answered(t, '잎을 더해');
    await again(t, '잎을 더해 줘');
    await t.write(ENTRY, '잎을 덜어 줘');
    await t.keys('Enter');
    await answered(t, '잎을 덜어');
    await t.same(() => t.count('#messages ' + does('moved')), 1, '옮긴 차례가 한 줄이 아니에요');
    await t.press('#messages ' + does('moved'));
    await t.sees('#wdS >> text=보관한 스레드');
    await t.sees('#wdS >> text=/되돌리기 전/');
    await t.press('.settings-rail [data-act=setback]');
    await t.gone('#wdS');
  });
}

async function elsewhere(t) {
  const home = WIN ? homedir() : join(t.plop.box, 'home'), folder = join(home, '.claude', 'projects', 'plop-check');
  const row = (type, content) => JSON.stringify({ type, cwd: t.plop.work, sessionId: TALK, entrypoint: 'cli', message: { content } });
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, TALK + '.jsonl'), [row('user', '온실 창문 여는 때를 정해 줘'), row('assistant', [{ type: 'text', text: '아침 열 시가 좋아요.' }]), row('user', '그럼 표로 만들어 줘')].join('\n') + '\n');
  await t.check('다른 앱에서 하던 대화: 찾기에 나오고, 마지막 몇 마디를 보고 이어 하면 새 스레드에서 답함', async () => {
    await t.press('#bar ' + does('search'));
    await t.page.keyboard.type('온실 창문');
    await t.press('#chats ' + does('chat'));
    await t.sees(BODY + ' >> text=아침 열 시가 좋아요');
    await t.write('#chat-say', '이어서 적어 줘');
    await t.press(LAYER + does('chat-go'));
    await answered(t, '이어서 적어 줘');
  });
}

async function extras(t) {
  const more = async name => { await t.press(does('attach')); await t.press(LAYER + does(name)); };
  await t.check('여러 AI에게 같이 묻기: 켜면 칸 위에 붙고, 빼기를 누르면 없어짐', async () => {
    await more('many');
    await t.sees(CHIPS + '>> text=여러 AI에게 같이 묻기');
    await t.press(CHIPS + does('many'));
    await t.gone(CHIPS + '>> text=여러 AI에게 같이 묻기');
  });
}

async function rules(t) {
  const folder = await chosen(t, repo(ground(t, ROOM), { '안내.md': '# 꽃집\n' }));
  await t.post('/projects', { name: ROOM });
  const line = await t.give('물 주는 때 적어 줘', { room: ROOM, folder });
  await t.check('고칠 자리: 원본에서 바로를 고르면 칸 위에 붙고, 빼기로 없어짐', async () => {
    await open(t, line);
    await t.press(does('work-folders'));
    await t.press(LAYER + does('site'));
    await t.press(LAYER + does('site-pick', { id: 'direct' }));
    await t.sees(CHIPS + '>> text=원본에서 바로');
    await t.press(CHIPS + does('site-pick'));
    await t.gone(CHIPS + '>> text=원본에서 바로');
  });
  await t.check('프로젝트 규칙: 적은 명령과 가지 이름과 PR 만들기가 저장되고, 다시 열면 그대로 있음', async () => {
    const enter = async () => { await t.press(`#tree ${does('project', { p: ROOM })}`, { button: 'right' }); await t.press(t.page.getByRole('menuitem', { name: '프로젝트 규칙' })); await t.sees('#rule-setup'); };
    await enter();
    await t.write('#rule-setup', 'npm ci');
    await t.write('#rule-shared', 'node_modules');
    await t.write('#rule-prefix', 'plop/');
    await t.press(does('rule-pr'));
    await t.press(LAYER + does('rules-save'));
    await t.gone('#rule-setup');
    const { rules: now } = await t.get(`/project/${encodeURIComponent(ROOM)}/rules`);
    if (now.setup[0] !== 'npm ci' || now.shared[0] !== 'node_modules' || now.branch_prefix !== 'plop/' || now.pr !== 'never') throw Error('저장한 것이 달라요: ' + JSON.stringify(now));
    await enter();
    await t.same(() => t.page.inputValue('#rule-prefix'), 'plop/', '저장한 것이 보이지 않아요');
    await t.keys('Escape');
  });
}
