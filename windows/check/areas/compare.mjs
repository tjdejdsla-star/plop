// 고르기 전에는 답이 나가지 않는다. 일반 답장과 각 시안의 덧붙일 말, 다시 만들기의 글은 서로 따로 둔다.
import { does } from '../hand.mjs';
import { goTab, openTalk, PANE } from '../narrow.mjs';
import { BLUE, RED } from '../panel.mjs';

export const title = '시안을 한곳에서 보고 고르기';
const tile = (n, scope = '#messages') => `${scope} .tc-drafts [data-tc="pick:${n - 1}"]`;
const edit = '.tc-editor', field = edit + ' textarea', done = edit + ' .tc-main';
const small = name => `.tc-draft-extras [data-tc=${name}]`;
async function marked(t, selector, expected) {
  const result = await t.find(selector + ' .tc-drafts [role=radio]').evaluateAll(els => els.map(el => {
    const edge = getComputedStyle(el, '::after');
    const shown = style => !['none', 'normal'].includes(style.content) && style.visibility === 'visible' &&
      style.display !== 'none' && Number(style.opacity) > 0;
    const sides = ['Top', 'Right', 'Bottom', 'Left'];
    const check = getComputedStyle(el.querySelector('b'), '::after');
    return {
      picked: el.getAttribute('aria-checked') === 'true',
      ring: shown(edge) && sides.every(side => edge[`border${side}Style`] === 'solid' &&
        parseFloat(edge[`border${side}Width`]) >= 2 && !/^rgba\(.*?, 0\)$/.test(edge[`border${side}Color`])),
      tick: shown(check) && check.content.includes('✓'),
    };
  }));
  if (result.length !== 3 || result.some((x, i) => x.picked !== (i + 1 === expected) || x.picked !== x.ring || x.picked !== x.tick))
    throw Error('선택한 시안 한 장에만 테두리와 체크가 함께 있어야 해요. ' + JSON.stringify(result));
}
// 세로 그림을 그대로 맞추면 양옆의 색이 필요하다. 편집기를 열어도 그 색과 설명판은 남는다.
async function edges(t) {
  const cells = t.find('#messages .tc-drafts .tc-opt');
  await t.same(() => cells.evaluateAll(list => list.filter(el =>
    el.classList.contains('has-strip') && el.querySelector('img')?.naturalWidth &&
    getComputedStyle(el.querySelector('.tc-pic')).backgroundImage.includes('data:image/')).length),
  3, '그림에 이어진 여백이나 제목 색이 사라졌어요');
  return cells.evaluateAll(list => list.map(el => [
    getComputedStyle(el.querySelector('.tc-pic')).backgroundImage,
    el.style.getPropertyValue('--picture-strip'), el.classList.contains('md-light')
  ]));
}
const expectText = (t, selector, value) => t.same(() => t.find(selector).first().inputValue(), value, '쓰던 글이 달라요');
const draw = (name, base64) => ({ write: name, at: `작업실/drafts/${name}.png`, base64 });
const menu = (word, title) => ({
  when: word, plan: { title }, do: [draw('아침', RED), draw('저녁', BLUE), draw('낮', RED),
    { end: '[보고]\n안내판을 세 가지로 그렸어요.\n\n조명이 어두운 복도에서는 저녁 안의 글씨가 더 잘 보여요.\n\n시안: A | 아침 | 밝게 보여요 | 작업실/drafts/아침.png\n시안: B | 저녁 | 밤에도 또렷해요 | 작업실/drafts/저녁.png\n시안: C | 낮 | 여백을 넓혔어요 | 작업실/drafts/낮.png\n요약: 안내판을 세 가지로 그렸어요.\n파일: 작업실/drafts/아침.png' }],
});
export async function run(t) {
  await t.start();
  t.acts([
    { when: '여행', plan: { title: '여행 준비' }, do: [{ end: '여행 계획이에요.\n요약: 여행 계획이에요.\n파일: 없음' }] },
    menu('간판', '간판 그리기'), menu('포스터', '포스터 그리기'),
  ]);
  const requests = [];
  await t.page.route('**/jobs/*/pick', async route => {
    requests.push(route.request().postDataJSON());
    // 첫 답은 실패시켜서 쓴 글과 고른 번호가 남는지도 본다.
    if (requests.length === 1) return route.fulfill({ json: { ok: false, say: '다시 보내 주세요' } });
    return route.continue();
  });
  const plan = await t.give('여행 준비해 줘');
  const line = await t.give('간판 세 개 그려 줘', { want: 'me' });
  let firstEdges;
  await t.check('내 차례를 열어도 원래 대화가 남고, 목록에서 제목을 눌러야 시안이 나옴', async () => {
    await t.press('#rail ' + does('main'));
    await t.press('#tree ' + does('thread', { id: plan.id }));
    await t.sees('#messages h1:text-is("여행 준비")');
    await t.press('#rail ' + does('inbox'));
    const row = '#tool-list ' + does('thread', { id: line.id });
    await t.sees(row + ':has-text("시안 3개 중 고르기")');
    if (await t.count('#tool-list .tc-drafts')) throw Error('왼쪽에도 시안이 나와요');
    await t.sees('#messages h1:text-is("여행 준비")');
    await t.press(row);
    await t.sees(tile(3));
    await t.sees('#messages .tc-draft-actions button:text-is("넘어가기")');
    const details = '#messages [data-rc="draft-details"]';
    for (const value of ['true', 'false']) {
      await t.press(details);
      await t.same(() => t.attr(details, 'aria-expanded'), value, '시안 설명을 접고 펼 수 없어요');
    }
    const ys = await t.find('#messages .tc-drafts [role=radio]').evaluateAll(els => els.map(el => el.getBoundingClientRect().top));
    if (ys.length !== 3 || new Set(ys).size !== 1) throw Error('세 안이 나란히 있지 않아요');
    firstEdges = JSON.stringify(await edges(t));
    await marked(t, '#messages', 0);
    await t.sees('#messages .tc-draft-actions [data-tc=unselected]:disabled');
    if (requests.length) throw Error('처음 열었는데 답이 나갔어요');
    await t.shot('나란히');
  });
  await t.check('확대해 2번을 골라도 답이 나가지 않음', async () => {
    await t.press('#messages [data-tc="pic:1"]');
    await t.sees('.pv-draft-pick:text-is("2번 고르기")');
    await t.shot('확대');
    await t.press('.pv-draft-pick');
    await t.gone('.vw .pv-draft-pick');
    await t.sees(tile(2) + '[aria-checked=true]');
    await marked(t, '#messages', 2);
    if (requests.length) throw Error('확대만 했는데 답이 나갔어요');
  });
  await t.check('답장 자리에 2번 글을 적고 3번에 갔다 돌아온 뒤 취소하면 원래 답장이 남음', async () => {
    await t.find('#entry').fill('평소 쓰던 답장');
    await t.press(small('note'));
    await t.sees('#dock .tc-editor h4:has-text("저녁")');
    if (JSON.stringify(await edges(t)) !== firstEdges) throw Error('덧붙일 말을 열면서 사진 배경이 달라졌어요');
    await t.gone('#entry');
    await t.find(field).fill('글'.repeat(601));
    await t.sees(done + ':disabled');
    await t.sees(edit + ' small:text-is("600자 안으로 적어 주세요")');
    await t.find(field).fill('더 크게');
    await t.keys('Enter');
    await t.page.keyboard.insertText('보여 줘');
    await t.shot('덧붙일말');
    await t.press(tile(3));
    await expectText(t, field, '');
    await t.find(field).fill('테두리 없이');
    await t.press(tile(2));
    await expectText(t, field, '더 크게\n보여 줘');
    await t.press(field);
    await t.keys('Escape');
    await t.gone(edit);
    await expectText(t, '#entry', '평소 쓰던 답장');
    await t.sees(small('note') + ':has-text("이어서 쓰기")');
    if (requests.length) throw Error('취소했는데 답이 나갔어요');
  });
  await t.check('다시 만들기에서는 세 안 모두를 가리키며 취소해도 번호별 덧붙일 말은 변하지 않음', async () => {
    await t.press(small('again'));
    await t.sees('#dock .tc-editor h4:text-is("시안 3개 모두 다시 만들기")');
    await expectText(t, field, '');
    await t.find(field).fill('처음부터 다르게');
    await t.sees(tile(1) + '[aria-disabled=true]');
    await t.gone('#messages .tc-drafts [aria-checked=true]');
    if (JSON.stringify(await edges(t)) !== firstEdges) throw Error('다시 만들기를 열면서 사진 배경이 달라졌어요');
    await t.shot('다시만들기');
    await t.press(edit + ' .tc-no');
    await t.sees(tile(2) + '[aria-checked=true]');
    await t.press(small('note'));
    await expectText(t, field, '더 크게\n보여 줘');
    if (requests.length) throw Error('확인 전 답이 나갔어요');
  });
  await t.check('보내지 못했을 때 글을 유지하고 다시 누르면 해당 번호의 말만 한 번 더 보냄', async () => {
    await t.press(done);
    await t.same(() => requests.length, 1, '첫 답 횟수가 달라요');
    await expectText(t, field, '더 크게\n보여 줘');
    await t.press(done);
    await t.gone(edit);
    if (requests.length !== 2 || requests.some(p => p.key !== 'B' || p.round !== 1 || p.note !== '더 크게\n보여 줘' || p.again)) throw Error(JSON.stringify(requests));
    await expectText(t, '#entry', '평소 쓰던 답장');
  });
  await t.give('포스터 그려 줘', { want: 'me' });
  await t.check('좁은 창에서도 답장 자리에 적고, 다시 만들기에는 다시 만들 때 쓴 말만 보냄', async () => {
    await t.size(390, 844);
    await goTab(t, 'projects');
    const fold = '.pjh:not([data-pj]) .pjcv';
    if (await t.attr(fold, 'aria-expanded') !== 'true') await t.press(fold);
    await t.press('[data-act=pjmine]:has-text("포스터 그리기")');
    await t.sees(PANE + ' >> text=포스터 그리기');
    await t.sees(tile(3, PANE));
    await openTalk(t, '포스터 그리기');
    await marked(t, PANE, 0);
    const n = requests.length;
    await t.find(tile(3, PANE)).first().evaluate(el => el.scrollIntoView({ block: 'nearest', inline: 'end' }));
    await t.find(tile(1, PANE)).first().evaluate(el => el.scrollIntoView({ block: 'nearest', inline: 'start' }));
    await marked(t, PANE, 0);
    if (requests.length !== n) throw Error('넘겨보기만 했는데 답이 나갔어요');
    await t.press(tile(2, PANE));
    await marked(t, PANE, 2);
    await t.press(small('note'));
    await t.sees(PANE + ' .ft .tc-editor');
    await expectText(t, field, '');
    await t.find(field).fill('새로운 시안에만');
    await t.shot('폰덧붙일말');
    await t.press(edit + ' .tc-no');
    await t.press(small('again'));
    await expectText(t, field, '');
    await t.find(field).fill('모두 다시');
    await t.shot('폰다시만들기');
    await t.press(done);
    await t.gone(edit);
    const last = requests.at(-1);
    if (requests.length !== 3 || last.key || !last.again || last.round !== 1 || last.note !== '모두 다시') throw Error(JSON.stringify(requests));
  });
  await t.check('이전 시안을 보고 최신 시안으로 돌아와도 새 답이 나가지 않음', async () => {
    const round = n => `.rc-rounds:text-is("${n}차 시안")`;
    // 새 차례가 오면 최신 세 장은 선택 카드에만 있다. 두 화면이 나뉘기 전의 잠깐 보이는 제목을 기다리지 않는다.
    const prior = '.rc-rounds:text-is("이전 시안")';
    const past = '.rc-drafts:has(.rc-rounds) .rc-draft-card';
    await t.sees(prior, 30);
    await t.sees(tile(3, PANE));
    await marked(t, PANE, 0);
    await t.press(prior);
    await t.press('.ctx button:text-is("1차 시안")');
    await t.sees(round(1));
    await t.same(() => t.count(past), 3, '이전 세 안이 다 보이지 않아요');
    await t.shot('이전세안');
    await t.press(round(1));
    await t.press('.ctx button:text-is("접기")');
    await t.sees(prior);
    await t.gone(past);
    await t.sees(tile(3, PANE));
    await marked(t, PANE, 0);
    await t.shot('지금세안');
    if (requests.length !== 3) throw Error('판을 바꾸는 동안 답이 나갔어요');
  });
}
