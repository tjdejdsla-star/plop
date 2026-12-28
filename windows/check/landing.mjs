// 스레드를 열거나 결과가 왔을 때 화면이 서는 자리. 넓은 창과 좁은 창이 같다: 안 본 결과는 처음부터, 읽다 만 결과는 읽던 자리, 다 본 대화는 맨 아래.
const lines = what => Array.from({ length: 24 }, (_, i) => `${i + 1}번째 ${what}을 살폈어요.`).join('\n\n');
const long = what => ({ end: `[보고]\n${lines(what)}\n\n요약: ${what}을 적었어요.\n파일: 없음` });
const [LONG, SHORT] = ['씨앗 적기', '물 주기'];

/// open 은 이름으로 스레드를 여는 법, scroll 은 대화가 구르는 칸, down 은 최신 대화로 가는 단추, send 는 이 대화에 보내는 법.
export async function landings(t, { open, scroll, down, send }) {
  t.acts([
    { when: /이어서/, do: [{ wait: 4 }, long('화분')] },
    { when: /씨앗/, plan: { title: LONG }, do: [long('씨앗')] },
    { when: /물/, plan: { title: SHORT }, do: [{ end: '요약: 물을 줬어요.\n파일: 없음' }] },
  ]);
  const { id } = await t.give('씨앗을 적어 줘');
  await t.give('물을 줘');
  const box = () => t.page.locator(scroll).evaluate(e => ({ top: e.getBoundingClientRect().top, at: e.scrollTop, left: e.scrollHeight - e.clientHeight - e.scrollTop }));
  const card = what => t.page.locator(`.rc:has-text("24번째 ${what}"):visible`).last().evaluate(e => e.getBoundingClientRect().top);
  const results = () => t.page.locator('.rc:not(.rc-step):visible').count();
  const atStart = (what, why) => t.until(async () => { const y = await card(what) - (await box()).top; return y >= 0 && y < 90 && (await box()).left > 100; }, why);
  const atEnd = why => t.until(async () => (await box()).left < 3, why);
  const wheel = async by => { await t.page.locator(scroll).hover(); await t.page.mouse.wheel(0, by); };
  const phase = async () => (await t.threads()).find(l => l.id === id).phase;

  await t.check('안 본 긴 결과: 스레드를 열면 그 결과의 처음부터 보이고, 본 것으로 적힘', async () => {
    await open(LONG);
    await atStart('씨앗', '결과의 처음이 보이지 않아요');
    await t.same(phase, 'done', '열어 보았는데 새 결과로 남아 있어요');
  });
  await t.check('읽다 만 결과: 다른 스레드를 보고 오면 읽던 자리', async () => {
    await wheel(150);
    let was = 0;
    await t.until(async () => { const last = was; return (was = (await box()).at) > 100 && was === last; }, '내려가다 서지 않아요');
    await open(SHORT);
    await open(LONG);
    await t.until(async () => Math.abs((await box()).at - was) < 4, '읽던 자리가 아니에요');
  });
  await t.check('다 본 대화: 다시 열면 맨 아래. 끝까지 본 뒤 위로 올려 두고 나갔어도', async () => {
    await wheel(9000);
    await atEnd('끝까지 내려가지 않아요');
    await open(SHORT);
    await open(LONG);
    await atEnd('다시 여니 맨 아래가 아니에요');
    await wheel(-9000);
    await t.until(async () => (await box()).at === 0, '맨 위로 올라가지 않아요');
    await open(SHORT);
    await open(LONG);
    await atEnd('올려 두고 나갔다 오니 맨 아래가 아니에요');
  });
  await t.check('보는 중에 온 긴 결과: 그 처음부터 보임', async () => {
    await send('이어서 적어 줘');
    await t.until(async () => await phase() === 'run', '일이 시작되지 않아요', 20);
    await t.phase(id, 'new');
    await atStart('화분', '막 온 결과의 처음이 보이지 않아요');
  });
  await t.check('위를 읽는 중에 온 결과: 화면은 그대로, 최신 대화로 이동을 누르면 그 처음, 한 번 더 누르면 맨 아래', async () => {
    await wheel(9000);
    await send('이어서 또 적어 줘. ' + '칸마다 하나씩 꼼꼼하게 봐 줘. '.repeat(90));   // 앞의 결과는 접히므로, 위를 읽는 중이려면 말이 길어야 한다
    await t.until(async () => await phase() === 'run', '일이 시작되지 않아요', 20);
    await wheel(-9000);
    await t.until(async () => (await box()).at === 0, '맨 위로 올라가지 않아요');
    await t.until(async () => await phase() === 'new', '결과가 오지 않아요', 30);
    await t.until(async () => await results() === 3, '결과가 그려지지 않아요', 20);
    await t.same(async () => (await box()).at, 0, '읽던 자리에서 밀려났어요');
    await t.press(down);
    await atStart('화분', '눌러도 새 결과의 처음으로 가지 않아요');
    await t.same(phase, 'done', '보았는데 새 결과로 남아 있어요');
    await t.press(down);
    await atEnd('한 번 더 눌러도 맨 아래로 가지 않아요');
  });
}
