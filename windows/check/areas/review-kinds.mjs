// 미리 보기: 결과의 꼴마다 제대로 보이는지. 웹 화면과 그림은 기기 크기, 위치 표시, 전후 비교까지.
import { readFileSync, readdirSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { does, WIN } from '../hand.mjs';
import { BLUE, drafts, open, reads, RED, settled, view } from '../panel.mjs';

export const title = '미리 보기';
const BAR = '#inspect-bar ', FOOT = '#inspect-footer ', PINS = '.plop-mark', NOTE = PINS + ' textarea';
const WEBM = 'GkXfo0AgQoaBAUL3gQFC8oEEQvOBCEKCQAR3ZWJtQoeBAkKFgQIYU4BnQI0VSalmQCgq17FAAw9CQE2AQAZ3aGFtbXlXQUAGd2hhbW15RIlACECPQAAAAAAAFlSua0AxrkAu14EBY8WBAZyBACK1nEADdW5khkAFVl9WUDglhohAA1ZQOIOBAeBABrCBCLqBCB9DtnVAIueBAKNAHIEAAIAwAQCdASoIAAgAAUAmJaQAA3AA/vz0AAA=';
const PAGE = '<!doctype html><meta charset="utf-8"><style>button{font-size:40px}</style><h1>가게 첫 화면</h1><button onclick="this.textContent=\'담았어요\'">장바구니에 담기</button>';
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="#3c78e6"/></svg>';
const PDF = `%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]/Contents 4 0 R>>endobj
4 0 obj<</Length 30>>stream
1 0 0 rg 0 0 300 200 re f     
endstream endobj
trailer<</Root 1 0 R>>
%%EOF`;

/// 소리 0.5초(8000Hz, 8비트, 조용함).
function wav() {
  const n = 4000, b = Buffer.alloc(44 + n, 128);
  b.write('RIFF', 0); b.writeUInt32LE(36 + n, 4); b.write('WAVEfmt ', 8);
  b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(8000, 24); b.writeUInt32LE(8000, 28);
  b.writeUInt16LE(1, 32); b.writeUInt16LE(8, 34); b.write('data', 36); b.writeUInt32LE(n, 40);
  return b.toString('base64');
}

/// 맡길 일의 이름과, 그 일이 만드는 결과 파일
const KINDS = {
  '가게 화면 만들기': { write: '가게.html', text: PAGE },
  '메뉴판 만들기': { write: '메뉴판.html', text: '<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="메뉴판.css"><h1>오늘의 메뉴</h1><script src="메뉴판.js"></script>' },
  '안내 글 쓰기': { write: '안내.txt', text: '첫 줄\n    들여 쓴 둘째 줄' },
  '비용 표 만들기': { write: '비용.csv', text: '무엇,얼마\n숙소,120000\n"식비, 간식",45000\n' },
  '설정 자료 만들기': { write: '설정.json', text: '{"이름":"가게","열림":true,"요일":["월","화"]}' },
  '표지 사진 만들기': { write: '표지.png', base64: RED },
  '간판 도안 그리기': { write: '도안.svg', text: SVG },
  '계약 문서 만들기': { write: '계약서.pdf', text: PDF },
  '안내 방송 녹음하기': { write: '안내방송.wav', base64: wav() },
  '짧은 영상 만들기': { write: '짧은영상.webm', base64: WEBM },
  '정산 엑셀 만들기': { write: '정산.xlsx', base64: Buffer.from('PK\x03\x04 정산').toString('base64') },
  '정리 코드 짜기': { write: '정리.py', text: 'print("안녕")\n' },
};

const LOST = '없는 파일 말하기', SHOTS = '설정 화면 고치기';

export async function run(t) {
  // 여러 점검이 함께 도는 기계에서는 램이 모자라 새 일이 기다린다. 여기서 볼 것이 아니다
  await t.start({ config: { ram_gate: false } });
  const job = (name, steps) => ({ when: `\\[맡은 일\\] ${name}`, do: steps });
  const kinds = Object.keys(KINDS), groups = [kinds.slice(0, 6), [...kinds.slice(6), LOST, SHOTS]];
  t.acts([
    { when: '천 원으로', do: [{ end: '요약: 천 원으로 바꿨어요.\n파일: 없음' }] },
    { when: '초록으로', do: [{ wait: 6 }, { end: '요약: 초록으로 바꿨어요.\n파일: 없음' }] },
    { when: '파랗게', do: [{ end: '요약: 파랗게 바꿨어요.\n파일: 없음' }] },
    { when: '제목을 더 크게', do: [KINDS['가게 화면 만들기'], { end: '요약: 제목을 키웠어요.\n파일: {file}' }] },
    ...groups.map((names, i) => ({ when: `${i + 1}번 묶음`, plan: names.map(title => ({ title, body: title })) })),
    ...kinds.map(name => job(name, [KINDS[name], { end: `${name} 결과예요.\n\n요약: ${name} 다 됐어요.\n파일: {file}` }])),
    job(LOST, [{ end: '요약: 만들었다고 했지만 없어요.\n파일: 작업실/drafts/어디에도-없음.md' }]),
    job(SHOTS, [
      { write: '전-목록.png', base64: RED }, { write: '후-목록.png', base64: BLUE }, { write: '전-설정.png', base64: RED }, { write: '후-설정.png', base64: BLUE },
      { end: '요약: 설정 화면을 고쳤어요.\n파일: 없음' }]),
    { when: /오래/, plan: { title: '오래 걸리는 일' }, do: [{ say: '[단계 1]\n만들고 있어요.' }, { wait: 8 }, { write: '늦은-글.md', text: '# 드디어 끝난 글' }, { end: '요약: 끝났어요.\n파일: {file}' }] },
    { when: /멈추는/, plan: { title: '멈추는 일' }, do: [{ fail: '파일을 만들 자리가 없어요' }] },
  ]);
  await view(t, 'expert');
  const lines = await makeAll(t, groups);
  await page(t, lines['가게 화면 만들기']);
  await parts(t, lines['메뉴판 만들기']);
  await words(t, lines);
  await media(t, lines);
  await files(t, lines);
  await shots(t, lines[SHOTS]);
  await spots(t, lines);
  await unfinished(t);
}

/// 한 줄이 여러 일로 나뉘게 맡기고, 모두 끝나면 이름으로 찾게 준다.
async function makeAll(t, groups) {
  for (const i of groups.keys()) await t.post('/capture', { text: `${i + 1}번 묶음으로 가게 자료 만들기`, from: 'windows' });
  const names = groups.flat();
  const done = async () => { const all = await t.threads(); return names.every(n => all.some(l => l.title === n && l.phase === 'new')) && all; };
  const all = await t.until(done, '맡긴 일이 다 끝나지 않아요', 60);
  return Object.fromEntries(all.map(l => [l.title, l]));
}

const inside = t => t.page.frameLocator('#output iframe');
/// 줄여 그린 다른 자리의 화면이라 Playwright 는 윈도우에서 누를 곳을 잘못 셈한다. 보이는 자리를 마우스로 누른다.
async function pressInside(t, what) {
  const frame = await t.page.locator('#output iframe').boundingBox();
  const spot = await inside(t).locator(what).evaluate(b => { const r = b.getBoundingClientRect(); return [(r.x + r.width / 2) / innerWidth, (r.y + r.height / 2) / innerHeight]; });
  await t.page.mouse.click(frame.x + frame.width * spot[0], frame.y + frame.height * spot[1]);
}

/// 눌러 볼 수 있는 웹 화면.
// 미리보기를 만들 수 있는 기기에서는 사진, 그 밖에는 이름과 열기 단추가 나온다.
// 검토 창과 크게 보기 모두 실제 문서가 열린 뒤에만 다음 동작으로 넘어간다.
const pageCard = '#messages .rc :is(.rc-file, .rt-page)';
// 같은 마우스 누름을 전달하는 도중 노드를 교체한다. 대화가 새로 그려져도
// 클릭은 한 번만 일어나고, 다른 자료라면 한 번도 일어나지 않아야 한다.
async function redrawOnPress(t, other) {
  const row = t.find(pageCard).first();
  await row.hover();
  await row.evaluate((el, other) => {
    const events = new AbortController();
    const probe = window.fileTapTest = { events, replaced: false, clicks: 0 };
    const match = 'button.rc-file[data-preview-src],button.rt-page[data-preview-src]';
    const root = el.getRootNode();
    // 결과가 도착하며 그리기 직전에 버튼이 바뀌어도, 실제로 누른 버튼에 적용한다.
    root.addEventListener('pointerdown', e => {
      const b = e.target.closest(match);
      if (!b || !b.closest('#messages .rc')) return;
      const next = b.cloneNode(true);
      next.onclick = b.onclick;
      if (other) next.dataset.previewSrc += '?other=1';
      probe.replaced = true;
      b.replaceWith(next);
    }, { capture: true, once: true, signal: events.signal });
    window.addEventListener('click', e => {
      if (e.composedPath().some(n => n.matches?.(match))) probe.clicks++;
    }, { capture: true, signal: events.signal });
  }, other);
  // 실제 클릭을 한 번에 보내 원격 실행 도중 길게 누른 것으로 바뀌지 않게 한다.
  try {
    await row.click();
    await t.page.waitForTimeout(260);
    const tap = await t.page.evaluate(() => {
      const { replaced, clicks } = window.fileTapTest;
      return { replaced, clicks };
    });
    if (!tap.replaced || tap.clicks !== (other ? 0 : 1)) throw Error(`결과 단추 다시 그리기 ${JSON.stringify(tap)}`);
  } finally {
    await t.page.evaluate(() => { window.fileTapTest.events.abort(); delete window.fileTapTest; });
  }
}
async function openedPage(t) {
  const panel = '#output iframe', large = '.vw.on iframe';
  await t.sees(`${panel}, ${large}`);
  const full = await t.count(large);
  await t.sees(t.page.frameLocator(full ? large : panel).getByText('가게 첫 화면'));
  if (full) {
    await t.press('.vw.on .vw-x');
    await t.gone('.vw.on');
  }
}
async function page(t, line) {
  await t.check('웹 화면 결과: 그 자리에서 열리고, 안의 단추도 눌림', async () => {
    await open(t, line);
    await inside(t).locator('h1 >> text=가게 첫 화면').waitFor();
    await pressInside(t, 'button');
    await inside(t).locator('button >> text=담았어요').waitFor();
  });
  for (const [key, name, w, h] of [['tablet', '태블릿', 820, 1180], ['desktop', '데스크톱', 1440, 900], ['phone', '휴대폰', 390, 844]]) {
    await t.check(`화면 크기 ${name}: ${w} × ${h} 로 바뀜`, async () => {
      await open(t, line);
      await t.press(FOOT + does('device-size'));
      await t.press('.sheet ' + does('resize-preview', { key }));
      async function checkSize() {
        await t.same(() => t.text(FOOT + does('device-size')), name, '선택한 기기 이름이 달라요');
        await t.same(() => inside(t).locator('body').evaluate(() => innerWidth), w, '안의 화면 너비가 달라요');
        await t.same(() => inside(t).locator('body').evaluate(() => innerHeight), h, '안의 화면 높이가 달라요');
        const box = await t.find('#output .device').boundingBox(), out = await t.find('#output').boundingBox();
        if (box.width > out.width || box.height > out.height + 1) throw Error('미리 보기가 검토 창 밖으로 나가요');
      }
      // 좁은 검토 창에는 기기 이름만 나온다. 넓힌 뒤 숫자와 실제 화면을 다시 대조한다.
      await checkSize();
      try {
        await t.size(1500, 900);
        await t.sees(`#metrics >> text=${w} × ${h}`);
        await checkSize();
      } finally {
        await t.size(t.plop.width, t.plop.height);
      }
    });
  }
  await t.check('위치 표시: 고칠 곳을 누르면 곁에 쓰는 칸이 뜨고, 보내면 AI 가 그 자리를 받고 말풍선에도 남음', async () => {
    await open(t, line);
    await inside(t).locator('h1').waitFor();
    await t.press(FOOT + does('locate'));
    await pressInside(t, 'h1');
    await t.sees(NOTE);
    await t.page.keyboard.type('제목을 더 크게 해 줘');
    await t.press(PINS + ' .send');
    await t.heard('표시 1: 화면', '가게.html, “가게 첫 화면”', '제목을 더 크게 해 줘');
    await t.sees('#messages .user .marked >> text=가게 첫 화면');
    await settled(t, line);
    await t.sees('#messages >> text=제목을 키웠어요');   // 새 카드가 들어서며 앞 카드가 접혀 자리가 밀린다
    await t.press('#inspect-tabs ' + does('inspect-tab', { tab: 'files' }));
    await t.press(pageCard);
    await openedPage(t);
  });
  await t.check('결과 카드의 파일을 누르는 사이 카드가 새로 그려져도: 헛눌리지 않고 결과가 열림', async () => {
    await t.press('#inspect-tabs ' + does('inspect-tab', { tab: 'files' }));
    await t.gone('#output iframe, .vw.on iframe');
    await redrawOnPress(t, false);
    await openedPage(t);
  });
  await t.check('눌렀다가 뗄 때 같은 자리에 다른 파일이 오면 열지 않음', async () => {
    await t.press('#inspect-tabs ' + does('inspect-tab', { tab: 'files' }));
    await t.gone('#output iframe, .vw.on iframe');
    await redrawOnPress(t, true);
    await t.gone('#output iframe, .vw.on iframe');
    await t.sees('#inspect-tabs ' + does('inspect-tab', { tab: 'files' }) + '[aria-pressed=true]');
  });
  // 앞의 미리보기가 실패해도 남은 자료 점검을 가리지 않게 한다.
  if (await t.count('.vw.on .vw-x')) await t.press('.vw.on .vw-x');
  await t.check('위치 표시: Esc 로 그만둠', async () => {
    const on = () => t.attr(FOOT + does('locate'), 'aria-pressed');
    await open(t, line);
    await t.press(FOOT + does('locate'));
    await t.same(on, 'true', '켜지지 않아요');
    await t.keys('Escape');
    await t.same(on, 'false', '그만두어지지 않아요');
  });
}

async function parts(t, line) {
  await t.check('파일이 여럿인 웹 화면: 곁의 모양 파일과 움직임 파일까지 그려짐', async () => {
    const page = readdirSync(drafts(t)).find(n => n.endsWith('메뉴판.html'));
    writeFileSync(join(drafts(t), '메뉴판.css'), 'h1{color:rgb(200, 0, 0)}');
    writeFileSync(join(drafts(t), '메뉴판.js'), 'document.querySelector("h1").textContent += " 셋"');
    if (!page) throw Error('만든 화면이 없어요');
    await open(t, line);
    await t.press(BAR + does('reload-panel'));
    const head = t.page.frameLocator('#output iframe').locator('h1 >> text=오늘의 메뉴 셋');
    await head.waitFor().catch(async e => {
      if (!t.short.length) throw e;   // 윈도우가 이을 자리를 못 주어 깨진 채 멈췄으면, 사람처럼 한 번 더 불러온다
      await t.press(BAR + does('reload-panel'));
      await head.waitFor();
    });
    await t.same(() => head.evaluate(h => getComputedStyle(h).color), 'rgb(200, 0, 0)', '모양 파일이 먹지 않았어요');
  });
}

async function words(t, lines) {
  await t.check('글 파일(txt): 줄과 들여쓰기가 그대로 보임', async () => {
    await open(t, lines['안내 글 쓰기']);
    await t.same(() => t.text('#output pre'), KINDS['안내 글 쓰기'].text, '글이 달라요');
  });
  await t.check('표 파일(csv): 칸이 나뉜 표로 보임', async () => {
    await open(t, lines['비용 표 만들기']);
    await t.sees('#output table >> text=숙소');
    const cells = await t.page.locator('#output td').allInnerTexts();
    if (!cells.some(c => c.trim() === '식비, 간식')) throw Error('따옴표 안의 쉼표에서 칸이 갈라져요: ' + cells.join(' | '));
  });
  await t.check('자료 파일(json): 줄을 나눠 읽기 좋게 보임', async () => {
    await open(t, lines['설정 자료 만들기']);
    await reads(t, '/"열림": true/');
  });
}

async function media(t, lines) {
  const drawn = () => t.page.locator('#output img').evaluate(i => i.complete && i.naturalWidth);
  await t.check('그림(png): 그림이 보이고, 결과의 그림을 눌러도 크게 보임', async () => {
    const big = '.vw.on img';
    await open(t, lines['표지 사진 만들기']);
    await t.same(drawn, 39, '그림이 그려지지 않아요');
    await t.press('#messages .rc .rt-pics .rt-it');
    await t.until(() => t.page.locator(big).evaluateAll(l => l.some(i => i.naturalWidth === 39)), '결과의 그림을 눌러도 크게 보이지 않아요');
    await t.keys('Escape');
    await t.gone(big);
  });
  await t.check('그림(svg): 그림이 보임', async () => {
    await open(t, lines['간판 도안 그리기']);
    // Mac은 SVG를 긴 변 1600의 PNG로 그려 보내고 Windows는 원본을 브라우저가 그린다.
    const size = process.platform === 'darwin' ? [1600, 1067] : [300, 200];
    await t.same(drawn, size[0], '그림이 그려지지 않아요');
    await t.same(() => t.find('#output img').evaluate(im => im.naturalHeight), size[1], '세로 길이가 달라요');
  });
  await t.check('PDF 문서: 문서 보는 칸이 열림', async () => {
    await open(t, lines['계약 문서 만들기']);
    await t.sees('#output iframe.pdf');
  });
  // 리눅스의 창 없는 Chromium 에는 PDF 보기가 없어 진짜 창에서만 본다. 그 문서는 온통 빨갛다
  if (WIN) await t.check('PDF 문서: 결과의 파일을 누르면 옆 칸이 열리고 문서가 그려짐', async () => {
    await open(t, lines['안내 글 쓰기']);
    await t.press('#tree ' + does('thread', { id: lines['계약 문서 만들기'].id }));   // 다른 스레드로 옮기면 옆 칸은 접힌다
    await t.gone('#inspect');
    await t.sees('#messages .rc-file:has-text("계약서")');
    const share = await t.redAlone('#messages .rc-file', 20);
    if (share < 0.02) throw Error(`문서가 그려지지 않아요 (창의 ${(share * 100).toFixed(1)}%)`);
    await t.sees('#output iframe.pdf');
  });
  for (const [name, tag] of [['안내 방송 녹음하기', 'audio'], ['짧은 영상 만들기', 'video']]) {
    await t.check(`${tag === 'audio' ? '소리' : '영상'}: 재생하는 칸이 나오고 파일을 읽음`, async () => {
      await open(t, lines[name]);
      await t.sees(`#output ${tag}[controls]`);
      await t.until(() => t.page.locator('#output ' + tag).evaluate(m => m.readyState > 0 && !m.error), '파일을 읽지 못해요');
      if (tag === 'video') {
        const card = '#messages .md-vid';
        const play = card + ' .md-film-open', tile = '#messages .rt-visual[aria-label$="틀기"]';
        await t.sees(play + ', ' + tile);
        if (await t.count(play)) {
          await t.press(play);
          await t.until(() => t.find(card + ' video').first().evaluate(v => (v.currentTime > 0 || v.ended) && !v.error), '결과 카드에서 재생되지 않아요');
          await t.press(card + ' .md-big');
        } else {
          await t.press(tile);
        }
        await t.sees('.vw.on video[controls]');
        await t.until(() => t.find('.vw.on video').first().evaluate(v => v.readyState > 0 && !v.error), '크게 본 영상이 열리지 않아요');
        await t.keys('Escape');
        await t.gone('.vw.on');
      }
    });
  }
}

/// 여기서 열어 보일 수 없는 파일과, 있다고 했지만 없는 파일.
async function files(t, lines) {
  await t.check('엑셀처럼 여기서 못 여는 파일: 무슨 파일인지와 내려받기가 나오고, 받은 것이 결과와 같음', async () => {
    await open(t, lines['정산 엑셀 만들기']);
    await t.sees(BAR + '.select >> text=엑셀 표');
    await reads(t, '여기서는 미리 볼 수 없어요');
    for (const link of ['#output a[download]', '#messages a.rc-file']) {
      const got = await t.download(() => t.press(link));
      if (!/정산\.xlsx$/.test(got)) throw Error('이름이 달라요: ' + got);
      if (readFileSync(got).toString('base64') !== KINDS['정산 엑셀 만들기'].base64) throw Error('받은 파일이 달라요');
    }
  });
  await t.check('코드 파일: 쓴 코드가 그대로 보임', async () => {
    await open(t, lines['정리 코드 짜기']);
    await reads(t, 'print("안녕")');
  });
  await t.check('있다고 한 파일이 없을 때: 없다고 알리고, 작업 설명 보기를 누르면 결과 말이 보임', async () => {
    await open(t, lines[LOST]);
    await reads(t, '따로 만든 파일은 없어요');
    await t.press('#output ' + does('select-output'));
    await reads(t, '/만들었다고 했지만 없어요/');
  });
  await t.check('결과 파일을 지운 뒤 다시 불러오기: 깨진 칸 대신 없다고 알리고, 결과 말을 볼 수 있음', async () => {
    await open(t, lines['안내 글 쓰기']);
    unlinkSync(join(drafts(t), readdirSync(drafts(t)).find(n => n.endsWith('안내.txt'))));
    await t.press(BAR + does('reload-panel'));
    await t.press('#output ' + does('select-output'));
    await reads(t, '/안내 글 쓰기 (결과예요|다 됐어요)/');
  }, { fine: /404/ });
}

/// 고친 화면의 앞과 뒤.
async function shots(t, line) {
  const names = () => t.page.locator('#output .device-wrap b').allInnerTexts();
  await t.check('고친 화면: 고친 뒤의 화면이 보이고, 전후 비교를 누르면 앞뒤가 나란히 보임', async () => {
    await open(t, line);
    await t.sees(BAR + '.select >> text=수정 후');
    await t.press(FOOT + does('compare'));
    await t.same(async () => (await names()).join(), '수정 전,수정 후', '앞뒤가 나란히 보이지 않아요');
    await t.until(() => t.page.locator('#output img').evaluateAll(l => l.length === 2 && l.every(i => i.naturalWidth) && l[0].src !== l[1].src), '그림이 그려지지 않아요');
    await t.press(FOOT + does('compare'));
    await t.sees(BAR + '.select >> text=수정 후');
    await t.same(() => t.count('#output img'), 1, '비교가 꺼지지 않아요');
  });
  await t.check('고친 화면이 여럿: 화살표로 다음 화면과 앞 화면을 오감', async () => {
    await open(t, line);
    const src = () => t.page.locator('#output img').getAttribute('src'), first = await src();
    await t.sees(BAR + '.turns >> text=1 / 2');
    await t.press(BAR + '[title="다음 결과물"]');
    await t.sees(BAR + '.turns >> text=2 / 2');
    if (await src() === first) throw Error('그림이 바뀌지 않아요');
    await t.press(BAR + '[title="이전 결과물"]');
    await t.same(src, first, '처음 화면으로 돌아오지 않아요');
  });
}

/// 글과 그림에 찍기.
async function spots(t, lines) {
  const pins = PINS + ' .pin:not(.sent)';
  const count = n => t.until(async () => await t.count(pins) === n, `점이 ${n}개가 아니에요`);
  await t.check('위치 표시, 글: 누를 때마다 점이 늘고, 지우기로 하나씩 거두고, 한꺼번에 보냄', async () => {
    await open(t, lines['비용 표 만들기']);
    await t.press(FOOT + does('locate'));
    await t.press('#output td >> text=숙소', { clickCount: 2 });   // 두 번 눌러도 점은 하나
    await t.press('#output td >> text=120000');
    await count(2);
    await t.press(PINS + ' .bin');
    await count(1);
    await t.press('#output th >> text=얼마');
    await t.page.keyboard.type('천 원으로 바꿔 줘');
    await t.press(pins, { nth: 0 });
    await t.same(() => t.page.inputValue(NOTE), '', '점마다 따로 적히지 않아요');
    await t.press(PINS + ' .send >> text=2곳 보내기');
    await t.heard('표시 1: 글', '“숙소”', '“얼마”', '천 원으로 바꿔 줘');
    await settled(t, lines['비용 표 만들기']);
  });
  await t.check('위치 표시를 켜지 않고 글을 끌어 고르기: "여기 고치기"가 뜨고, 고른 글에 쓰는 칸이 붙음', async () => {
    await open(t, lines['정리 코드 짜기']);
    await t.press('#output >> text=print', { clickCount: 3 });
    await t.press(PINS + ' .ask');
    await t.sees(NOTE);
    await t.keys('Escape');
    await count(0);
  });
  await t.check('위치 표시, 그림: 찍은 둘레의 사진이 AI 와 말풍선에 감', async () => {
    await open(t, lines['표지 사진 만들기']);
    await t.press(FOOT + does('locate'));
    // 폭이 홀수인 작은 그림의 한가운데를 누르면 브라우저가 픽셀을 반올림할 수 있다.
    // 보이는 그림 안에서 실제 누른 위치를 재고 AI에 보낸 백분율과 비교한다.
    const image = t.find('#output .device img').first();
    await image.evaluate(im => im.ownerDocument.defaultView.addEventListener('click', e => {
      const b = im.getBoundingClientRect(), k = Math.min(b.width / im.naturalWidth, b.height / im.naturalHeight);
      const w = im.naturalWidth * k, h = im.naturalHeight * k;
      const percent = v => Math.round(Number(v.toFixed(4)) * 100);
      im.dataset.where = [percent((e.clientX - b.left - (b.width - w) / 2) / w),
                          percent((e.clientY - b.top - (b.height - h) / 2) / h)].join(',');
    }, { once: true, capture: true }));
    await t.press(image);
    const [x, y] = (await image.getAttribute('data-where') || '').split(',').map(Number);
    if (![x, y].every(n => Math.abs(n - 50) <= 2)) throw Error('그림의 한가운데에 닿지 않았어요');
    await t.page.keyboard.type('파랗게 바꿔 줘');
    await t.keys('Enter');
    await t.heard('표시 1: 그림', `왼쪽에서 ${x}% 위에서 ${y}%`, '- 사진: ', '파랗게 바꿔 줘');
    await t.until(() => t.page.locator('#messages .marked img').evaluateAll(l => l.some(i => i.naturalWidth === 640)), '말풍선에 사진이 없어요');
    await settled(t, lines['표지 사진 만들기']);
  });
  await t.check('위치 표시, 크게 본 그림: 찍어 보내면 대화로 돌아오고, 고치는 동안에도 앞 결과의 그림이 크게 보임', async () => {
    await open(t, lines['간판 도안 그리기']);
    await t.press('#messages .rc .rt-pics .rt-it');
    await t.press('.vw.on .vw-pin');
    await t.press('.vw.on .vw-z');
    await t.page.keyboard.type('잘못 눌렀어요');
    await t.press('.vw.on .plop-mark .bin');
    await t.press('.vw.on .vw-z');
    await t.page.keyboard.type('초록으로 바꿔 줘');
    await t.press('.vw.on .plop-mark .send');
    await t.heard('표시 1: 그림', '초록으로 바꿔 줘');
    await t.gone('.vw.on');
    await t.sees('#messages .user .marked >> text=초록으로 바꿔 줘');
    await t.press('#messages [data-rc^="pic:"]');   // 이어 고치는 동안 앞 결과의 그림
    await t.sees('.vw.on img');
    await t.keys('Escape');
    await t.gone('.vw.on');
    await settled(t, lines['간판 도안 그리기']);
  });
}

/// 아직 끝나지 않았거나 멈춘 일.
async function unfinished(t) {
  await t.check('하는 중인 일: 기다린다고 보이고, 끝나면 결과가 저절로 나타남', async () => {
    const line = await t.give('오래 걸리는 일', { want: 'run' });
    await open(t, line);
    await reads(t, '/결과 대기 중/');
    await reads(t, '/드디어 끝난 글/', 30);
  });
  await t.check('멈춘 일: 멈췄다고 보이고, 세부 내용에서 까닭을 볼 수 있음', async () => {
    const line = await t.give('멈추는 일', { want: 'me' });
    await open(t, line);
    await reads(t, '아직 결과가 없어요');
    await t.sees('#inspect-now >> text=상태');
    await t.press(FOOT + does('details'));
    await t.sees('.sheet >> text=자리가 없어요');
    await t.keys('Escape');
  });
}
