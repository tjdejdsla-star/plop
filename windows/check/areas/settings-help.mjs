// 설정 › 도움말: 할 수 있는 것, 이번에 달라진 것, 단축키, 처음 안내 다시 보기, 의견 보내기, 누리집과 GitHub.
import { copied, open, row, s3, said } from '../settings.mjs';

export const title = '설정 › 도움말';

export async function run(t) {
  await t.start();
  await examples(t);
  await pages(t);
  await feedback(t);
  await star(t);
}

async function examples(t) {
  await t.check('할 수 있는 것: 보기를 누르면 홈의 입력칸에 그 글이 채워짐(보기 모두)', async () => {
    await open(t, 'help');
    await t.press(s3('hpcan'));
    await t.sees(s3('hpuse'));
    const count = await t.count(s3('hpuse'));
    for (let i = 0; i < count; i++) {
      if (i) await t.press(s3('hpcan'));
      const text = await t.attr(s3('hpuse'), 'data-v', i);
      await t.press(s3('hpuse'), { nth: i });
      await t.gone('.settings-pane');
      await t.same(() => t.page.inputValue('#entry'), text, '입력칸에 채워지지 않아요');
      await t.write('#entry', '');
      await open(t, 'help');
    }
  });
  await t.check('할 수 있는 것: 쓰던 글이 있으면 지우지 않고 아래에 더함', async () => {
    await t.keys('Escape');
    await t.write('#entry', '쓰던 글');
    await open(t, 'help');
    await t.press(s3('hpcan'));
    const text = await t.attr(s3('hpuse'), 'data-v');
    await t.press(s3('hpuse'));
    await t.same(() => t.page.inputValue('#entry'), `쓰던 글\n${text}`, '쓰던 글이 그대로 있지 않아요');
    await t.write('#entry', '');
  });
}

async function pages(t) {
  await t.check('할 수 있는 것·달라진 것: 왼쪽 위 도움말을 누르면 돌아옴', async () => {
    await open(t, 'help');
    for (const [open, name] of [['hpcan', '할 수 있는 것'], ['hpchg', '이번에 달라진 것']]) {
      await t.press(s3(open));
      await t.sees(`#wdS .s3h:text-is("${name}")`);
      await t.press(s3('hpback'));
      await t.sees('#wdS .s3h:text-is("도움말")');
    }
  });
  await t.check('설정의 줄을 누르는 사이 화면이 새로 그려져도: 헛눌리지 않음', async () => {
    await open(t, 'help');
    await t.find(s3('hpcan')).first().hover();
    await t.page.mouse.down();
    await t.find(s3('hpcan')).first().evaluate(e => e.replaceWith(e.cloneNode(true)));
    await t.page.mouse.up();
    await t.sees('#wdS .s3h:text-is("할 수 있는 것")');
    await t.press(s3('hpback'));
  });
  await t.check('이번에 달라진 것: 지금 판의 것이 보이고, 자세한 기록은 바깥 브라우저로 열림', async () => {
    await open(t, 'help');
    await t.press(s3('hpchg'));
    const text = await t.text('#wdS'), { version } = await t.get('/health');
    if (!text.includes(`plop ${version}`) || (await t.count('#wdS .s3chg .s3r')) < 1) throw Error(`지금 판(${version})의 것이 아니에요: ${text}`);
    if (/Mac/.test(text)) throw Error(`Mac 이야기가 남아 있어요: ${text}`);
    await t.outside(() => t.press('#wdS a:text-is("자세한 기록")'), /github\.com\/.+\/releases/);
  });
  await t.check('단축키: 누르면 단축키 안내가 보이고, 바깥을 누르거나 Esc 로 걷힘', async () => {
    for (const close of [() => t.press('#layer', { position: { x: 600, y: 60 } }), () => t.keys('Escape')]) {
      await open(t, 'help');
      await t.press(s3('hpkeys'));
      await t.sees('#layer .key-row');
      const keys = await t.text('#layer #dialog-body');
      if (!/Ctrl/.test(keys) || /[⌘⌥]/.test(keys)) throw Error(`윈도우 글쇠가 아니에요: ${keys}`);
      await close();
      await t.gone('#layer .key-row');
    }
  });
  await t.check('처음 안내 다시 보기: 안내가 열리고, X 로 닫으면 홈으로 돌아옴', async () => {
    await open(t, 'help');
    await t.press(s3('frreset'));
    await t.page.waitForURL(/\/welcome\//);
    await t.press('[data-a=leave]');
    await t.sees('#composer #entry', 20);
  });
  await t.check('누리집과 GitHub: 바깥 브라우저로 열림', async () => {
    await open(t, 'help');
    await t.outside(() => t.press('#wdS .s3foot a:text-is("누리집")'), /plop\./);
    await t.outside(() => t.press('#wdS .s3foot a:text-is("GitHub")'), /github\.com/);
  });
}

async function feedback(t) {
  const part = '#wdS .dspart:has([data-s3=dspart])';
  await t.check('의견 보내기: 보낼 내용을 덩어리마다 펼쳐 보고 접음', async () => {
    await open(t, 'help');
    await t.press(s3('dsopen'));
    await t.sees(part);
    for (let i = 0; i < await t.count(s3('dsx')); i++) {
      await t.press(s3('dsx'), { nth: i });
      await t.sees('#wdS .dspart.open .dsfull');
      await t.press(s3('dsx'), { nth: i });
      await t.gone('#wdS .dspart.open');
    }
  });
  await t.check('의견 보내기: 끈 덩어리는 복사한 글과 GitHub 글에 들어가지 않고, 켜면 다시 들어감', async () => {
    const link = () => t.attr('#wdS .dsact a', 'href'), name = '지금 문제';
    await t.press(`${part} [data-s3=dspart]`);
    await t.until(async () => !decodeURIComponent(await link()).includes(name), '끈 것이 보낼 글에 남아 있어요');
    await t.press(s3('dscopy'));
    await said(t, /복사했어요/);
    if ((await copied(t)).includes(name)) throw Error('끈 것이 복사한 글에 남아 있어요');
    await t.press(`${part} [data-s3=dspart]`);
    await t.until(async () => decodeURIComponent(await link()).includes(name), '다시 켠 것이 보낼 글에 없어요');
    await t.press(s3('dscopy'));
    await t.until(async () => (await copied(t)).includes(name), '다시 켠 것이 복사한 글에 없어요');
  });
  await t.check('의견 보내기: GitHub 에서 보내기는 바깥 브라우저로 새 글을 열고, 도움말로 돌아올 수 있음', async () => {
    await t.outside(() => t.press('#wdS .dsact a'), /github\.com/);
    await t.press(s3('hpback'));
    await t.sees(row('의견 보내기'));
  });
}

/// 끝난 일이 열이 넘으면 한 번 별을 부탁한다. 누르면 다시 묻지 않는다.
async function star(t) {
  await t.check('GitHub 에 별 주기: 일을 열 개 끝내면 한 번 부탁하고, 누르면 다시 부탁하지 않음', async () => {
    const five = Array.from({ length: 5 }, (_, i) => ({ title: `짧은 일 ${i + 1}` }));
    t.acts([{ when: '', plan: five, do: [{ end: '요약: 끝냈어요.\n파일: 없음' }] }]);
    for (const text of ['다섯 가지', '다섯 가지 더']) await t.post('/capture', { text, from: 'windows' });
    await t.until(async () => (await t.state()).done.length >= 10, '열 개가 끝나지 않아요', 120);
    await t.reload();
    await t.sees('#home-drop', 40);
    await t.page.evaluate(() => localStorage.removeItem('plopFrPhoneSaid'));
    // 잇기 안내는 홈에 있을 때 뜬다. 안내가 떠 있는 동안 도움말을 열어도 눌리는지 본다.
    await t.sees('#toast >> text=아이폰에서도 이어 볼 수 있어요', 20);
    await open(t, 'help');
    await t.sees(s3('hpstar'));
    await t.outside(() => t.press(s3('hpstar')), /github\.com/);
    await t.sees('#wdS .s3foot a:text-is("GitHub")');
    await t.reload();
    await open(t, 'help');
    await t.sees('#wdS .s3foot a:text-is("GitHub")');
  }, { seconds: 150 });
}
