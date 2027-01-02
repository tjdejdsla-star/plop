// plop 하나를 빈 자료로 켜고 끈다. 윈도우에서는 깔린 plop.exe 의 진짜 창에 붙고, 다른 곳에서는 몸통(plop-core)을 Chromium 으로 연다.
import { execFileSync, spawn } from 'node:child_process';
import { createRequire } from 'node:module';
import { chmodSync, copyFileSync, existsSync, mkdirSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(import.meta.url)(process.env.PW || 'playwright');
const HERE = dirname(fileURLToPath(import.meta.url));
/// 창 안의 화면(WebView2)에 붙는 자리. run.ps1 이 정책에 같은 번호를 적어 둔다.
const DEVTOOLS = 'http://127.0.0.1:9333';
export const WIN = process.platform === 'win32';
/// 윈도우가 아닌 데서 쓸 시간대
const ZONE = 'Asia/Seoul';
/// 화면이 보는 지금 몇 시. 점검을 돌리는 기계의 시간대와 다를 수 있다.
export const hour = () => WIN ? new Date().getHours() : +new Date().toLocaleString('en-GB', { timeZone: ZONE, hour: '2-digit' });
export const sunday = () => new Date().toLocaleString('en-GB', { ...(WIN ? {} : { timeZone: ZONE }), weekday: 'short' }) === 'Sun';
export const nap = ms => new Promise(ok => setTimeout(ok, ms));
/// 기다릴 때의 1초. 바쁜 기계에서는 PLOP_CHECK_SLOW=3 처럼 늘린다. 보는 것은 그대로고 기다려 주는 시간만 다르다.
export const SECOND = 1000 * (Number(process.env.PLOP_CHECK_SLOW) || 1);

/// 될 때까지 되풀이해 묻는다. 마지막까지 안 되면 why 로 멈춘다.
export async function until(ask, why, seconds = 10) {
  for (const end = Date.now() + seconds * SECOND; ;) {
    const got = await ask();
    if (got) return got;
    if (Date.now() > end) throw Error(typeof why === 'function' ? why() : why);
    await nap(80);
  }
}

/// PowerShell 이 켜지다 제풀에 죽으면(번역해 돌리는 Arm 기계에서 드물게) 한 번만 다시 부른다.
function shell(file, ...args) {
  const call = () => execFileSync('pwsh', ['-NoProfile', '-File', join(HERE, file), ...args.map(String)], { encoding: 'utf8' });
  try {
    return call();
  } catch (e) {
    if (!/Internal CLR error|^Unhandled exception\. System\./m.test(e.stderr)) throw e;
    return call();
  }
}

export class Plop {
  constructor({ exe, port, box, width = 1180, height = 780 }) {
    Object.assign(this, { exe, port, box, width, height, url: `http://127.0.0.1:${port}` });
    this.data = join(box, 'data');
    this.work = join(box, 'work');
    this.acts = join(box, 'acts.json');
  }

  /// 창 없이 몸통만 켠다. 이 plop 이 연결할 다른 컴퓨터 노릇을 한다.
  async beside(config) {
    this.fresh(config);
    if (WIN) {   // --quit 은 같은 실행 파일로 도는 것을 모두 끈다. 다른 컴퓨터까지 꺼지지 않게 파일을 따로 둔다
      copyFileSync(this.exe, join(this.box, 'plop.exe'));
      this.exe = join(this.box, 'plop.exe');
    }
    await this.wake();
    await this.post('/firstrun', { folders: [], perm: 'basic', awake: true });
  }

  /// 켠다. guide 가 참이면 처음 안내부터, 아니면 안내를 끝낸 사람의 plop 이다. tour 가 참이면 홈에서 한 번 나오는 안내도 나온다.
  async start({ guide = false, tour = guide, config = {}, env = {} } = {}) {
    this.fresh(config, env);
    await this.wake();
    if (!guide) await this.post('/firstrun', { folders: [], perm: 'basic', awake: true });
    await this.open(tour);
  }

  /// 자료를 비우고 새로 시작한다.
  fresh(config = {}, env = {}) {
    rmSync(this.box, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
    for (const dir of [this.data, this.work, join(this.box, 'home')]) mkdirSync(dir, { recursive: true });
    writeFileSync(join(this.data, 'config.json'), JSON.stringify({ lang: 'ko', suggest: { on: false }, ...config }));   // 매일 자료를 찾는 때(아침 7시 30분)에 점검이 돌면 누르기 전에 목록이 찬다
    writeFileSync(this.acts, '[]');
    this.env = { ...process.env, ...this.own(), ...env };
  }

  /// 이 plop 만의 자리와, AI 노릇을 할 것. 깔려 있는 다른 AI 와 GitHub 도구는 못 찾게 한다: 기계마다 결과가 달라지지 않게.
  own() {
    const actor = join(HERE, 'acted.py'), claude = WIN ? join(this.box, 'claude.cmd') : actor, none = join(this.box, 'none');
    mkdirSync(this.box, { recursive: true });   // 켜기 전에 물어보는 점검도 있다
    if (WIN) writeFileSync(claude, `@python "${actor}" %*\r\n`);
    else chmodSync(actor, 0o755);
    return {
      PLOP_DATA: this.data, PLOP_WORK_DIR: this.work, PLOP_SERVER_PORT: String(this.port), PLOP_SIGNALS: '0', PYTHONUTF8: '1',
      PLOP_ACTS: this.acts, PLOP_CLAUDE: claude, PLOP_CODEX: none, PLOP_AGY: none, PLOP_GH: none,
      ...(!WIN && { HOME: join(this.box, 'home'), LANG: 'ko_KR.UTF-8', TZ: ZONE }),   // 화면과 몸통의 오늘이 같아야 한다
    };
  }

  /// 몸통을 켜고 답할 때까지 기다린다. 창은 아직 없다. 같은 문에 먼저 켜진 plop 이 있으면 그것을 눌러 보게 되니 멈춘다.
  async wake() {
    const answers = () => fetch(this.url + '/health').then(r => r.ok, () => false);
    await until(async () => !(await answers()), `${this.port} 문에 다른 plop 이 이미 켜져 있어요`, 10);
    const out = openSync(join(this.box, 'out.txt'), 'a');
    this.body = spawn(this.exe, WIN ? ['--tray'] : [], { env: this.env, stdio: ['ignore', out, out], detached: WIN });
    this.body.unref();
    await until(answers, 'plop 이 켜지지 않아요', 40);
  }

  /// 창을 열고 붙는다. 눈(seen.js)은 화면보다 먼저 들어가야 해서, 이미 뜬 창은 한 번 다시 읽는다.
  async open(tour) {
    if (WIN) {
      spawn(this.exe, [], { env: this.env, stdio: 'ignore', detached: true }).unref();
      await until(() => fetch(DEVTOOLS + '/json/version').then(r => r.ok, () => false), '창의 화면이 뜨지 않아요', 60);
      await this.attach(tour);
      await this.size(this.width, this.height);
      await this.page.evaluate(() => addEventListener('pagehide', () => localStorage.clear()));   // 먼저 비우면 다시 읽기 전에 안내가 뜨고, 이미 본 것으로 적힌다
      await this.page.reload();
    } else {
      this.browser = await chromium.launch({ env: { ...process.env, LANG: 'C.UTF-8' } });   // 한글 이름의 파일을 여는 데 든다
      this.context = await this.browser.newContext({
        viewport: { width: this.width, height: this.height }, locale: 'ko-KR', timezoneId: ZONE, permissions: ['clipboard-read', 'clipboard-write', 'microphone'],
      });
      await this.eyes(tour);
      this.page = await this.context.newPage();
      await this.page.goto(this.url);
    }
    this.page.setDefaultTimeout(8 * SECOND);
  }

  /// 이미 뜬 창의 화면에 붙는다.
  async attach(tour) {
    this.browser = await chromium.connectOverCDP(DEVTOOLS);
    this.context = this.browser.contexts()[0];
    this.page = await until(() => this.context.pages().find(p => p.url().startsWith(this.url)), '창에 plop 의 화면이 없어요', 30);
    await this.eyes(tour);
    this.page.setDefaultTimeout(8 * SECOND);
  }

  /// 별도 브라우저에서 작업실 또는 휴대폰 화면을 연다.
  async browserPage(options) {
    this.far ??= await chromium.launch({ channel: WIN ? 'msedge' : undefined });
    return this.far.newPage({ locale: 'ko-KR', ...options });
  }

  async phone() {
    return this.browserPage({ viewport: { width: 390, height: 760 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
  }

  /// 도구를 떼어 내고 바탕 화면으로 창을 본 뒤 다시 붙는다. 새빨간 것이 창에서 차지하는 몫을 준다.
  async redAlone(seconds) {
    await this.browser.close();
    try {
      return Number(shell('window.ps1', '-Red', seconds));
    } finally {
      await this.attach(false);
    }
  }

  /// 윈도우 방화벽이 묻는 창에 허용을 누르고, 방화벽이 plop 을 어떻게 하는지 준다(Allow, Block). 창이 남아 있으면 빈 글.
  allowed() { return shell('window.ps1', '-Allow').trim(); }

  /// 화면을 보고 있다는 표시에서 끊기를 누르고, 거기 적혀 있던 글을 준다.
  cut() { return shell('window.ps1', '-Cut').trim(); }

  async eyes(tour, context = this.context) {
    await context.addInitScript({ path: join(HERE, 'seen.js') });
    if (!tour) await context.addInitScript(() => top === self && localStorage.setItem('plop.desktop.1.tour', '1'));
  }

  async stop() {
    await this.far?.close().catch(() => {});
    await this.browser?.close().catch(() => {});
    if (WIN) execFileSync(this.exe, ['--quit'], { env: this.env });
    else this.body.kill();
    await until(() => fetch(this.url + '/health').then(() => false, () => true), 'plop 이 꺼지지 않아요', 20);
  }

  /// 창은 두고 몸통만 끈다. 다시 켤 때는 wake(). 윈도우는 몸통을 끄면 창도 닫혀서 쓸 수 없다.
  async rest() {
    this.body.kill();
    await until(() => fetch(this.url + '/health').then(() => false, () => true), 'plop 이 꺼지지 않아요', 20);
  }

  /// 창 크기. 윈도우에서는 진짜 창을 바꾼다(테두리까지 센 크기).
  async size(width, height) {
    if (WIN) shell('window.ps1', '-Width', width, '-Height', height);
    else await this.page.setViewportSize({ width, height });
  }

  /// how 를 하는 동안 바깥 브라우저로 열린 주소. want 에 맞는 것이 없으면 멈춘다.
  async outside(how, want) {
    if (WIN) {
      for (const last of [false, true]) {
        shell('window.ps1', '-Close');
        await how();
        const at = shell('window.ps1', '-Opened', want.source).trim();
        if (at === 'taken' && !last) continue;   // 닫은 사이 윈도우가 브라우저를 미리 켜 두면 주소가 그리로 넘어가 보이지 않는다. 한 번 더 해 본다
        return at && at !== 'taken' ? at : Promise.reject(Error(`브라우저로 열리지 않았어요: ${want}`));
      }
    }
    const far = url => want.test(url.href) && !url.href.startsWith(this.url);
    await this.context.route(far, r => r.fulfill({ contentType: 'text/html', body: '' }));   // 인터넷에는 닿지 않고 주소만 본다
    const [fresh] = await Promise.all([this.context.waitForEvent('page', { timeout: 8 * SECOND }), how()]);
    await fresh.waitForURL(want, { waitUntil: 'commit' }).catch(() => {});
    const at = fresh.url();
    await fresh.close();
    await this.context.unroute(far);
    if (!want.test(at)) throw Error(`다른 주소가 열렸어요: ${at}`);
    return at;
  }

  /// how 를 하는 동안 받은 파일의 자리. 화면에 붙어 있는 동안은 Playwright 가 받는 것을 가로채, 다운로드 폴더에 놓이는지는 shell/4-window.ps1 이 본다.
  async download(how) {
    const [got] = await Promise.all([this.page.waitForEvent('download', { timeout: 15 * SECOND }).catch(() => { throw Error('받은 파일이 없어요'); }), how()]);
    const to = join(this.box, 'got', got.suggestedFilename());
    await got.saveAs(to);
    return to;
  }

  // ---- 화면을 거치지 않고 묻기. 눌러서 바뀐 것이 정말 몸통에 닿았는지 본다
  async ask(path, how = {}) {
    const send = () => fetch(this.url + path, { ...how, headers: { 'Content-Type': 'application/json', 'X-Plop-Settings': 'direct' } });
    let r;
    for (const end = Date.now() + 10 * SECOND; !r;) r = await send().catch(async e => {
      const { code, syscall } = e.cause || {};
      // 윈도우가 이을 자리를 잠깐 못 주면 plop 에 닿기 전이라 다시 물어도 두 번 되지 않는다
      if (code !== 'ENOBUFS' || syscall !== 'connect' || Date.now() > end) throw Error(`${how.method || 'GET'} ${path} 가 닿지 않았어요: ${syscall || ''} ${code || e.cause || e}`);
      console.log(`      윈도우가 이을 자리를 잠깐 못 줌: ${path}`);
      await nap(300);
    });
    const text = await r.text();
    if (!r.ok) throw Error(`${how.method || 'GET'} ${path} → ${r.status} ${text.slice(0, 200)}`);
    try { return JSON.parse(text); } catch { return text; }
  }
  get(path) { return this.ask(path); }
  post(path, body = {}) { return this.ask(path, { method: 'POST', body: JSON.stringify(body) }); }

  /// 기록(plop.log)의 끝. 안 된 까닭을 찾을 때 본다.
  log(lines = 12) {
    const file = join(this.data, 'plop.log');
    return existsSync(file) ? readFileSync(file, 'utf8').trimEnd().split('\n').slice(-lines).join('\n') : '';
  }

  /// 표에 없는 칸을 묻는 등 틀린 물음. 화면은 빈 목록처럼 보여서 눌러 보기만으로는 드러나지 않는다.
  wrongQueries() {
    return this.log(Infinity).split('\n').filter(l => /DB (물음이 틀렸어요|에 쓰지 못했어요)/.test(l));
  }
}
