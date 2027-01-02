// 사람 노릇: 누르고, 쓰고, 보고, 기다리고, 됐는지 장부에 적는다. 화면마다의 점검(areas/)은 이것만 쓴다.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { SECOND, nap, until, WIN } from './plop.mjs';

/// 단추를 하는 일의 이름으로 찾는 글: does('send'), does('set-scope', { value: 'all' })
export const does = (name, more = {}) => `[data-do="${name}"]` + Object.entries(more).map(([k, v]) => `[data-${k}="${v}"]`).join('');
/// 요청을 도중에 그만둔 것. 화면을 옮기면 늘 생긴다
const LEFT = 'net::ERR_ABORTED';
/// 그 순간 윈도우가 이을 자리를 내주지 못한 것. plop 에 닿기 전이다
const FULL = 'net::ERR_NO_BUFFER_SPACE';
/// 코드를 고친 일이 아니면 PR 도 없다. 화면은 물어보고 나서야 안다
const EMPTY = /^404 .*\/site\/\d+\/pr$/;
/// 긴 까닭은 처음과 끝만. 누르지 못한 까닭(무엇에 덮였는지)은 끝에 있다
const brief = lines => (lines.length > 12 ? [...lines.slice(0, 4), '…', ...lines.slice(-7)] : lines).join('\n');

/// 윈도우가 이을 자리가 없다고 하면 누가 자리를 쥐고 있는지 함께 적는다: 상태와 문마다 몇 개인지, 많은 것부터.
const crowd = () => {
  const n = {};
  for (const l of execFileSync('netstat', ['-ano', '-p', 'tcp'], { encoding: 'latin1' }).split('\n')) {
    const [kind, , to, state] = l.trim().split(/\s+/);
    if (kind === 'TCP') { const k = state + ' ' + to.split(':').pop(); n[k] = (n[k] || 0) + 1; }
  }
  return Object.entries(n).sort((a, b) => b[1] - a[1]).slice(0, 8).map(([k, v]) => `${k}: ${v}`).join(', ');
};

export class Hand {
  constructor(plop, ledger) {
    Object.assign(this, { plop, ledger, errors: [], short: [], shots: 0 });
  }

  get page() { return this.plop.page; }

  /// 켠다. 켤 때마다 자료가 비어 있다.
  async start(how) {
    await this.plop.start(how);
    this.listen();
  }

  /// 껐다가 같은 자료로 다시 켠다. between 은 꺼져 있는 동안 할 것.
  async restart(between) {
    await this.stop();
    await between?.();
    await this.plop.wake();
    await this.plop.open(false);
    this.listen();
  }

  /// 화면이 틀리거나 요청이 안 되면 적어 둔다.
  listen() {
    const p = this.page, wrong = text => this.errors.push(text);
    p.on('pageerror', e => wrong('화면이 틀림: ' + (e.stack || e)));
    p.on('console', m => { if (m.type() === 'error' && !m.text().startsWith('Failed to load resource') || m.text().startsWith('plop')) wrong('화면의 기록: ' + m.text()); });
    p.on('response', r => { if (r.status() >= 400 && !EMPTY.test(`${r.status()} ${r.url()}`)) wrong(`안 된 요청: ${r.status()} ${r.request().method()} ${r.url().replace(this.plop.url, '')}`); });
    p.on('requestfailed', r => {
      const why = r.failure()?.errorText;
      if (WIN && FULL === why && r.method() === 'GET') this.short.push({ url: r.url(), who: crowd() });
      else if (why !== LEFT) wrong(`닿지 않은 요청: ${why} ${r.url()}`);
    });
  }

  async stop() {
    try {
      this.ledger.add(await this.page.evaluate(() => plopSeen.take()));
    } finally {
      await this.plop.stop();   // 남아 있으면 다음 묶음이 이 plop 에 붙는다
    }
  }

  // ---- 적기
  /// 한 가지를 해 보고 됐는지 적는다. 하는 동안 화면이 틀리거나 요청이 안 되면, 눈에는 멀쩡해도 안 된 것이다.
  /// fine 은 일부러 틀려 보는 점검에서 나와도 되는 오류.
  async check(what, how, { seconds = 60, fine } = {}) {
    const from = performance.now();
    let why = '';
    this.errors.length = 0;
    try {
      let late;
      await Promise.race([how(), new Promise((_, no) => { late = setTimeout(() => no(Error(`${seconds}초 안에 끝나지 않았어요`)), seconds * SECOND); })]).finally(() => clearTimeout(late));
      await nap(60);
    } catch (e) {
      why = brief(String(e.message || e).replace(/\x1b\[\d+m/g, '').split('\n'));
    }
    await this.recover();
    why = [why, ...new Set(this.errors.filter(e => !fine?.test(e)))].filter(Boolean).join('\n');
    if (why) {
      why += await this.held(performance.now() - from);
      await this.shot(what).catch(() => {});
    }
    this.ledger.row(what, performance.now() - from, why);
  }

  /// 그동안 화면이 1초 넘게 멈춘 적이 있으면 얼마나인지.
  async held(ms) {
    const all = await this.page?.evaluate(since => (window.plopHeld || []).filter(([at, long]) => at + long > since && long > 1000).map(([, long]) => Math.round(long)), Date.now() - ms).catch(() => []);
    return all?.length ? `\n화면이 멈춘 때: ${all.join(', ')}ms` : '';
  }

  /// 윈도우가 자리를 내주지 못한 읽기는 10초 안에 다시 되면 기록에만 남긴다. 그래도 안 되면 안 된 것이다.
  async recover() {
    for (const { url, who } of this.short.splice(0)) {
      const again = () => this.page.evaluate(u => fetch(u).then(r => r.ok, () => false), url);
      await until(again, `닿지 않은 요청: ${FULL} ${url}\n${who}`).then(() => console.log(`      윈도우가 이을 자리를 잠깐 못 줌: ${url} (${who})`), e => this.errors.push(e.message));
    }
  }

  /// 여기서는 해 볼 수 없는 기능과 까닭.
  cannot(what, why) { this.ledger.cannot(what, why); }
  /// 보이지만 일부러 누르지 않는 단추와 까닭.
  leave(what, why, button) { this.ledger.leave(what, why, button); }

  /// 지금 화면을 찍어 둔다.
  async shot(name) {
    const folder = join(this.ledger.out, 'shots');
    mkdirSync(folder, { recursive: true });
    const file = join(folder, `${this.ledger.area}-${this.ledger.round}-${++this.shots}-${name.replace(/[^\w가-힣]+/g, '-').slice(0, 40)}.png`);
    await this.page.screenshot({ path: file });
    return file;
  }

  // ---- 찾기와 누르기. 글(정규식)이나 CSS 로 찾고, 보이는 것만 친다
  find(what) {
    const all = what instanceof RegExp ? this.page.getByText(what) : typeof what === 'string' ? this.page.locator(what) : what;
    return all.filter({ visible: true });
  }

  /// 사람처럼 누른다: 보이고, 움직이지 않고, 다른 것에 덮이지 않아야 눌린다.
  async press(what, { nth = 0, ...how } = {}) { await this.find(what).nth(nth).click(how); }

  /// 이름이 그 글인 단추를 누른다.
  async button(name, how) { await this.press(this.page.getByRole('button', { name, exact: typeof name === 'string' }), how); }

  /// 칸을 비우고 쓴다.
  async write(what, text) {
    await this.press(what);
    await this.page.keyboard.press('ControlOrMeta+a');
    await this.page.keyboard.press('Delete');
    await this.page.keyboard.type(text);
  }

  /// 작성칸의 + 에서 하나를 고른다: more('attach-file'), more('scope')
  async more(name) { await this.press(does('attach')); await this.press('#layer ' + does(name)); }

  async keys(...list) { for (const k of list) await this.page.keyboard.press(k); }

  /// 잡아서 옮긴다. by 는 [가로, 세로] 만큼, 또는 그 위로.
  async drag(what, by) {
    const at = async w => { const b = await this.find(w).first().boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
    await this.find(what).first().hover();   // 화면이 아직 움직이는 중이면 자리를 잡을 때까지 기다린다
    const [x, y] = await at(what), to = Array.isArray(by) ? [x + by[0], y + by[1]] : await at(by);
    await this.page.mouse.move(x, y);
    await this.page.mouse.down();
    await this.page.mouse.move(...to, { steps: 12 });
    await this.page.mouse.up();
  }

  // ---- 보기
  async sees(what, seconds = 8) { await this.find(what).first().waitFor({ timeout: seconds * SECOND }).catch(() => { throw Error(`보이지 않아요: ${what}`); }); }
  async gone(what, seconds = 8) { await this.until(async () => !(await this.count(what)), `사라지지 않아요: ${what}`, seconds); }
  async count(what) { return this.find(what).count(); }
  async text(what, nth = 0) { return (await this.find(what).nth(nth).innerText()).trim(); }
  async attr(what, name, nth = 0) { return this.find(what).nth(nth).getAttribute(name); }
  until(ask, why, seconds) { return until(ask, why, seconds); }
  /// 그동안 한 번도 그렇게 되지 않아야 한다.
  async never(ask, why, seconds) {
    for (const end = performance.now() + seconds * SECOND; performance.now() < end; await this.page.waitForTimeout(80)) if (await ask()) throw Error(why);
  }

  /// 그 꼴이 될 때까지: same(() => t.attr(…), 'true', '스위치가 켜지지 않아요')
  async same(ask, want, why) {
    let got;
    await until(async () => (got = await ask()) === want, () => `${why} (${JSON.stringify(got)}, 바라는 것 ${JSON.stringify(want)})`, 8);
  }

  /// 도구를 떼어 낸 채 where 가 눌리게 하고, 창에서 새빨간 것이 차지하는 몫을 준다(윈도우에서만).
  /// 도구가 붙어 있으면 WebView2 의 PDF 보기가 멈춰 회색으로 남곤 해서, plop 이 그렸는지 알 수 없다.
  async redAlone(where, seconds) {
    await this.find(where).evaluate((e, q) => { const root = e.getRootNode(); setTimeout(() => root.querySelector(q).click(), 1500); }, where);
    try {
      return await this.plop.redAlone(seconds);
    } finally {
      this.listen();
    }
  }

  // ---- 창과 자리
  size(width, height) { return this.plop.size(width, height); }
  async reload() { this.ledger.add(await this.page.evaluate(() => plopSeen.take())); await this.page.reload({ timeout: 40000 }); }
  outside(how, want) { return this.plop.outside(how, want); }
  download(how) { return this.plop.download(how); }

  // ---- 몸통에게 묻기
  get(path) { return this.plop.get(path); }
  post(path, body) { return this.plop.post(path, body); }
  state() { return this.get('/state'); }

  // ---- AI 노릇과 맡기기
  /// AI 가 할 일을 적어 둔다(acted.py). 다음에 적으면 앞의 것은 지워진다.
  acts(list) {
    writeFileSync(this.plop.acts, JSON.stringify(list, (k, v) => (v instanceof RegExp ? v.source : v)));
  }

  /// AI 가 지금까지 받은 것을 차례대로: { how, text 받은 말, told 함께 온 안내, account }. how 는 'work' 맡은 일, 'chat' 대화, 'short' 짧은 물음이고 안 적으면 모두.
  told(how) {
    const folder = this.plop.acts + '.told';
    const all = existsSync(folder) ? readdirSync(folder).filter(n => n.endsWith('.json')).sort().map(n => JSON.parse(readFileSync(join(folder, n), 'utf8'))) : [];
    return how ? all.filter(l => l.how === how) : all;
  }

  /// 그 글들이 모두 든 일을 AI 가 받을 때까지.
  heard(...words) { return this.until(() => this.told('work').some(l => words.every(w => l.text.includes(w))), 'AI 가 받지 못했어요: ' + words.join(' / '), 30); }

  /// 지금 있는 스레드(GET /threads 의 줄).
  async threads() { return (await this.get('/threads')).threads; }

  /// 한 줄을 맡기고, 새로 생긴 스레드가 그 꼴이 될 때까지 기다린다. want: 'new' 끝났음, 'run' 하는 중, 'me' 내 차례.
  async give(text, { want = 'new', seconds = 40, ...more } = {}) {
    const had = new Set((await this.threads()).map(l => l.id));
    await this.post('/capture', { text, from: 'windows', ...more });
    const fresh = await until(async () => (await this.threads()).find(l => !had.has(l.id)), `스레드가 생기지 않아요: ${text}`, seconds);
    return this.phase(fresh.id, want, seconds);
  }

  /// 그 스레드가 그 꼴이 될 때까지. 열려 있던 화면은 끝난 일을 바로 읽어 'new' 를 'done' 으로 바꾸므로 그것도 끝난 것으로 친다.
  /// 다만 이어 시킨 일은 앞에서 끝난 채일 수 있어, 도는 것을 보았거나 5초 동안 그대로일 때만이다.
  phase(id, want, seconds = 40) {
    const from = Date.now();
    let now, ran = false;
    return until(async () => {
      now = (await this.threads()).find(l => l.id === id);
      ran ||= !!now && now.phase !== 'done';
      const read = want === 'new' && now?.phase === 'done' && (ran || Date.now() - from > 5000);
      return (now?.phase === want || read) && now;
    }, () => `스레드 ${id} 이 ${want} 가 되지 않아요(지금 ${now?.phase})`, seconds);
  }
}

export { nap, until, WIN };
