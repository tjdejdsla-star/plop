// 화면이 뜨는 동안 어디서 시간을 쓰는지 잰다. plop 을 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<포트> 로 켜 둔 뒤에 부른다.
// 쓰는 법: node speed.mjs <포트> [화면 주소]   주소를 주면 그리로 가며 재고, 없으면 다시 읽으며 잰다.
const [port, to] = process.argv.slice(2);
const at = `http://127.0.0.1:${port}`;
const get = async path => (await fetch(at + path)).json();

async function open(url) {
  const ws = new WebSocket(url), asked = new Map(), ears = new Map();
  let n = 0;
  await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = no; });
  ws.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.id) { const [ok, no] = asked.get(m.id); asked.delete(m.id); m.error ? no(Error(m.error.message)) : ok(m.result); }
    else for (const f of ears.get(m.method) || []) f(m.params);
  };
  return {
    ask: (method, params = {}) => new Promise((ok, no) => { asked.set(++n, [ok, no]); ws.send(JSON.stringify({ id: n, method, params })); }),
    on: (name, f) => ears.set(name, [...(ears.get(name) || []), f]),
    once: name => new Promise(ok => ears.set(name, [...(ears.get(name) || []), ok])),
    close: () => ws.close(),
  };
}
const nap = ms => new Promise(ok => setTimeout(ok, ms));
const ms = v => String(Math.round(v)).padStart(6);

/// 이름마다 걸린 시간을 더한다(안에 든 것은 빼고 제 몫만).
function own(events) {
  const sum = new Map(), stack = [];
  for (const e of events.sort((a, b) => a.ts - b.ts || b.dur - a.dur)) {
    while (stack.length && stack.at(-1).end <= e.ts) stack.pop();
    if (stack.length) stack.at(-1).row.own -= e.dur;
    const row = sum.get(e.name) || sum.set(e.name, { own: 0, n: 0 }).get(e.name);
    row.own += e.dur; row.n++;
    stack.push({ end: e.ts + e.dur, row });
  }
  return [...sum].sort((a, b) => b[1].own - a[1].own);
}

const browser = await open((await get('/json/version')).webSocketDebuggerUrl);
const page = await open((await get('/json')).find(t => t.type === 'page').webSocketDebuggerUrl);
const seen = [];
browser.on('Tracing.dataCollected', p => seen.push(...p.value));
await page.ask('Page.enable');
await browser.ask('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['devtools.timeline', 'v8', 'gpu', 'loading', 'disabled-by-default-v8.compile', 'disabled-by-default-devtools.timeline'] } });
const shown = page.once('Page.loadEventFired');
await (to ? page.ask('Page.navigate', { url: to }) : page.ask('Page.reload'));
await shown;
await nap(2500);
const done = browser.once('Tracing.tracingComplete');
await browser.ask('Tracing.end');
await done;

const main = seen.find(e => e.name === 'thread_name' && e.args.name === 'CrRendererMain' && seen.some(x => x.tid === e.tid && x.pid === e.pid && x.name === 'EvaluateScript'));
const mine = seen.filter(e => e.ph === 'X' && e.pid === main.pid && e.tid === main.tid);
const start = Math.min(...seen.filter(e => e.name === 'navigationStart' || e.name === 'NavigationStart').map(e => e.ts).slice(-1), ...(mine.length ? [mine[0].ts] : []));
console.log('화면 스레드에서 제 몫으로 오래 걸린 것(ms)');
for (const [name, r] of own(mine).slice(0, 14)) console.log(ms(r.own / 1000), name, `x${r.n}`);
console.log('오래 걸린 한 덩이(ms, 언제)');
for (const e of mine.filter(e => ['EvaluateScript', 'v8.compile', 'FunctionCall', 'Layout', 'UpdateLayoutTree', 'ParseHTML', 'v8.produceCache', 'TimerFire', 'FireAnimationFrame'].includes(e.name) && e.dur > 40000).sort((a, b) => b.dur - a.dur).slice(0, 16)) {
  const d = e.args.data || e.args.beginData || {};
  console.log(ms(e.dur / 1000), ms((e.ts - start) / 1000), e.name, d.functionName || '', (d.url || '').slice(-40), d.lineNumber ?? '', JSON.stringify(d.cacheConsumeOptions || d.cacheRejected || d.notStreamedReason || '').slice(0, 60));
}
const gpu = seen.filter(e => e.ph === 'X' && e.dur > 40000 && !(e.pid === main.pid && e.tid === main.tid)).sort((a, b) => b.dur - a.dur).slice(0, 10);
console.log('다른 스레드에서 오래 걸린 것(ms)');
for (const e of gpu) console.log(ms(e.dur / 1000), ms((e.ts - start) / 1000), e.name, (seen.find(t => t.name === 'thread_name' && t.tid === e.tid && t.pid === e.pid) || { args: {} }).args.name || '');
const { result } = await page.ask('Runtime.evaluate', { returnByValue: true, expression: `(() => { const n = performance.getEntriesByType('navigation')[0], r = v => Math.round(v);
  const p = Object.fromEntries(performance.getEntriesByType('paint').map(e => [e.name, r(e.startTime)]));
  const g = (() => { try { const c = document.createElement('canvas').getContext('webgl'), d = c.getExtension('WEBGL_debug_renderer_info'); return c.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : c.RENDERER) } catch (e) { return '없음' } })();
  return { 받기시작: r(n.responseStart), 다받음: r(n.responseEnd), 글다읽음: r(n.domInteractive), 글: r(n.domContentLoadedEventEnd), 다뜸: r(n.loadEventEnd), ...p, 그림카드: g,
    늦은요청: performance.getEntriesByType('resource').sort((a, b) => b.duration - a.duration).slice(0, 8).map(e => e.name.replace(location.origin, '') + ' ' + r(e.startTime) + '+' + r(e.duration)) } })()` });
console.log(JSON.stringify(result.value, null, 1));
page.close(); browser.close();
