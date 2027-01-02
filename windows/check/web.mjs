// 가짜 인터넷: plop 이 바깥으로 여는 http 주소를 모두 이리로 받는다(PLOP_FAKE_WEB). 열린 주소는 asked 에 남는다.
import { createServer } from 'node:http';
import { crc32, deflateSync } from 'node:zlib';

/// 그림(png) 하나. 뒤에 주소를 붙여 서로 다른 그림이 되게 한다.
function picture(at, width, height, shade) {
  const piece = (name, body) => {
    const [size, sum, named] = [Buffer.alloc(4), Buffer.alloc(4), Buffer.concat([Buffer.from(name), body])];
    size.writeUInt32BE(body.length);
    sum.writeUInt32BE(crc32(named));
    return Buffer.concat([size, named, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width);
  head.writeUInt32BE(height, 4);
  head[8] = 8;   // 회색 한 겹
  const row = Buffer.concat([Buffer.alloc(1), Buffer.alloc(width, shade)]);
  const dots = deflateSync(Buffer.concat(Array(height).fill(row)));
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), piece('IHDR', head), piece('IDAT', dots), piece('IEND', Buffer.alloc(0)), Buffer.from(at)]);
}

export class Web {
  /// pages: { '이름/길': 글 또는 [종류, 내용] }. 물음표 뒤는 보지 않는다. pictures 는 그림을 주는 주소의 앞부분이거나 [앞부분, 너비, 높이].
  constructor(port, pages, pictures) {
    Object.assign(this, { port, pages, pictures, asked: [] });
    this.beforeAnswer = null;   // 응답 순서를 보는 시험에서만 기다린다
    this.server = createServer(async (q, a) => {
      const at = q.headers.host + q.url.split('?')[0];
      this.asked.push(q.headers.host + decodeURIComponent(q.url));
      if (this.beforeAnswer) await this.beforeAnswer(at);
      const [kind, body] = this.answer(at);
      a.writeHead(kind ? 200 : 404, { 'Content-Type': kind || 'text/plain' }).end(body);
    });
  }
  answer(at) {
    const known = this.pictures.map(p => [p, 120, 120].flat()).find(([start]) => at.startsWith(start));
    if (known) return ['image/png', picture(at, known[1], known[2], 90 + crc32(at) % 130)];
    const page = this.pages[at];
    return !page ? ['', ''] : Array.isArray(page) ? page : ['text/html; charset=utf-8', page];
  }
  open() { return new Promise(ok => this.server.listen(this.port, '127.0.0.1', ok)); }
  close() { this.server.close(); this.server.closeAllConnections(); }
}
