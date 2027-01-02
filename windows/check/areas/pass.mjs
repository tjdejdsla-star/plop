// 결과가 권하는 일을 안 하고 넘어가기, 시안을 고르지 않고 넘어가기. 넓은 화면과 좁은 창에서.
import { does } from '../hand.mjs';
import { openTalk } from '../narrow.mjs';
import { BLUE, RED, settled } from '../panel.mjs';
import { HERE } from './asks.mjs';

export const title = '안 하고 넘어가기';

const RC = '#messages .rc', NARROW = '.th-log .rc', TOAST = '#toast';
const draw = (name, base64) => ({ write: name, at: `작업실/drafts/${name}.png`, base64 });
const phase = async (t, id) => (await t.threads()).find(l => l.id === id)?.phase;

async function open(t, name) {
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(`#tree .leaf:has-text("${name}")`);
  await t.same(() => t.text('#messages h1'), name, '그 스레드가 열리지 않아요');
}

export async function run(t) {
  await t.start();
  t.acts([
    { when: /더 진하게/, do: [{ end: '요약: 글씨를 진하게 했어요.\n파일: 없음\n다음: 액자에 넣기' }] },
    { when: /메뉴판/, plan: { title: '메뉴판 만들기' }, do: [{ end: '메뉴판을 만들었어요.\n\n요약: 메뉴판을 만들었어요.\n파일: 없음\n다음: 크게 인쇄하기 | 크게 인쇄해 줘\n다음: 영어로도 만들기 | 영어로도 만들어 줘' }] },
    { when: /링크/, plan: { title: '링크 찾기' }, do: [{ end: '찾았어요. https://example.com/a\n\n요약: 링크를 찾았어요.\n파일: 없음' }] },
    { when: /간판/, plan: { title: '간판 그리기' }, do: [draw('낮', RED), draw('밤', BLUE), { end: '간판을 두 가지로 그렸어요.\n\n시안: A | 낮 간판 | 밝아요 | 작업실/drafts/낮.png\n시안: B | 밤 간판 | 또렷해요 | 작업실/drafts/밤.png\n요약: 간판을 두 가지로 그렸어요.\n파일: 작업실/drafts/낮.png' }] },
  ]);
  const menu = await t.give('메뉴판 만들어 줘');
  await t.give('링크 찾아 줘');
  await results(t, menu);
  await drafts(t);
}

async function results(t, menu) {
  const pass = RC + ' [data-rc=pass]', next = RC + ' [data-rc^=next]';
  // 이어서 하는 일은 뒤의 넘어가기 시험을 위해 요청의 대상과 문구까지만 받아 본다.
  const follow = async (label, words) => {
    const job = menu.job || menu.end?.job || (await t.state()).done.find(d => d.title === '메뉴판 만들기').id;
    const path = '**/jobs/' + job + '/followup';
    let sent;
    const handle = route => {
      sent = route.request().postDataJSON();
      return route.fulfill({ json: { ok: true } });
    };
    await t.page.route(path, handle);
    try {
      await t.press(next + ':text-is("' + label + '")');
      await t.same(() => sent?.text, words, '이어 할 말이나 대상이 달라요');
    } finally { await t.page.unroute(path, handle); }
  };
  await t.check('권하는 일이 있는 결과: 왼쪽에 넘어가기, 오른쪽에 권하는 일이 있고, 볼 것만 있는 결과에는 넘어가기가 없음', async () => {
    await open(t, '링크 찾기');
    await t.sees(next);
    if (await t.count(pass)) throw Error('넘어갈 것이 없는데 넘어가기가 있어요');
    await open(t, '메뉴판 만들기');
    await t.same(() => t.find(RC + ' .tc-acts button').allInnerTexts().then(l => l.join('/')), '넘어가기/크게 인쇄하기', '단추가 달라요');
    await t.sees(RC + ' .tc-small >> text=영어로도 만들기');
    await follow('크게 인쇄하기', '크게 인쇄해 줘');
    await follow('영어로도 만들기', '영어로도 만들어 줘');
  });
  await t.check('넘어가기: 단추가 모두 사라지고, 되돌리기를 누르면 다시 나옴', async () => {
    await t.press(pass);
    await t.gone(next);
    await t.sees(TOAST + ' >> text=넘어갔어요');
    await t.press(TOAST + ' button');
    await t.sees(next);
  });
  await t.check('넘어간 결과: 다시 열어도 단추가 없고, 이어서 부탁해 새 결과가 나오면 새 단추가 나옴', async () => {
    await t.press(pass);
    await t.gone(next);
    await t.reload();
    await open(t, '메뉴판 만들기');
    await t.sees(RC + ' .rc-lead');
    if (await t.count(next)) throw Error('넘어간 일이 다시 나왔어요');
    await t.post(`/jobs/${menu.job || (await t.get('/state')).done.find(d => d.title === '메뉴판 만들기').id}/followup`, { text: '더 진하게 해 줘' });
    await t.sees(next + ':text-is("액자에 넣기")', 40);
    await settled(t, menu);
    await follow('액자에 넣기', '액자에 넣기');
  });
  await t.check('여러 결과 중 앞의 것을 고르면 결과 목록이 닫히고 그 결과로 감', async () => {
    const list = '.thread-results [data-line=history]';
    await t.press(list);
    const rows = '.thread-strip [data-line^="result:"]';
    await t.same(() => t.count(rows), 2, '두 결과가 함께 보이지 않아요');
    const key = await t.attr(rows, 'data-line');
    await t.press(rows);
    await t.gone(rows);
    await t.until(() => t.find(`#messages [data-card="${key}"]`).first().evaluate(el => {
      const pane = el.closest('#log').getBoundingClientRect(), r = el.getBoundingClientRect();
      return r.top < pane.bottom && r.bottom > pane.top;
    }), '앞 결과로 이동하지 않아요');
  });
}

async function drafts(t) {
  let id;
  await t.check('시안 고르기: 넘어가기를 누르면 카드와 내 차례가 함께 사라지고, 되돌리면 돌아옴', async () => {
    // 짧은 화면에서 위로 돌아가 이전 부탁을 읽을 수 있도록 실제 여러 줄을 둔다.
    const want = ['간판 시안 두 개 그려 줘', '가게 이름은 봄날이야.', '한낮과 밤을 각각 보여 줘.',
      '낮에는 밝은 바탕을 써 줘.', '빨간색 글자가 좋아.', '밤에는 파란 바탕을 써 줘.',
      '어두워도 글자가 잘 보이면 좋겠어.', '가게 이름은 크게 해 줘.', '두 개를 나란히 보고 고를게.'];
    id = (await t.give(want.join('\n'), { want: 'me' })).id;
    await open(t, '간판 그리기');
    await t.same(() => t.find(HERE + ' .tc-acts button').allInnerTexts().then(l => l.join('/')), '넘어가기/시안을 골라 주세요', '단추가 달라요');
    await t.sees(HERE + ' .tc-drafts [role=radio]');
    await t.sees(HERE + ' .tc-draft-actions .tc-main:disabled');
    await t.gone(HERE + ' .tc-drafts [aria-checked=true]');
    if (await t.count(HERE + ' [data-tc=look]')) throw Error('시안이 이미 있는데 시안 보기가 또 있어요');
    await t.press(HERE + ' [data-tc=close]');
    await t.gone(HERE + ' [data-tc=close]');
    await t.same(async () => await phase(t, id) === 'me', false, '내 차례가 그대로예요');
    await t.press(HERE + ' [data-tc=back]');
    await t.sees(HERE + ' [data-tc=close]');
    await t.same(() => phase(t, id), 'me', '내 차례로 돌아오지 않아요');
  });
  await t.check('넘어간 시안은 사진으로 다시 볼 수 있고 다시 고르기를 누르면 직접 고를 때까지 기다림', async () => {
    await t.press(HERE + ' [data-tc=close]');
    await t.gone(HERE + ' [data-tc=close]');
    const pic = '.rc [data-rc^="preview:"]';
    await t.sees(pic);
    await t.press(pic);
    await t.until(() => t.find('.vw.on img').evaluateAll(xs => xs.some(i => i.naturalWidth > 0)), '원본 사진이 보이지 않아요');
    await t.keys('Escape');
    await t.gone('.vw.on img');
    await t.press('.rc button[data-rc]:text-is("시안 다시 고르기")');
    await t.same(() => phase(t, id), 'me', '시안을 다시 고를 수 없어요');
    // 넘어간 뒤의 되돌리기(8초)가 남아 있어도 바로 연다.
    await t.sees('#messages .tc-drafts [data-tc="pick:0"]', 4);
    await t.gone('#messages .tc-drafts [aria-checked=true]');
  });
  await t.check('좁은 창에서도: 결과와 시안 모두 넘어가기가 왼쪽에 있고 누르면 사라짐', async () => {
    await t.size(480, 800);
    await openTalk(t, '메뉴판 만들기');
    await t.press(NARROW + ' [data-rc=pass]');
    await t.gone(NARROW + ' [data-rc^=next]');
    await openTalk(t, '간판 그리기');
    const list = '.thread-line .line-more[data-line=list]';
    const header = '.thread-line [data-line^="question:"].line-main';
    const pictures = '.th-bd .tc-drafts';
    const inSight = () => t.find(pictures).first().evaluate(el => {
      const frame = el.closest('.th-bd').getBoundingClientRect(), r = el.getBoundingClientRect();
      return r.bottom > frame.top && r.top < frame.bottom;
    });
    const atPicture = async () => {
      await t.until(inSight, '시안이 있는 자리로 돌아오지 않아요');
      await t.gone(list);
      await t.gone(header);
    };
    const atRequest = async () => {
      await t.find('.th-bd').first().evaluate(el => { el.scrollTop = 0; });
      await t.sees(header);
      await t.sees(list);
    };
    // 같은 시안이 이미 보이면 답장칸 위에 중복으로 나오지 않는다.
    await t.sees(pictures);
    await atPicture();
    await t.size(480, 420);
    await atRequest();
    await t.press(list);
    await t.sees('.thread-line .line-body [data-line^="question:"]');
    await t.press('.thread-line .line-body [data-line^="question:"]');
    await atPicture();
    await atRequest();
    await t.press(header);
    await atPicture();
    await t.size(480, 800);
    await t.same(() => t.find('.th-bd .tc-draft-actions .tc-acts button').allInnerTexts().then(l => l.join('/')),
      '넘어가기/시안을 골라 주세요', '시안의 왼쪽 단추가 달라요');
    await t.press('.tc [data-tc=close]');
    await t.gone('.tc [data-tc=close]');
    await t.same(async () => await phase(t, id) === 'me', false, '내 차례가 그대로예요');
  });
}
