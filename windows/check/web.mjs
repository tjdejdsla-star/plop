// 가짜 인터넷: plop 이 바깥으로 여는 http 주소를 모두 이리로 받는다(PLOP_FAKE_WEB). 열린 주소는 asked 에 남는다.
import { createServer } from 'node:http';

/// 회색 그림(png, 120×120). plop 은 40×40 보다 작은 것은 그림으로 치지 않는다. 뒤에 주소를 붙여 서로 다른 그림이 되게 한다.
const GRAY = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAHgAAAB4CAAAAAAcD2kOAAAATElEQVR42u3NAQkAAAwDoMVe/MU4HC1geiRisVgsFovFYrFYLBaLxWKxWCwWi8VisVgsFovFYrFYLBaLxWKxWCwWi8VisVgsFou/xQPTm1+HSXzG1gAAAABJRU5ErkJggg==', 'base64');

export class Web {
  /// pages: { '이름/길': 글 또는 [종류, 내용] }. 물음표 뒤는 보지 않는다. 그림은 이름의 앞부분만 맞으면 준다.
  constructor(port, pages, pictures) {
    Object.assign(this, { port, pages, pictures, asked: [] });
    this.server = createServer((q, a) => {
      const at = q.headers.host + q.url.split('?')[0];
      this.asked.push(q.headers.host + decodeURIComponent(q.url));
      const [kind, body] = this.answer(at);
      a.writeHead(kind ? 200 : 404, { 'Content-Type': kind || 'text/plain' }).end(body);
    });
  }
  answer(at) {
    if (this.pictures.some(p => at.startsWith(p))) return ['image/png', Buffer.concat([GRAY, Buffer.from(at)])];
    const page = this.pages[at];
    return !page ? ['', ''] : Array.isArray(page) ? page : ['text/html; charset=utf-8', page];
  }
  open() { return new Promise(ok => this.server.listen(this.port, '127.0.0.1', ok)); }
  close() { this.server.close(); this.server.closeAllConnections(); }
}
