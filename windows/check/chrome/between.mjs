// 확장과 plop 사이에 끼어 있는 프로그램. 확장이 plop 의 포트로 보낸 것이 모두 여기를 지난다.
import http from 'node:http';
import net from 'node:net';
import { createHash } from 'node:crypto';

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
    s.on('error', () => {});
    if (how === 'pose') {
      const accept = createHash('sha1').update(rq.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
      s.write(`HTTP/1.1 101 x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
      s.on('data', (d) => {
        heard.sizes.push([d[0] & 15, d.length]);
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
    s.on('data', (d) => (heard.sizes.push([d[0] & 15, d.length]), up.write(d)));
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
