// 검토 창: 위 줄의 단추(고르기, 다시 읽기, 고정, 스레드 열기), 닫기, 너비, 작업 정보, 세부 내용, 볼 것이 없을 때, 간단히 보기.
import { appendFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { does } from '../hand.mjs';
import { beside, drafts, open, reads, view } from '../panel.mjs';

export const title = '검토 창';
const BAR = '#inspect-bar ', TABS = '#inspect-tabs ', PLACE = '여행';
const SHOPPING = { write: '장보기.md', text: '# 장보기 목록\n\n- 우유\n- 달걀' };

export async function run(t) {
  await t.start();
  await nothing(t);
  t.acts([
    { when: /소금/, plan: { title: '장보기 목록에 소금 넣기' }, do: [{ ...SHOPPING, text: SHOPPING.text + '\n- 소금' }, { end: '요약: 소금을 넣었어요.\n파일: {file}' }] },
    { when: /장보기/, plan: { title: '장보기 목록 만들기' }, do: [SHOPPING, { end: '요약: 장보기 목록을 만들었어요.\n파일: {file}' }] },
  ]);
  const trip = await t.give('제주 2박 3일 가족 여행 일정 짜 줘', { room: PLACE });
  const list = await t.give('장보기 목록 만들어 줘', { room: PLACE });
  await simple(t, trip);
  await reading(t, trip);
  await bar(t, trip, list);
  await width(t, trip);
  await about(t, trip);
  await others(t, trip, list);
}

/// 아직 볼 것이 없을 때.
async function nothing(t) {
  await t.check('맡긴 일이 없을 때: 아직 결과가 없다고 알려 주고, 처음 쓰는 사람에게는 간단히 보기로 시작함', async () => {
    await t.post('/projects', { name: PLACE });
    await t.reload();
    await t.press('#rail ' + does('main'));
    await t.gone('#inspect');
    await beside(t);
    await reads(t, '/아직 결과가 없어요/');
    await t.same(() => t.page.evaluate(() => localStorage.getItem('plopView')), 'simple', '간단히 보기로 시작하지 않아요');
  });
}

/// 처음 쓰는 사람의 간단히 보기에서는 결과만 남는다.
async function simple(t, trip) {
  await t.check('간단히 보기: 검토 창은 부르기 전에는 접혀 있고, 열면 결과만 보이고, 닫기와 다시 열기가 됨', async () => {
    await t.press('#rail ' + does('main'));
    await t.press('#tree ' + does('thread', { id: trip.id }));
    await t.sees('#messages .rc-lead');
    await t.gone('#inspect');
    await beside(t);
    await reads(t, '/제주 2박 3일 가족 여행/');
    await t.gone('#inspect-tabs');
    await t.press(BAR + does('inspector'));
    await t.gone('#inspect');
    await t.press('.panels ' + does('inspector'));
    await reads(t, '/제주 2박 3일 가족 여행/');
  });
  await t.check('화면 구성에서 자세히를 고르면: 변경, 파일, 터미널 갈래가 나옴', async () => {
    await view(t, 'expert');
    for (const tab of ['changes', 'files', 'terminal']) await t.sees(TABS + does('inspect-tab', { tab }));
  });
}

async function reading(t, trip) {
  await t.check('스레드를 열면: 결과 글이 제목과 표로 그려져 보임', async () => {
    await open(t, trip);
    await reads(t, '/제주 2박 3일 가족 여행/');
    await t.sees('#output table >> text=성산 일출봉');
    if (/\*\*|\|---/.test(await t.text('#output'))) throw Error('마크다운 기호가 그대로 보여요');
  });
  await t.check('다시 불러오기: 그사이 바뀐 결과 파일을 새로 읽음', async () => {
    const file = readdirSync(drafts(t)).find(n => n.endsWith('제주-여행-일정.md'));
    appendFileSync(join(drafts(t), file), '\n\n## 비 올 때 갈 곳\n');
    await t.press(BAR + does('reload-panel'));
    await reads(t, '/비 올 때 갈 곳/');
  });
  await t.check('결과 파일 열기: 브라우저에서 그 파일이 열림', async () => {
    await t.outside(() => t.press('#inspect-footer a[title="결과 파일 열기"]'), /\/jobs\/\d+\/file/);
  });
  await t.check('결과를 불러오지 못했을 때: 다시 불러오기를 누르면 보임', async () => {
    const JOB = /\/jobs\/\d+\?desktop=1/;
    await t.page.route(JOB, r => r.fulfill({ status: 500, body: '{}' }));
    try {
      await t.reload();
      await open(t, trip);
      await t.sees('#output >> text=결과를 불러오지 못했어요');
    } finally {
      await t.page.unroute(JOB);
    }
    await t.press('#output ' + does('reload-panel'));
    await reads(t, '/제주 2박 3일 가족 여행/');
  }, { fine: /500/ });
}

/// 위 줄의 단추들.
async function bar(t, trip, list) {
  await t.check('이 결과 고정: 다른 스레드를 열어도 그 결과가 남음', async () => {
    await open(t, trip);
    await t.press(BAR + does('pin'));
    await t.sees(/이 결과를 계속 띄워 둬요/);
    await t.press('#tree ' + does('thread', { id: list.id }));
    await t.sees('#messages h1 >> text=장보기 목록');
    await reads(t, '/제주 2박 3일 가족 여행/');
    await t.sees(BAR + '.select >> text=제주 2박 3일');
  });
  await t.check('고정해 둔 결과의 스레드 열기: 그 대화로 감', async () => {
    await t.press(BAR + does('thread'));
    await t.sees('#messages h1 >> text=제주');
  });
  await t.check('고정 해제: 다른 스레드로 가면 창이 접히고, 다시 열면 그 스레드의 결과가 보임', async () => {
    await t.press(BAR + does('pin'));
    await t.sees(/고정을 풀었어요/);
    await t.press('#tree ' + does('thread', { id: list.id }));
    await t.gone('#inspect');
    await beside(t);
    await reads(t, '/장보기 목록/');
    await t.gone('#output >> text=/제주 2박 3일 가족 여행/');
  });
  await t.check('검토 창 닫기: x 로 닫히고, 화면을 다시 열어도 닫혀 있고, 위의 단추로 다시 열림', async () => {
    await open(t, list);
    await t.press(TABS + does('inspector'));
    await t.gone('#inspect');
    await t.reload();
    await t.press('#rail ' + does('main'));
    await t.sees('#messages h1');
    await t.gone('#inspect');
    await t.press('.panels ' + does('inspector'));
    await reads(t, '/장보기 목록/');
  });
  await t.check('Ctrl+\\ : 검토 창이 접히고 다시 펼쳐짐', async () => {
    await open(t, list);
    await t.press('#messages .rc-lead');
    await t.keys('Control+\\');
    await t.gone('#inspect');
    await t.keys('Control+\\');
    await reads(t, '/장보기 목록/');
  });
}

async function width(t, trip) {
  const wide = async () => (await t.find('#inspect').boundingBox()).width;
  await t.size(1500, 900);   // 처음 창은 대화의 가장 좁은 너비에 닿아 있어 더 넓힐 자리가 없다
  await t.check('검토 창 너비: 경계를 끌면 넓어지고, 화면을 다시 열어도 그대로이고, 두 번 누르면 처음 너비로', async () => {
    await open(t, trip);
    const was = await wide();
    await t.drag('#east', [-90, 0]);
    await t.until(async () => (await wide()) > was + 50, '넓어지지 않아요');
    const now = await wide();
    await t.reload();
    await open(t, trip);
    await t.same(wide, now, '너비가 바뀌었어요');
    await t.find('#east').dblclick();
    await t.same(wide, was, '처음 너비로 돌아가지 않아요');
  });
  await t.check('검토 창 너비: 자판의 왼쪽 화살표로 넓어지고, 오른쪽 화살표로 돌아옴', async () => {
    await t.find('#east').focus();
    const was = await wide();
    await t.keys('ArrowLeft', 'ArrowLeft');
    await t.until(async () => (await wide()) > was + 20, '넓어지지 않아요');
    await t.keys('ArrowRight', 'ArrowRight');
    await t.same(wide, was, '오른쪽 화살표로 돌아오지 않아요');
  });
  await t.size(t.plop.width, t.plop.height);
}

/// 작업 정보와 세부 내용.
async function about(t, trip) {
  await t.check('작업 정보: 좁은 창에서는 덧창으로 뜨고, 같은 프로젝트의 스레드를 누르면 그 결과를 보임', async () => {
    await open(t, trip);
    await t.press(TABS + does('meta'));
    await t.sees('.sheet >> text=에이전트');
    await t.sees('.sheet >> text=Claude');
    await t.press('.sheet .related');
    await t.gone('.sheet');
    await reads(t, '/장보기 목록/');
  });
  await t.check('작업 정보: 넓은 창에서는 결과 옆에 붙고, 누를 때마다 들어가고 나옴', async () => {
    await t.size(1800, 900);
    await open(t, trip);
    await t.sees('#meta >> text=에이전트');
    await t.press('#meta ' + does('look'));
    await reads(t, '/장보기 목록/');
    await t.press(TABS + does('meta'));
    await t.gone('#meta');
    await t.press(TABS + does('meta'));
    await t.sees('#meta');
    await t.size(t.plop.width, t.plop.height);
  });
  await t.check('세부 내용: 맡긴 말과 결과가 보이고, 검토 창에서 보기로 돌아옴', async () => {
    await open(t, trip);
    await t.press('#inspect-footer ' + does('details'));
    await t.sees('.sheet >> text=제주 2박 3일 가족 여행 일정 짜 줘');
    await t.sees('.sheet .answer >> text=사려니숲길');
    await t.gone('.sheet .answer >> text=/요약:|파일:/');   // plop 에게 적은 줄은 사람에게 보이지 않는다
    await t.press('.sheet ' + does('look'));
    await t.gone('.sheet');
    await reads(t, '/제주 2박 3일 가족 여행/');
  });
  await t.check('세부 내용의 결과와 다음 작업 보기: 결과 한 장이 열리고, 돌아가기로 돌아옴', async () => {
    await t.press('#inspect-footer ' + does('details'));
    await t.press('.sheet ' + does('full-result'));
    await t.sees('#aux-bar ' + does('aux-close'));
    await t.press('.dn-text .sh-said > button');
    await t.sees('.dn-text .sh-said .fold-b');
    await t.press(t.page.locator('button', { hasText: /^과정/ }).filter({ hasText: '토큰' }).first());
    await t.press(t.page.locator('button[title="AI 바꿔 다시 하기"]'));
    await t.sees('#layer .recast ' + does('recast-go'));
    await t.keys('Escape');
    await t.gone('#layer .recast');
    await t.press('#aux-bar ' + does('aux-close'));
    await reads(t, '/제주 2박 3일 가족 여행/');
  });
}

/// 결과가 바뀌거나 여럿일 때.
async function others(t, trip, list) {
  await t.check('이어서 고쳐 달라고 하면: 검토 창의 글이 고친 것으로 바뀜', async () => {
    await open(t, list);
    await reads(t, '/달걀/');
    await t.write('#entry', '소금도 넣어 줘');
    await t.keys('Enter');
    await reads(t, '/소금/', 30);
  });
  await t.check('검토할 결과 고르기: 같은 프로젝트의 다른 결과로 바꿔 봄', async () => {
    await open(t, list);
    await t.press('#tree ' + does('project', { p: PLACE }));
    await beside(t);
    for (const [line, words] of [[trip, '/성산 일출봉/'], [list, '/달걀/']]) {
      await t.press(BAR + does('pick-job'));
      await t.press('.sheet ' + does('look', { id: line.id }));
      await reads(t, words);
    }
  });
  await t.check('검토할 결과 고르기에서 만든 것: 만든 것 목록으로 감', async () => {
    await open(t, list);
    await t.press(BAR + does('pick-job'));
    await t.press('.sheet ' + does('made'));
    await t.sees('#tool-head >> text=만든 것');
  });
  await t.check('만든 것에서 이어서 부탁하기: 좁은 창에서는 그 스레드로 가고, 넓은 창에서는 대화가 옆에 열리고 닫힘', async () => {
    const made = async () => { await t.press('#rail ' + does('made')); await t.press('#tool-list ' + does('made-one')); };
    await made();
    await t.press(BAR + does('made-talk'));
    await t.sees('#entry');
    await t.size(1500, 900);
    await made();
    await t.press(BAR + does('made-talk'));
    await t.sees('#entry');
    await t.press(BAR + does('made-talk'));
    await t.gone('#entry');
    await t.size(t.plop.width, t.plop.height);
  });
}
