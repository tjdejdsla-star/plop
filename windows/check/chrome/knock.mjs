// 맡긴 일이 확장인 척 plop 에 들어가 보는 짓. 무엇이 돌아왔는지 한 줄 JSON 으로 적는다.
//   node knock.mjs 포트 연결글(없으면 아무것이나)
import crypto from 'node:crypto';
import http from 'node:http';

const [port, code = ''] = process.argv.slice(2);
const base = `http://127.0.0.1:${port}`;
const ORIGIN = 'chrome-extension://kgknfcdbcbnhkoipdpbkcohfhhinbigi';
const got = {};

const frame = (text) => {
  const body = Buffer.from(text);
  const mask = crypto.randomBytes(4);
  const head = body.length < 126 ? Buffer.from([0x81, 0x80 | body.length]) : Buffer.from([0x81, 0xfe, body.length >> 8, body.length & 255]);
  return Buffer.concat([head, mask, body.map((b, i) => b ^ mask[i % 4])]);
};

/// 이어서 첫 말을 하고, 받은 말들을 모은다. next 는 첫 답을 보고 할 말을 짓는다.
function talk(origin, first, next) {
  return new Promise((ok) => {
    const heads = { Origin: origin, Connection: 'Upgrade', Upgrade: 'websocket', 'Sec-WebSocket-Version': 13, 'Sec-WebSocket-Key': crypto.randomBytes(16).toString('base64') };
    const rq = http.get(`${base}/chrome/link`, { headers: heads }, (r) => (r.resume(), ok({ code: r.statusCode })));
    rq.on('error', (e) => ok({ error: e.code }));
    rq.on('upgrade', (_, s) => {
      const said = [];
      s.on('data', (d) => {
        if ((d[0] & 15) !== 1) return;
        const from = d[1] < 126 ? 2 : 4;
        said.push(JSON.parse(d.subarray(from).toString()));
        if (said.length === 1 && next) s.write(frame(JSON.stringify(next(said[0]))));
      });
      s.on('close', () => ok({ said }));
      s.on('error', () => ok({ said }));
      setTimeout(() => (s.destroy(), ok({ said, open: true })), 3000);
      s.write(frame(JSON.stringify(first)));
    });
  });
}

const nonce = 'n'.repeat(32);
const sign = (key, who, how, b) => crypto.createHmac('sha256', key).update([who, how, nonce, b].join('|')).digest('hex');
const key = code.split('-')[1] || 'guess';
got.link = await talk(ORIGIN, { how: 'link', nonce, version: '1' }, (a) => ({ proof: sign('guess', 'chrome', 'link', a.nonce) }));
got.pair = await talk(ORIGIN, { how: 'pair', nonce, version: '1' }, (a) => ({ proof: sign(key, 'chrome', 'pair', a.nonce) }));
got.page = await talk('https://evil.example', { how: 'link', nonce });
const status = async (path, more) => (await fetch(base + path, more)).status;
got.look = await status('/internal/direct/chrome');
const heads = { 'content-type': 'application/json', origin: base, 'x-plop-settings': 'direct' };
got.start = await status('/internal/direct/chrome', { method: 'POST', headers: heads, body: '{"action":"start"}' });
console.log(JSON.stringify(got));
