// 좁은 창의 첫 화면: 쓰고 보내기, + 와 첨부, 폴더, 권한, 지난 대화, 내 차례로 가기.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { WIN } from '../hand.mjs';
import { act, goTab, PANE, SMALL } from '../narrow.mjs';

export const title = '좁은 창: 첫 화면';
export const size = SMALL;
const BOX = '#ta', SEND = '#send', PLUS = '#attBtn', TALK = '#talk.on';
const PHOTO = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const STORY = Array.from({ length: 30 }, (_, i) => `${i + 1}째 날에는 토끼가 언덕을 하나 더 넘었어요.`).join('\n\n');
const end = said => ({ end: `요약: ${said}\n파일: 없음` });

export async function run(t) {
  await t.start();
  t.acts([
    { when: /몇 시/, talk: '낮 세 시쯤이에요.' },
    { when: /옛이야기/, talk: STORY },
    { when: /설치/, plan: { title: '사진 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구를 깔려고' }, end('도구를 깔았어요.')] },
    { when: /우유/, plan: { title: '우유 값 알아보기' }, do: [end('한 병에 3,000원이에요.')] },
    { when: /빵/, plan: { title: '빵집 찾아보기' }, do: [end('가까운 빵집은 둘이에요.')] },
    { when: /사진/, plan: { title: '사진 살펴보기' }, do: [end('사진을 살펴봤어요.')] },
  ]);
  // 한 번만 뜨는 '아이폰에서도 이어 볼 수 있어요'가 떠 있는 9초 동안은 끝난 일 알림이 나오지 않는다
  await t.page.evaluate(() => localStorage.setItem('plopFrPhoneSaid', '1'));
  await writing(t);
  await attaching(t);
  await choosing(t);
  await talking(t);
  await myTurn(t);
}

async function home(t) {
  if (await t.count('.folder-picker, .media-menu')) await t.keys('Escape');   // 앞 점검이 열어 두고 멈춘 창
  await goTab(t, 'plop');
  await t.sees(BOX);
}
const asked = (t, words) => t.until(async () => (await t.threads()).find(l => l.title === words), `${words} 스레드가 생기지 않아요`, 40);

async function writing(t) {
  // 보낸 직후 홈이 다시 그려져도 사라진 입력칸 값을 읽지 않는다. 칸이 없으면 빈 글과 다르다.
  const value = () => t.page.locator(BOX).evaluateAll(([box]) => box?.value);
  await t.check('첫 화면에서 쓰고 보내기 단추: 일이 생기고 쓰는 칸이 비워짐', async () => {
    await home(t);
    await t.write(BOX, '우유 값 알아봐 줘');
    await t.press(SEND);
    await t.same(value, '', '보낸 뒤에도 글이 남아 있어요');
    await asked(t, '우유 값 알아보기');
  });
  await t.check('첫 화면에서 Enter: 보내지고, Shift+Enter 는 줄만 바꿈', async () => {
    await home(t);
    await t.write(BOX, '빵집 찾아 줘');
    await t.keys('Shift+Enter');
    await t.page.keyboard.type('가까운 곳으로');
    await t.same(value, '빵집 찾아 줘\n가까운 곳으로', '줄이 바뀌지 않아요');
    await t.keys('Enter');
    await t.same(value, '', '보낸 뒤에도 글이 남아 있어요');
    await asked(t, '빵집 찾아보기');
  });
  await t.check('쓰다 만 글: 다른 화면에 다녀와도 남아 있음', async () => {
    await home(t);
    await t.write(BOX, '쓰다 만 글');
    await goTab(t, 'memo');
    await home(t);
    await t.same(() => t.page.inputValue(BOX), '쓰다 만 글', '쓰던 글이 없어졌어요');
    await t.write(BOX, '');
    // 말로 쓰기를 지원하는 브라우저에서는 빈칸에 마이크가 표시되고 보내기는 숨는다.
    await t.same(() => t.page.locator(SEND).isDisabled(), true, '빈 칸인데 보내기를 누를 수 있어요');
    if (!await t.count(SEND)) await t.sees('#send + .phone-go[data-control=mic]');
  });
}

/// + 의 메뉴에서 파일을 고른다.
async function attach(t, menu, name, body) {
  const file = join(t.plop.box, name);
  writeFileSync(file, body);
  await t.press(PLUS);
  const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press(`.media-menu button >> text=${menu}`)]);
  await chooser.setFiles(file);
}

async function attaching(t) {
  await t.check('첫 화면의 +: 메뉴가 열리고 Esc 와 바깥 누르기로 닫힘', async () => {
    await home(t);
    await t.press(PLUS);
    await t.sees('.media-menu');
    await t.keys('Escape');
    await t.gone('.media-menu');
    await t.press(PLUS);
    await t.sees('.media-menu');
    await t.page.mouse.click(240, 120);
    await t.gone('.media-menu');
  });
  await t.check('+ 의 파일 선택: 붙은 파일을 누르면 확인 창이 열리고, x 로 빠짐', async () => {
    await home(t);
    await attach(t, '파일 선택', '장보기.txt', '우유 사기');
    await t.press('.picked .inspect');
    await t.sees('.attachment-review >> text=장보기');
    await t.press('.attachment-review [aria-label^="1번째 첨부, "]');
    await t.press('.attachment-review .review-close');
    await t.gone('.attachment-review');
    await t.press('.picked .inspect');
    await t.press('.attachment-review [aria-label$=" 빼기"]');
    await t.gone('.picked');
    await t.keys('Escape');
    await attach(t, '파일 선택', '장보기.txt', '우유 사기');
    await t.press('.picked .remove-picked');
    await t.gone('.picked');
  });
  await t.check('+ 의 사진: 고른 사진이 글과 함께 가서 일이 생기고, 붙인 것이 비워짐', async () => {
    await home(t);
    await attach(t, '사진 및 동영상', '사진.png', PHOTO);
    await t.sees('.picked');
    await t.write(BOX, '사진 봐 줘');
    await t.press(SEND);
    await t.gone('.picked');
    await t.phase((await asked(t, '사진 살펴보기')).id, 'new');
    await t.sees('#toast.on >> text=사진 살펴보기', 15);   // 화면이 그 소식을 받을 때 지난 대화는 비켜난다. 뒤의 점검이 연 것이 닫히지 않게
  });
  await t.check('지난 대화에 남은 보낸 사진: 누르면 크게 열리고, Esc 를 누르면 사진만 닫힘', async () => {
    await home(t);
    await t.press(`${PANE} ${act('talk')}`);
    await t.press(`${TALK} [aria-label="보낸 사진 크게 보기"]`);
    await t.sees('.vw.on');
    await t.keys('Escape');
    await t.gone('.vw.on');
    await t.sees(TALK);
    await t.press('#tkClose');
  });
  await t.check('크게 연 사진: 확대, 축소, 화면 맞춤이 눈에 보이게 되고, 저장하면 그 사진이고, 닫기로 닫힘', async () => {
    const tool = name => `.vw.on button:text-is("${name}")`, wide = async () => (await t.find('.vw.on img').first().boundingBox()).width;
    await home(t);
    await t.press(`${PANE} ${act('talk')}`);
    await t.press(`${TALK} [aria-label="보낸 사진 크게 보기"]`);
    await t.sees('.vw.on img');
    const first = await wide();
    await t.press(tool('확대'));
    await t.until(async () => await wide() > first * 1.3, '커지지 않아요');
    await t.press(tool('확대'));
    const big = await t.until(async () => { const w = await wide(); return w > first * 1.9 && w; }, '더 커지지 않아요');
    await t.press(tool('축소'));
    await t.until(async () => await wide() < big * 0.8, '작아지지 않아요');
    await t.press(tool('화면 맞춤'));
    await t.until(async () => Math.abs(await wide() - first) < 1, '처음 크기로 돌아오지 않아요');
    const [saved] = await Promise.all([t.page.waitForEvent('download'), t.press(tool('저장'))]);
    if (!readFileSync(await saved.path()).length) throw Error('저장된 사진이 비어 있어요');
    await t.press(tool('닫기'));
    await t.gone('.vw.on');
    await t.press('#tkClose');
  });
  await t.check('+ 의 PC 폴더 찾기: 폴더를 찾는 창이 열리고 Esc 로 닫힘', async () => {
    await home(t);
    await t.press(PLUS);
    await t.press('.media-menu button >> text=' + (WIN ? 'PC' : 'Mac') + ' 폴더 찾기');
    await t.sees('.folder-picker input');
    await t.keys('Escape');
    await t.gone('.folder-picker');
  });
}

async function choosing(t) {
  await t.check('첫 화면의 폴더: 고른 폴더가 단추에 적히고, 자동 찾기로 되돌아옴', async () => {
    const name = '여름 사진';
    mkdirSync(join(WIN ? t.plop.work : join(t.plop.box, 'home', 'Documents'), name), { recursive: true });
    await home(t);
    await t.press(BOX);   // 폴더와 방패는 쓰는 칸을 눌러야 나온다
    const folder = '.quick-folder';
    await t.press(folder);
    await t.write('.folder-picker input', '여름');
    await t.press(`.folder-picker [data-act=pick]:has-text("${name}")`);
    await t.until(async () => (await t.text(folder)).includes(name), '고른 폴더가 단추에 적히지 않아요');
    await t.press(folder);
    await t.press('.folder-picker [data-act=reset]');
    await t.until(async () => (await t.text(folder)) === '폴더', '자동 찾기로 돌아오지 않아요');
  });
  await t.check('첫 화면의 권한 방패: 고른 것이 단추에 적히고, 기본값으로 되돌아옴', async () => {
    await home(t);
    await t.press(BOX);
    for (const [pick, name] of [['Manual', 'Manual'], ['읽기 전용', '읽기 전용'], ['/^기본값/', 'Basic']]) {
      await t.press('#wdLv');
      await t.press(`#ctx button >> text=${pick}`);
      await t.until(async () => (await t.attr('#wdLv', 'aria-label')).includes(name), `${name} 이 골라지지 않아요`);
    }
  });
}

async function talking(t) {
  await t.check('첫 화면에서 물어보기: 지난 대화 판이 열려 답이 적히고, 다시 열어도 있음', async () => {
    await home(t);
    await t.write(BOX, '지금 몇 시야?');
    await t.keys('Enter');
    await t.sees(`${TALK} >> text=낮 세 시쯤이에요.`, 20);
    await t.press('#tkClose');
    await t.gone(TALK);
    await t.press(`${PANE} ${act('talk')}`);
    await t.sees(`${TALK} >> text=낮 세 시쯤이에요.`);
  });
  await t.check('긴 답의 이어 읽기: 누르면 아래가 이어지고, 끝까지 내리면 단추가 사라짐', async () => {
    if (!(await t.count(TALK))) { await home(t); await t.press(`${PANE} ${act('talk')}`); }
    await t.write(BOX, '옛이야기 하나 들려줘');
    await t.keys('Enter');
    const more = '#tkMore.on', top = () => t.page.locator('.tk-log').evaluate(e => e.scrollTop);
    // 전송 확인은 잠깐만 보인다. 마지막 줄의 글자가 다 나타나기를 기다리면 이미 사라질 수 있다.
    // 질문이 화면 밖으로 나갈 만큼 답장이 쌓인 순간 내려서 누르고, 답의 마지막 줄은 이동 뒤 확인한다.
    const mine = t.find(`${TALK} .tk-me:has-text("옛이야기 하나 들려줘")`).first();
    // 답을 받을 때 줄이 교체된다. 현재 붙어 있는 말풍선과 그 목록을 한 번에 읽는다.
    await t.until(() => mine.evaluateAll(([e]) => {
      const n = e?.closest('.tk-log');
      if (!n) return false;
      const r = e.getBoundingClientRect();
      if (n.scrollHeight - n.clientHeight < n.scrollTop + r.bottom - n.getBoundingClientRect().top + 8) return false;
      n.scrollTop = n.scrollHeight;
      return true;
    }), '질문 아래에 긴 답이 나타나지 않아요', 20);
    await t.press('button.plop-sent.sent-find[aria-label*="옛이야기"]');
    const sentVisible = () => mine.evaluateAll(([e]) => {
      const n = e?.closest('.tk-log');
      if (!n) return false;
      const pane = n.getBoundingClientRect(), r = e.getBoundingClientRect();
      return r.top >= pane.top && r.bottom <= pane.bottom;
    });
    await t.until(sentVisible, '보낸 말이 있는 자리로 가지 않아요');
    await t.sees(`${TALK} >> text=30째 날에는`, 20);
    await t.never(async () => !(await sentVisible()), '보낸 말이 잠깐만 보이고 다시 아래로 내려가요', 0.6);
    await t.page.locator('.tk-log').hover();
    // 위로 올려 다시 읽는 때. 뒤늦게 온 소식이 맨 아래로 데려가면 다시 올린다
    await t.until(async () => { await t.page.mouse.wheel(0, -900); await t.page.waitForTimeout(400); return t.count(more); }, '위로 올려도 이어 읽기가 나오지 않아요');
    const box = t.page.locator('.tk-log');
    // 다음 클릭은 앞의 이동이 끝난 뒤에 한다. 마지막 프레임에 사라지는 단추를 두 번 누르지 않는다.
    for (let i = 0; i < 20; i++) {
      const [from, to] = await box.evaluate(e => [e.scrollTop, Math.min(e.scrollHeight - e.clientHeight, e.scrollTop + e.clientHeight * .8)]);
      await t.press(more);
      await t.until(async () => await top() >= to - 1, '이어 읽기가 아래로 이동하지 않아요');
      if (!i && await top() <= from + 100) throw Error('눌러도 아래로 내려가지 않아요');
      if (await box.evaluate(e => e.scrollHeight - e.clientHeight - e.scrollTop <= 40)) break;
      await t.sees(more);
    }
    await t.gone(more);
    await t.until(() => box.evaluate(e => e.scrollHeight - e.clientHeight - e.scrollTop <= 40), '마지막 줄을 보기 전에 단추가 사라졌어요');
    // 물방울을 그리는 프레임과 관계없이 스크롤 이벤트에서 곧바로 맞춰야 한다.
    const states = await box.evaluate(async e => {
      const jump = to => new Promise(resolve => {
        e.addEventListener('scroll', () => resolve(!!document.querySelector('#tkMore.on')), { once:true });
        e.scrollTop = to;
      });
      return [await jump(0), await jump(e.scrollHeight)];
    });
    if (!states[0] || states[1]) throw Error('이어 읽기 표시가 실제 읽는 위치보다 늦어요');
  }, { seconds: 60 });
  await t.check('지난 대화의 새 대화: 앞의 말이 걷히고, 물방울을 누르면 판이 닫힘', async () => {
    if (!(await t.count(TALK))) { await home(t); await t.press(`${PANE} ${act('talk')}`); }
    await t.press('#tkNew');
    await t.gone(`${TALK} >> text=낮 세 시쯤이에요.`);
    await t.gone(`${TALK} >> text=1째 날에는`);
    await t.press('#tkDrop');
    await t.gone(TALK);
  });
}

async function myTurn(t) {
  await t.check('첫 화면의 내 차례: 누르면 내 차례 화면이 열림', async () => {
    await t.give('사진 도구 설치해 줘', { want: 'me' });
    await home(t);
    await t.press('.home-turn');
    await t.sees(`${PANE} .tc >> text=사진 도구 설치하기`);
  });
}
