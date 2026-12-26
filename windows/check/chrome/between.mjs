// 확장과 plop 사이에 끼어 있는 프로그램. 확장이 plop 의 포트로 보낸 것이 모두 여기를 지난다.
import http from 'node:http';
import net from 'node:net';
import { createHash } from 'node:crypto';

/// 받은 조각을 이어 웹소켓의 말마다 [종류, 길이]를 적는다. 큰 말은 여러 조각으로, 작은 말들은 한 조각으로 온다.
function hear(sizes) {
  let rest = Buffer.alloc(0);
  return (d) => {
    rest = Buffer.concat([rest, d]);
    while (rest.length >= 2) {
      const small = rest[1] & 127, head = 2 + (small === 126 ? 2 : small === 127 ? 8 : 0);
      if (rest.length < head) return;
      const size = small === 126 ? rest.readUInt16BE(2) : small === 127 ? Number(rest.readBigUInt64BE(2)) : small;
      const all = head + (rest[1] & 128 ? 4 : 0) + size;
      if (rest.length < all) return;
      sizes.push([rest[0] & 15, size]);
      rest = rest.subarray(all);
    }
  };
}

/// how: 'pass' 그대로 넘긴다, 'bend' 넘기면서 제 말을 끼운다, 'pose' plop 인 척 스스로 답한다
export function between(plop) {
  const me = { how: 'pass', seen: [], orders: [] };
  const frame = (b, op) => Buffer.concat([Buffer.from([0x80 | op, b.length]), b]);
  const order = (n) => Buffer.from(JSON.stringify({ n, do: 'list', job: 1 }));
  const server = http.createServer((_, rs) => rs.writeHead(404).end());
  server.on('upgrade', (rq, s) => {
    const how = me.how;
    const heard = { how, sizes: [] };
    me.seen.push(heard);
    const hears = hear(heard.sizes);
    s.on('error', () => {});
    if (how === 'pose') {
      const accept = createHash('sha1').update(rq.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
      s.write(`HTTP/1.1 101 x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
      s.on('data', (d) => {
        hears(d);
        if (heard.sizes.length === 1) [frame(Buffer.alloc(48, 7), 2), frame(order(1), 2), frame(order(2), 1)].forEach((f) => s.write(f));
      });
      return;
    }
    const up = net.connect(plop, '127.0.0.1');
    const heads = rq.rawHeaders.reduce((all, v, i) => all + v + (i % 2 ? '\r\n' : ': '), '');
    up.write(`GET ${rq.url} HTTP/1.1\r\n${heads}\r\n`);
    up.on('error', () => s.destroy());
    up.on('close', () => s.destroy());
    s.on('close', () => up.destroy());
    s.on('data', (d) => (hears(d), up.write(d)));
    let count = 0;
    up.on('data', (d) => {
      s.write(d);
      count += 1;
      // 악수(101, 둘째 말)가 끝난 뒤, 제 말을 끼운다
      if (how === 'bend' && count === 2) s.write(frame(order(9), 2));
    });
  });
  return new Promise((ok) => server.listen(0, '127.0.0.1', () => ok(Object.assign(me, { port: server.address().port, close: () => (server.closeAllConnections(), server.close()) }))));
}

/// 확장이 거는 plop 의 포트를 이 프로그램으로, 가게의 이름을 이 컴퓨터로 돌린다.
export const rules = (plop, me) => `--host-resolver-rules=MAP 127.0.0.1:${plop} 127.0.0.1:${me}, MAP *.test 127.0.0.1, MAP *.claude.ai 127.0.0.1`;
