// 작성 칸: 글쇠, 두 번 누르기, 긴 글, 첨부, 크게 쓰기, 멈추기와 이어 하기, 쓰던 글 남기기. AI 가 정말 그렇게 받았는지까지 본다.
import { execFileSync } from 'node:child_process';
import { readFileSync, truncateSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { does, nap, WIN } from '../hand.mjs';

export const title = '작성 칸';
const ENTRY = '#entry', TOAST = '#toast', DIALOG = '#layer .sheet';
const MB = 1024 * 1024;

export async function run(t) {
  await t.start();
  await t.check('웹 작업실에서 받아쓰기를 시작하고 멈추면 적은 말만 남고 자동 전송되지 않음', async () => {
    // 앱 창은 Windows 받아쓰기를 쓴다. 웹에서는 브라우저가 돌려주는 말만 흉내 내고 마이크에 접근하지 않는다.
    const page = await t.plop.browserPage({ viewport: { width: 1200, height: 780 } });
    try {
      const before = (await t.threads()).length;
      await t.plop.eyes(false, page.context());
      await page.addInitScript(() => {
        window.SpeechRecognition = class {
          start() { this.onresult({ results: [[{ transcript: '재료 목록' }]] }); }
          abort() { window.dictationStopped = true; }
        };
      });
      await page.goto(t.plop.url);
      const mic = page.locator('#mic [data-do=listen]');
      await mic.click({ timeout: 10000 });
      await t.same(() => page.inputValue(ENTRY), '재료 목록', '받아쓴 말이 달라요');
      await mic.click();
      await t.until(() => page.evaluate(() => window.dictationStopped), '받아쓰기가 멈추지 않아요');
      await t.same(() => page.inputValue(ENTRY), '재료 목록', '받아쓴 말이 지워졌어요');
      await t.same(async () => (await t.threads()).length, before, '말만 했는데 보내졌어요');
      t.ledger.add(await page.evaluate(() => plopSeen.take()));
    } finally { await page.close(); }
  });
  await typing(t);
  await attaching(t);
  await uploading(t);
  await wide(t);
  await halting(t);
  await keeping(t);
}

const entry = t => t.page.inputValue(ENTRY);
const clear = async t => { if (await entry(t)) await t.write(ENTRY, ''); };

/// 보내는 일을 하고, 새 스레드 하나가 생겨 끝나기를 기다린다. AI 가 받은 글을 준다.
async function sent(t, how) {
  const had = (await t.threads()).length, heard = t.told('work').length;
  await how();
  await t.until(async () => (await t.threads()).length > had, '스레드가 생기지 않아요', 20);
  await t.until(() => t.told('work').length > heard, 'AI 가 일을 받지 않았어요', 20);
  await t.phase((await t.threads())[0].id, 'new');
  const now = (await t.threads()).length;
  if (now !== had + 1) throw Error(`한 번 보냈는데 스레드가 ${now - had}개 생겼어요`);
  return t.told('work').at(-1).text;
}

/// 조합이 끊겼는지 본다. plop 의 코드가 끊었으면 잘못이고, 윈도우가 끊었으면(앞 창이 바뀔 때) 그 줄이 비어 있다.
async function broken(t) {
  const by = await t.page.locator(ENTRY).evaluate(e => e.broken);
  if (by.some(Boolean)) throw Error('쓰는 도중에 plop 이 조합을 끊었어요: ' + by.join(' / '));
  return by.length > 0;
}
/// 글자를 조합하기 시작한다. 윈도우가 끊으면 지우고 다시 쓴다.
async function composing(t, keyboard, text) {
  for (let i = 0; i < 3; i++) {
    await clear(t);
    await t.page.locator(ENTRY).evaluate(e => {
      if (!e.broken) e.addEventListener('compositionend', () => e.broken.push(new Error().stack.split('\n').slice(2).join(' ')));
      e.broken = [];
    });
    await keyboard.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
    await nap(300);
    if (!await broken(t)) return;
  }
  throw Error('조합이 세 번 이어 끊겼어요');
}

async function typing(t) {
  await t.check('빈 칸: 보내기 단추가 꺼져 있고, Enter 를 쳐도 아무것도 보내지 않음', async () => {
    await t.press(ENTRY);
    await t.keys('Enter');
    await t.page.keyboard.type('   ');
    await t.keys('Enter');
    await t.same(() => t.page.locator(does('send')).isDisabled(), true, '보내기 단추가 켜져 있어요');
    await nap(500);
    if ((await t.threads()).length || (await t.state()).talk?.length) throw Error('빈 글이 보내졌어요');
    await clear(t);
  });
  await t.check('Shift+Enter: 보내지 않고 줄만 바뀌고, 보내면 AI 가 두 줄을 그대로 받음', async () => {
    await t.write(ENTRY, '장보기 목록 만들어 줘');
    await t.keys('Shift+Enter');
    await t.page.keyboard.type('우유와 달걀은 꼭 넣어 줘');
    await t.same(() => entry(t), '장보기 목록 만들어 줘\n우유와 달걀은 꼭 넣어 줘', '줄이 바뀌지 않아요');
    const heard = await sent(t, () => t.press(does('send')));
    if (!/장보기 목록 만들어 줘\s+우유와 달걀은 꼭 넣어 줘/.test(heard)) throw Error('받은 글이 달라요: ' + heard.slice(-400));
  });
  await t.check('보내기를 두 번 이어 눌러도 한 번만 맡겨짐', async () => {
    await t.write(ENTRY, '냉장고 정리표 만들어 줘');
    await sent(t, () => t.find(does('send')).first().dblclick());
    await t.same(() => entry(t), '', '보낸 뒤에도 글이 남아 있어요');
  });
  await t.check('한글을 조합하는 중의 Enter 는 보내지 않고, 다 쓴 뒤의 Enter 는 보냄', async () => {
    const keyboard = await t.page.context().newCDPSession(t.page);
    await t.press(ENTRY);
    await composing(t, keyboard, '산책길 추천해 ㅈ');
    const had = (await t.threads()).length;
    await keyboard.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Process', code: 'Enter', windowsVirtualKeyCode: 229 });
    await nap(600);
    if ((await t.threads()).length !== had) throw Error('조합하는 중에 보내졌어요');
    if (await broken(t)) await composing(t, keyboard, '산책길 추천해 ㅈ');
    await keyboard.send('Input.insertText', { text: '산책길 추천해 줘' });
    await keyboard.detach();
    await t.same(() => entry(t), '산책길 추천해 줘', '조합한 글이 달라요');
    await sent(t, () => t.keys('Enter'));
  });
  await t.check('Esc: 칸에서 나오고 쓰던 글은 그대로 남음', async () => {
    await t.write(ENTRY, '쓰다 만 글');
    await t.keys('Escape');
    await t.same(() => t.page.locator(ENTRY).evaluate(e => e.getRootNode().activeElement === e), false, '아직 칸 안에 있어요');
    await t.same(() => entry(t), '쓰다 만 글', '글이 사라졌어요');
    await clear(t);
  });
  await t.check('아주 긴 글(3만 자): 칸이 화면을 덮지 않고, AI 가 끝까지 받음', async () => {
    const long = '긴 글을 요약해 줘\n' + Array.from({ length: 1000 }, (_, i) => `${i}번째 줄에는 이런 이야기가 적혀 있어요`).join('\n');
    await t.press(ENTRY);
    await t.page.keyboard.insertText(long);
    const box = await t.page.locator('#dock #composer').boundingBox();
    if (box.height > 320 || box.y < 100) throw Error('작성 칸이 너무 커졌어요: ' + JSON.stringify(box));
    const heard = await sent(t, () => t.press(does('send')));
    if (!heard.includes('999번째 줄에는')) throw Error('끝이 잘렸어요');
  });
}

/// 화면에 파일을 주는 세 가지 길.
const choose = async (t, files) => {
  const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.more('attach-file')]);
  await chooser.setFiles(files);
};
/// 붙어 있는 브라우저에는 점검 도구가 50MB 까지만 건네준다. 큰 파일은 자리만 알려 준다.
const chooseHuge = async (t, file) => {
  const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.more('attach-file')]);
  await chooser.element().evaluate(el => { el.dataset.pick = 'huge'; });
  const line = await t.page.context().newCDPSession(t.page);
  const { root } = await line.send('DOM.getDocument', { depth: -1, pierce: true });
  const seek = n => n.attributes?.includes('data-pick') ? n : [...n.children ?? [], ...n.shadowRoots ?? []].map(seek).find(Boolean);
  await line.send('DOM.setFileInputFiles', { files: [file], backendNodeId: seek(root).backendNodeId });
  await line.detach();
};
const handed = (t, where, kind, name, text) => t.page.locator(where).evaluate((el, [kind, name, text]) => {
  const data = new DataTransfer();
  data.items.add(new File([text], name, { type: 'text/plain' }));
  const how = { bubbles: true, composed: true, cancelable: true };
  if (kind === 'paste') el.dispatchEvent(new ClipboardEvent('paste', { ...how, clipboardData: data }));
  else for (const step of ['dragover', 'drop']) el.dispatchEvent(new DragEvent(step, { ...how, dataTransfer: data }));
}, [kind, name, text]);
/// 글과 함께 담긴 것을 붙여 넣는다. 화면이 가져갔으면(글칸에 글이 들어가지 않으면) 참.
const pasted = (t, texts, name) => t.page.locator(ENTRY).evaluate(async (el, [texts, name]) => {
  const data = new DataTransfer();
  if (name) {
    const canvas = document.createElement('canvas');
    canvas.getContext('2d').fillRect(0, 0, 20, 20);
    const png = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'));
    if (!png) throw Error('시험 사진을 만들지 못했어요');
    data.items.add(new File([png], name, { type: png.type }));
  }
  for (const [type, text] of Object.entries(texts)) data.setData(type, text);
  return !el.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, composed: true, cancelable: true, clipboardData: data }));
}, [texts, name]);
const files = t => t.page.locator('#attached > span').count();

async function attaching(t) {
  const made = (name, text) => { const to = join(t.plop.box, name); writeFileSync(to, text); return to; };
  const none = async () => { while (await files(t)) await t.press(does('remove-file')); };
  await t.check('파일 첨부: 고른 파일이 붙고, x 를 누르면 그것만 빠짐', async () => {
    await choose(t, [made('메모.txt', '우유 사기'), made('영수증.txt', '9,900원')]);
    await t.sees(/메모\.txt/);
    await t.press(does('remove-file', { i: 0 }));
    await t.gone(/메모\.txt/);
    await t.sees(/영수증\.txt/);
    await none();
  });
  await t.check('첨부한 채 화면을 다시 열면: 파일이 그대로 붙어 있고, 빼면 다시 열어도 없음', async () => {
    await choose(t, made('영수증.txt', '9,900원'));
    await t.sees(/영수증\.txt/);
    await t.reload();
    await t.sees(/영수증\.txt/);
    await none();
    await t.reload();
    await t.sees('#home-drop');
    await t.never(async () => await files(t), '뺀 파일이 되살아났어요', 1);
  });
  await t.check('파일 붙여넣기와 끌어다 놓기: 둘 다 붙음', async () => {
    await handed(t, ENTRY, 'paste', '붙인 글.txt', '하나');
    await t.sees(/붙인 글\.txt/);
    await handed(t, '#home-main', 'drop', '놓은 글.txt', '둘');
    await t.sees(/놓은 글\.txt/);
    await none();
  });
  await t.check('사진과 함께 복사된 주소나 캡처 이름은 빼고, 글과 표는 그대로 붙음', async () => {
    const at = 'file:///private/var/mobile/Containers/Data/Application/0A/tmp/IMG_0421.jpeg';
    const shot = '스크린샷 2027-01-02 오전 2.33.00.png';
    const labels = [at, 'IMG_0421.jpeg', shot, shot.normalize('NFD'), 'Screenshot 2027-01-02 at 2.33.00\u202fAM.png', '스크린샷 (4).png'];
    for (const texts of [{}, ...labels.map(label => ({ 'text/plain': label }))]) {
      const before = await entry(t);
      if (!await pasted(t, texts, '캡처.png')) throw Error('사진을 붙이지 못했어요');
      await t.sees(/캡처\.png/);
      await t.same(() => files(t), 1, '한 장만 붙어야 해요');
      if (await entry(t) !== before) throw Error('사진을 붙이면서 글이 달라졌어요');
      await none();
    }
    if (await pasted(t, { 'text/plain': '빵\t3000', 'text/html': '<table><tr><td>빵</td></tr></table>' }, '표.png')) throw Error('표가 첨부로 바뀌었어요');
    for (const text of ['스크린샷 참고 부탁드려요 image.png', shot + '\n확인해 주세요', '캡처\t2027.png']) {
      if (await pasted(t, { 'text/plain': text }, '캡처.png')) throw Error('함께 복사한 글이 사라졌어요');
    }
    for (const text of [...labels, 'file:///var/folders/ab/tmp/capture.png', '일반 글']) {
      if (await pasted(t, { 'text/plain': text })) throw Error('파일 없이 복사한 글을 가로챘어요');
    }
    await t.same(() => files(t), 0, '붙지 말아야 할 것이 붙었어요');
  });
  await t.check('첨부한 채 보내기: AI 가 말과 함께 그 파일을 받고, 칸이 비워짐', async () => {
    await choose(t, made('가계부.txt', '12월 식비 41만 원'));
    await t.write(ENTRY, '이 가계부를 요약해 줘');
    const heard = await sent(t, () => t.press(does('send')));
    if (!heard.includes('12월 식비 41만 원') && !/첨부[^\n]*\n[\s\S]*\.txt/.test(heard)) throw Error('파일이 전해지지 않았어요: ' + heard.slice(-500));
    await t.same(() => files(t), 0, '보낸 뒤에도 파일이 남아 있어요');
  });
  await t.check('파일만 보내기: 글이 없어도 보내짐', async () => {
    await choose(t, made('회의록.txt', '다음 회의는 금요일'));
    await sent(t, () => t.press(does('send')));
  });
  await t.check('열 개를 넘겨 붙이기: 붙지 않고 몇 개까지인지 알려 줌', async () => {
    await choose(t, Array.from({ length: 11 }, (_, i) => made(`사진 ${i}.txt`, 'x')));
    await t.sees(`${TOAST} >> text=한 번에 10개`);
    await t.same(() => files(t), 0, '넘친 파일이 붙었어요');
  });
  await t.check('2GB 를 넘는 파일: 붙지 않고 얼마까지인지 알려 줌', async () => {
    const huge = made('아주 큰 파일.bin', '');
    truncateSync(huge, 2 * 1024 * MB + 1);
    await chooseHuge(t, huge);
    await t.sees(`${TOAST} >> text=파일 하나는 2GB까지 첨부할 수 있어요`);
    await t.same(() => files(t), 0, '너무 큰 파일이 붙었어요');
    unlinkSync(huge);
  });
  await t.check('빈 파일: 붙지 않고 까닭을 알려 줌', async () => {
    await choose(t, made('빈 파일.txt', ''));
    await t.sees(`${TOAST} >> text=빈 파일과 폴더는 첨부할 수 없어요`);
    await t.same(() => files(t), 0, '빈 파일이 붙었어요');
  });
  await t.check('처음 보는 종류의 파일도 보내지고, AI 가 그 이름을 받음', async () => {
    await choose(t, made('설정.qxz', '밝기=3'));
    await t.write(ENTRY, '이 파일이 뭔지 봐 줘');
    const heard = await sent(t, () => t.press(does('send')));
    if (!heard.includes('설정')) throw Error('파일이 전해지지 않았어요: ' + heard.slice(-500));
  });
  if (WIN) await t.check('7z 를 붙이면 윈도우의 도구로 풀어서, AI 가 속의 파일을 읽을 수 있음', async () => {
    made('plan.txt', '금요일에 회의');
    execFileSync(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-a', '-cf', 'pack.7z', 'plan.txt'], { cwd: t.plop.box });
    await choose(t, join(t.plop.box, 'pack.7z'));
    await t.write(ENTRY, '묶음에 든 것을 봐 줘');
    const heard = await sent(t, () => t.press(does('send')));
    const inside = join(kept(heard).replace(/\.7z$/, '-푼것'), 'plan.txt');
    if (!heard.includes('plan.txt') || !readFileSync(inside, 'utf8').includes('금요일에 회의')) throw Error('풀리지 않았어요: ' + heard.slice(0, 1500));
  });
}

/// AI 가 받은 글에 적힌, 붙인 파일이 놓인 자리.
const kept = heard => heard.match(/^- 문서: (.+)$/m)[1].trim();

/// 4MB 가 넘는 파일은 나눠 먼저 올린다. 조각이 오가는 길(/upload)을 붙잡아 느린 인터넷과 끊긴 인터넷을 흉내 낸다.
async function uploading(t) {
  const file = join(t.plop.box, '큰 기록.txt'), END = '맨 끝 줄까지 왔어요', WAIT = '#attached .sending';
  writeFileSync(file, '기록 한 줄이에요\n'.repeat(400000) + END);
  const slowly = async (each, how) => {
    await t.page.route(/\/upload$/, each);
    try { await how(); } finally { await t.page.unroute(/\/upload$/); }
  };
  await t.check('큰 파일을 올리다가 그만: 몇 % 인지 보이고, 멈추면 글과 파일이 그대로 남음', () => slowly(async r => { await nap(700); await r.continue().catch(() => {}); }, async () => {
    await choose(t, file);
    await t.write(ENTRY, '이 기록을 요약해 줘');
    await t.press(does('send'));
    await t.sees(`${WAIT} >> text=/올리는 중 [1-9]\\d?%/`);
    await t.press(WAIT + ' button');
    await t.sees(`${TOAST} >> text=올리기를 그만뒀어요`);
    await t.gone(WAIT);
    await t.same(() => entry(t), '이 기록을 요약해 줘', '글이 사라졌어요');
    await t.same(() => files(t), 1, '파일이 사라졌어요');
  }));
  await t.check('올리는 중에 인터넷이 끊겨도 받은 데서 이어 올리고, AI 가 끝까지 받음', async () => {
    let n = 0, heard;
    await slowly(r => ++n === 2 ? r.abort() : r.continue(), async () => { heard = await sent(t, () => t.press(does('send'))); });
    if (n < 5) throw Error(`나눠 올리지 않았어요: ${n}번`);
    if (!heard.includes('큰 기록')) throw Error('파일이 전해지지 않았어요: ' + heard.slice(-500));
    await t.same(() => files(t), 0, '보낸 뒤에도 파일이 남아 있어요');
    if (!readFileSync(kept(heard), 'utf8').endsWith(END)) throw Error('끝이 잘렸어요: ' + kept(heard));
  }, { fine: /upload/ });
}

/// 크게 쓰기는 자세히 보기에서, 칸에 다 보이지 않을 만큼 길게 썼을 때만 나온다.
async function detailed(t) {
  await t.press(does('layout'));
  await t.press('#layer ' + does('view', { v: 'expert' }));
  await t.keys('Escape');
  await t.gone('#layer .sheet');
}

/// 칸의 가장 큰 높이를 넘는 글.
const LONG = Array.from({ length: 90 }, (_, i) => `넓은 칸에서 ${i + 1}`).join(' ');

async function wide(t) {
  await detailed(t);
  await t.check('크게 쓰기: 쓰던 글이 넓은 칸에 그대로 있고, 접으면 고친 글이 돌아옴', async () => {
    await t.write(ENTRY, '짧은 글');
    await t.gone(does('expand-entry'));
    await t.write(ENTRY, LONG);
    await t.press(does('expand-entry'));
    await t.same(() => t.page.inputValue('#layer .editor'), LONG, '쓰던 글이 없어요');
    await t.keys(process.platform === 'darwin' ? 'Meta+ArrowDown' : 'Control+End');
    await t.page.keyboard.type(' 이어 써요');
    await t.keys('Enter');
    await t.page.keyboard.type('줄도 바꿔요');
    await t.press(does('expand-done'));
    await t.gone(DIALOG);
    await t.same(() => entry(t), LONG + ' 이어 써요\n줄도 바꿔요', '고친 글이 돌아오지 않아요');
  });
  await t.check('크게 쓰기를 닫기와 Esc 로 나와도 쓴 글이 남음', async () => {
    for (const [i, close] of [() => t.press('#layer ' + does('dismiss')), () => t.keys('Escape')].entries()) {
      await t.press(ENTRY);
      await t.press(does('expand-entry'));
      await t.page.keyboard.press(process.platform === 'darwin' ? 'Meta+ArrowDown' : 'Control+End');
      await t.page.keyboard.type(` 덧붙임${i}`);
      await close();
      await t.gone(DIALOG);
      await t.until(async () => (await entry(t)).endsWith(`덧붙임${i}`), '덧붙인 글이 사라졌어요');
    }
    await clear(t);
  });
}

/// 하는 중인 스레드에서 칸이 비어 있으면 보내기가 멈추기로, 멈춘 뒤에는 이어 하기로 바뀐다.
async function halting(t) {
  await t.check('보내기 자리의 멈추기와 이어 하기: 누르면 일이 멈췄다 이어지고, 빈 칸의 Esc 도 멈추고, 글을 쓰면 보내기로 돌아옴', async () => {
    t.acts([{ when: '긴 셈', plan: { title: '긴 셈' }, do: [{ wait: 60 }, { end: '요약: 다 셌어요.\n파일: 없음' }] }]);
    const row = await t.give('긴 셈 해 줘', { want: 'run' });
    await t.press(does('thread', { id: row.id }));
    const stopped = async want => t.until(async () => !!(await t.state()).paused_jobs?.length === want, want ? '멈추지 않아요' : '이어 하지 않아요');
    await t.press(does('work-stop'));
    await stopped(true);
    await t.press(does('work-on'));
    await stopped(false);
    await t.sees(does('work-stop'));
    await t.press(ENTRY);
    await t.keys('Escape');
    await stopped(true);
    await t.write(ENTRY, '덧붙일 말');
    await t.sees(does('send'));
    await t.write(ENTRY, '');
    await t.sees(does('work-on'));
    await t.press('.thread-line .line-main');
    await t.press('.thread-line .rc-step >> text=이어서 하기');
    await stopped(false);
    await t.press('#rail ' + does('home'));
  });
}

async function keeping(t) {
  await t.check('쓰던 글: 다른 화면에 다녀와도, 다시 읽어도 그대로 있음', async () => {
    await t.write(ENTRY, '이어서 쓸 글');
    await t.press('#rail ' + does('memo'));
    await t.press('#rail ' + does('home'));
    await t.same(() => entry(t), '이어서 쓸 글', '다녀오니 글이 사라졌어요');
    await t.reload();
    await t.sees('#home-drop');
    await t.same(() => entry(t), '이어서 쓸 글', '다시 읽으니 글이 사라졌어요');
    await clear(t);
    await t.reload();
    await t.sees('#home-drop');
    await t.same(() => entry(t), '', '지운 글이 되살아났어요');
  });
  await t.check('스레드마다 쓰던 글은 따로: 홈의 글이 스레드에 섞이지 않음', async () => {
    await t.write(ENTRY, '홈에서 쓰던 글');
    const line = (await t.threads())[0];
    const go = async () => { await t.press('#rail ' + does('main')); await t.press('#tree ' + does('thread', { id: line.id })); };
    await go();
    await t.same(() => entry(t), '', '홈의 글이 스레드에 보여요');
    await t.write(ENTRY, '답장으로 쓰던 글');
    await t.press('#rail ' + does('home'));
    await t.same(() => entry(t), '홈에서 쓰던 글', '홈의 글이 바뀌었어요');
    await go();
    await t.same(() => entry(t), '답장으로 쓰던 글', '답장이 사라졌어요');
  });
}
