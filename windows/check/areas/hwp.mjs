// 한글 문서(hwp, hwpx): 결과로 나온 것과 대화에 띄운 것을 쪽 그림으로 미리 본다. 본보기 문서는 hwp/src/tests.rs 가 만든다.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { does } from '../hand.mjs';
import { drafts, open, view } from '../panel.mjs';

export const title = '한글 문서 미리 보기';
const sample = ext => readFileSync(new URL('../samples/급식 안내.' + ext, import.meta.url));
const WRONG = '깨진 문서.hwp', SORRY = '내려받아서 한글로 열어 주세요';

export async function run(t) {
  await t.start({ config: { ram_gate: false } });
  const make = (name, file, body) => ({ when: `\\[맡은 일\\] ${name}`, do: [{ write: file, base64: body.toString('base64') }, { end: `요약: ${name} 다 됐어요.\n파일: {file}` }] });
  t.acts([
    make('한글 문서 만들기', '급식 안내.hwp', sample('hwp')), make('새 한글 문서 만들기', '급식 안내.hwpx', sample('hwpx')), make('깨진 문서 만들기', WRONG, Buffer.from('한글 문서가 아니에요')),
    { when: '문서 셋', plan: ['한글 문서 만들기', '새 한글 문서 만들기', '깨진 문서 만들기'].map(title => ({ title, body: title })) },
    { when: '보여 줘', talk: '준비했어요.\n[보여주기] 작업실/drafts/학교 안내.hwp | 급식 안내' },
  ]);
  await view(t, 'expert');
  await t.post('/capture', { text: '문서 셋 만들기', from: 'windows' });
  const lines = await t.until(async () => { const all = await t.threads(); return all.length >= 3 && all.every(l => l.phase === 'new') && all; }, '맡긴 일이 다 끝나지 않아요', 60);
  const line = name => lines.find(l => l.title === name);
  await results(t, line);
  writeFileSync(join(drafts(t), '학교 안내.hwp'), sample('hwp'));
  await talked(t);
  await phone(t);
}

/// 틀 안에 쪽 그림이 그만큼 다 그려졌는지.
async function pages(t, frame, want) {
  const drawn = () => t.page.frameLocator(frame).locator('img').evaluateAll(l => l.filter(i => i.complete && i.naturalWidth > 0).length).catch(() => 0);
  await t.until(async () => (await drawn()) === want, `쪽 그림 ${want}장이 보이지 않아요`, 30);
}

async function results(t, line) {
  for (const [name, kind] of [['한글 문서 만들기', 'hwp'], ['새 한글 문서 만들기', 'hwpx']]) {
    await t.check(`결과로 나온 ${kind}: 그 자리에서 두 쪽이 모두 보임`, async () => {
      await open(t, line(name));
      await pages(t, '#output iframe', 2);
      const cover = '#messages .rc-body img[src*="preview=first"]';
      await t.until(() => t.page.locator(cover).first().evaluate(img => img.complete && img.naturalHeight > 500).catch(() => false), '대화에 첫 쪽이 보이지 않아요', 25);
      await t.press(cover);
      await pages(t, '.vw iframe', 2);
      for (const value of ['true', 'false']) {
        await t.press('.vw.on .vw-pin');
        await t.same(() => t.attr('.vw.on .vw-pin', 'aria-pressed'), value, '문서의 위치 표시가 바뀌지 않아요');
      }
      const saved = await t.download(() => t.press('.vw button:text-is("저장")'));
      if (!readFileSync(saved).equals(sample(kind))) throw Error('미리보기에서 저장한 문서가 달라요');
      await t.keys('Escape');
      await t.gone('.vw iframe');
      const file = await t.download(() => t.press('#messages a.rc-file[download]'));
      if (!readFileSync(file).equals(sample(kind))) throw Error('결과 문서와 받은 파일이 달라요');
    });
  }
  await t.check('열 수 없는 문서: 그렇다고 말하고, plop 은 멀쩡함', async () => {
    await open(t, line('깨진 문서 만들기'));
    await t.page.frameLocator('#output iframe').locator(`text=${SORRY}`).waitFor();
    await open(t, line('한글 문서 만들기'));
    await pages(t, '#output iframe', 2);
  });
}

async function talked(t) {
  await t.check('대화에 띄운 문서: 내려받으면 그 문서이고, 미리 보기를 누르면 크게 보임. 데스크톱과 화면 맞춤으로 오감', async () => {
    await t.press('#rail ' + does('home'));
    await t.write('#entry', '급식 안내 문서 보여 줘');
    await t.keys('Enter');
    await t.sees('#home-say .md-hangul .md-first', 30);
    const got = await t.download(() => t.press('#home-say .md-download'));
    if (!readFileSync(got).equals(sample('hwp'))) throw Error('받은 문서가 처음 것과 달라요');
    await t.press('#home-say .md-pdf-open');
    await pages(t, '.vw iframe', 2);
    const wide = () => t.page.frameLocator('.vw iframe').locator('body').evaluate(() => innerWidth), first = await wide();
    await t.press('.vw button:text-is("데스크톱")');
    await t.same(wide, 1024, '넓은 화면으로 그려지지 않아요');
    await t.press('.vw button:text-is("화면 맞춤")');
    await t.same(wide, first, '처음 너비로 돌아오지 않아요');
    await t.keys('Escape');
    await t.gone('.vw iframe');
  });
}

/// 아이폰 앱은 같은 주소에서 PDF 를 받아 제 창으로 연다.
async function phone(t) {
  await t.check('아이폰 앱이 여는 주소: 같은 문서를 PDF 로 줌', async () => {
    const said = (await t.state()).talk.flatMap(m => m.media || []).find(m => m.preview);
    const got = await fetch(t.plop.url + said.preview);
    const head = Buffer.from(await got.arrayBuffer()).subarray(0, 5).toString();
    if (got.headers.get('content-type') !== 'application/pdf' || head !== '%PDF-') throw Error('PDF 가 아니에요: ' + got.status);
  });
}
