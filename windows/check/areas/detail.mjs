// 스레드의 자세한 화면과 결과 화면: 과정, 작업 기록, 결과 파일, 이어서 말하기와 첨부, AI 바꿔 다시 하기.
import { readFileSync } from 'node:fs';
import { does } from '../hand.mjs';

export const title = '작업실: 자세한 화면과 결과 화면';

const ROOM = '제주 여행', JOB = '제주 2박 3일 여행 일정 짜기';
const NOTE = { name: '준비물.txt', mimeType: 'text/plain', buffer: Buffer.from('수영복, 모자') };
const text = words => new RegExp(words);
const named = (t, name) => t.page.getByRole('button', { name });
const back = t => t.press('#aux-bar ' + does('aux-close'));

/// 그 스레드의 … 메뉴에서 자세히 보기로 들어간다.
async function open(t, name) {
  if (await t.count('#shB')) await t.keys('Escape');
  if (await t.count('#aux-bar ' + does('aux-close'))) await back(t);
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(`#tree .leaf:has-text("${name}")`);
  await t.press('#chat ' + does('options'));
  await t.press(t.page.locator('.sb-menu.on [role=menuitem]').filter({ hasText: '자세히 보기' }));
  await t.sees(`#aux-bar >> text=${name}`);
}
/// 과정이 접힌 채로 시작한다. 펴 둔 것은 plop 이 기억한다.
async function folded(t) {
  await open(t, JOB);
  if (await t.count(named(t, '과정 접기'))) await t.press(named(t, '과정 접기'));
}
async function result(t) {
  await open(t, JOB);
  await t.press(named(t, '결과 화면 열기'));
  await t.sees(text('아이와 걷기 좋은 곳만 골라'));
}

export async function run(t) {
  await t.start();
  t.acts([
    { when: /준비물/, do: [{ end: '요약: 준비물을 일정에 더했어요.\n파일: 없음' }] },
    { when: /더 천천히/, do: [{ end: '요약: 하루 두 곳으로 줄였어요.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: ROOM });
  const { steps: [{ job }] } = await t.give('제주 2박 3일 일정 짜 줘', { room: ROOM });
  await course(t);
  await files(t);
  await telling(t);
  await again(t, job);
}

async function course(t) {
  await t.check('자세한 화면 › 과정 보기: 단계마다 한 일이 나오고, 걸음을 누르면 그때 한 말이 펼쳐지고, 접힘', async () => {
    await folded(t);
    await t.press(named(t, /과정 보기/));
    await t.press(named(t, /^자료 읽기/));
    await t.sees(text('가족이 함께 가기 좋은 곳을 고르고 있어요'));
    await t.press(named(t, /^자료 읽기/));
    await t.gone(text('가족이 함께 가기 좋은 곳을 고르고 있어요'));
    await t.press(named(t, '과정 접기'));
    await t.gone(named(t, /^자료 읽기/));
  });
  await t.check('자세한 화면 › 일 이름을 눌러도 과정이 펼쳐지고 접힘', async () => {
    await folded(t);
    await t.press(named(t, JOB + ' 과정 펼치기'));
    await t.sees(named(t, /^만들기/));
    await t.press(named(t, JOB + ' 과정 펼치기'));
    await t.gone(named(t, /^만들기/));
  });
  await t.check('자세한 화면 › 작업 기록 전체 보기: 줄인 글이 아니라 끝까지 보임', async () => {
    await folded(t);
    await t.press(named(t, /과정 보기/));
    await t.press(named(t, '작업 기록 전체 보기'));
    await t.sees(text('섭지코지를 실내 전시로 바꿔요'));
  });
}

async function files(t) {
  await t.check('자세한 화면 › 결과 파일: 누르면 옆에 열리고, 저장하면 그 파일이 받아지고, 닫기와 Esc, 돌아가기로 닫힘', async () => {
    await open(t, JOB);
    const file = named(t, /제주-여행-일정\.md/), shut = t.page.getByRole('button', { name: '닫기', exact: true });
    await t.press(file);
    await t.sees(shut);
    const got = await t.download(() => t.press(t.page.getByRole('button', { name: '저장', exact: true })));
    if (!readFileSync(got, 'utf8').includes('섭지코지')) throw Error('받은 파일이 결과와 달라요: ' + got);
    await t.press(shut);
    await t.gone(shut);
    await t.press(file);
    await t.sees(shut);
    await t.keys('Escape');
    await t.gone(shut);
    await t.sees(`#aux-bar >> text=${JOB}`);
    await t.press(file);
    await t.sees(shut);
    await back(t);
    await t.gone(shut);
  });
}

async function telling(t) {
  const say = async text => {
    await t.write('#mn textarea', text);
    await t.press('#mn [data-act="send"]');
  };
  await t.check('결과 화면 › 이 결과에 이어서 말하기: AI 가 그 말을 받고, 새 결과가 그 스레드에 이어짐', async () => {
    await result(t);
    await say('더 천천히 다니게 줄여 줘');
    await t.heard('더 천천히');
    await open(t, JOB);
    await t.sees(text('하루 두 곳으로 줄였어요'), 30);
  });
  await t.check('자세한 화면 › 답장에 파일 붙이기: 붙인 파일이 보이고, 보내면 AI 가 말과 함께 받음', async () => {
    await open(t, JOB);
    await t.press('#mn [data-act="attachment"]');
    const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press('.media-menu button >> text=파일')]);
    await chooser.setFiles(NOTE);
    await t.press('.picked .remove-picked');
    await t.gone('.picked');
    await t.press('#mn [data-act="attachment"]');
    const [more] = await Promise.all([t.page.waitForEvent('filechooser'), t.press('.media-menu button >> text=파일')]);
    await more.setFiles(NOTE);
    await t.press('.picked .inspect');
    await t.press('.attachment-review .review-close');
    await t.sees('.picked >> text=준비물');
    await say('준비물도 넣어 줘');
    await t.heard('준비물도 넣어 줘', '[첨부]');
    await t.sees(text('준비물을 일정에 더했어요'), 30);
  });
}

async function again(t, job) {
  await t.check('AI 바꿔 다시 하기의 고르는 칸: AI, 모델, 노력을 하나씩 누르면 그것 하나만 켜짐', async () => {
    await result(t);
    await t.press(named(t, /AI 바꿔 다시 하기/));
    const line = head => t.page.locator('#shB .sh-cfg-hd').filter({ hasText: head }).locator('xpath=following-sibling::*[1]');
    const lit = async (head, name) => {
      await t.press(line(head).getByRole('button', { name, exact: true }));
      await t.same(async () => (await line(head).locator('.on').allInnerTexts()).join(), name, `${head} 에서 고른 것만 켜지지 않아요`);
    };
    for (const name of ['자동', 'Claude']) await lit('AI', name);
    for (const name of ['가장 깊게', '꼼꼼하게', '기본']) await lit('모델', name);
    for (const name of ['보통', '높음', '아주 높음', '최대', '자동']) await lit('노력 정도', name);
    await t.press('#shF >> text=닫기');
    await t.gone('#shB');
  });
  await t.check('AI 바꿔 다시 하기: 닫기로 나오면 그대로, 모델과 노력을 골라 다시 하면 그것으로 처음부터 다시 함', async () => {
    const row = named(t, /AI 바꿔 다시 하기/), runs = () => t.told('work').length, had = runs();
    await result(t);
    await t.press(row);
    await t.press('#shF >> text=닫기');
    await t.gone('#shB');
    await t.press(row);
    await t.press('#shB >> text=아주 가볍게');
    await t.gone('#shB >> text=낮음');   // 그 모델에는 노력이 없다
    await t.press('#shB >> text=빠르고 넉넉하게');
    await t.press('#shB >> text=낮음');
    await t.press('#shF >> text=이 설정으로 다시 하기');
    await t.until(() => runs() > had, '다시 하지 않아요', 30);
    const args = t.told('work').at(-1).args.join(' ');
    if (!/--model \S*sonnet/.test(args) || !/--effort low\b/.test(args)) throw Error('고른 것으로 하지 않아요: ' + args.slice(-200));
    await t.until(async () => (await t.get('/jobs/' + job)).job.status === 'done', '다시 한 일이 끝나지 않아요', 30);
  });
}
