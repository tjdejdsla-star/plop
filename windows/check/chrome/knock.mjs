// 맡긴 일이 확장인 척 plop 에 들어가 보는 짓. 무엇이 돌아왔는지 한 줄 JSON 으로 적는다.
//   node knock.mjs 포트 확장폴더
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { Initiator, rawStatic, unb64u, x25519 } from '../../core/src/chrome/extension/noise.js';

const [port, folder] = process.argv.slice(2);
const base = `http://127.0.0.1:${port}`;
const ORIGIN = 'chrome-extension://kgknfcdbcbnhkoipdpbkcohfhhinbigi';
const text = fs.readFileSync(path.join(folder, 'home.js'), 'utf8');
const told = (k) => new RegExp(`${k} = '([^']+)'`).exec(text)[1];
const got = {};

const frame = (body) => {
  const mask = crypto.randomBytes(4);
  const head = body.length < 126 ? Buffer.from([0x82, 0x80 | body.length]) : Buffer.from([0x82, 0xfe, body.length >> 8, body.length & 255]);
  return Buffer.concat([head, mask, Buffer.from(body).map((b, i) => b ^ mask[i % 4])]);
};

/// 확장처럼 인사한다. plop 이 돌려준 말의 수를 센다.
async function talk(origin) {
  const hello = new Initiator(rawStatic(x25519.utils.randomSecretKey()), unb64u(told('HOME')));
  const first = await hello.write1(new TextEncoder().encode(JSON.stringify({ mark: told('MARK') })));
  return new Promise((ok) => {
    const heads = { Origin: origin, Connection: 'Upgrade', Upgrade: 'websocket', 'Sec-WebSocket-Version': 13, 'Sec-WebSocket-Key': crypto.randomBytes(16).toString('base64') };
    const rq = http.get(`${base}/chrome/link`, { headers: heads }, (r) => (r.resume(), ok({ code: r.statusCode })));
    rq.on('error', (e) => ok({ error: e.code }));
    rq.on('upgrade', (_, s) => {
      let said = 0;
      s.on('data', (d) => (said += (d[0] & 15) === 2));
      s.on('close', () => ok({ said }));
      s.on('error', () => ok({ said }));
      setTimeout(() => (s.destroy(), ok({ said, open: true })), 3000);
      s.write(frame(first));
    });
  });
}

got.link = await talk(ORIGIN);
got.page = await talk('https://evil.example');
const status = async (where, more) => (await fetch(base + where, more)).status;
got.look = await status('/internal/direct/chrome');
got.meet = await status('/chrome/meet', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ key: 'A'.repeat(43) }) });
const heads = { 'content-type': 'application/json', origin: base, 'x-plop-settings': 'direct' };
for (const action of ['start', 'lay', 'off']) got[action] = await status('/internal/direct/chrome', { method: 'POST', headers: heads, body: JSON.stringify({ action }) });
console.log(JSON.stringify(got));
