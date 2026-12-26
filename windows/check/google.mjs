// 가짜 Google: 토큰을 주고, 누구인지 답하고, 메일과 파일을 받는다. 로그인 화면은 진짜 주소라 여기 없고, 사람이 동의하고 돌아온 것은 back() 이 한다.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';

const SCOPES = { mail: 'https://www.googleapis.com/auth/gmail.send', drive: 'https://www.googleapis.com/auth/drive.file' };
const form = text => Object.fromEntries(new URLSearchParams(text));

export class Google {
  constructor(port) {
    Object.assign(this, { port, mails: [], files: [], gone: [], tokens: 0 });
    this.server = createServer((q, a) => {
      let body = '';
      q.setEncoding('utf8').on('data', d => { body += d; }).on('end', () => {
        const [status, said] = this.answer(q.url.split('?')[0], body, q.headers);
        a.writeHead(status, { 'Content-Type': 'application/json' }).end(JSON.stringify(said));
      });
    });
  }

  /// 코드와 갱신 토큰에 계정을 적어 두어, 어느 계정이 부른 것인지 안다.
  answer(path, body, headers) {
    const who = (headers.authorization || '').replace('Bearer access-', '').replace(/-\d+$/, '');
    if (path === '/token') {
      const f = form(body), [name, given] = (f.code || f.refresh_token.replace('refresh-', '')).split('|');
      if (this.gone.includes(name)) return [400, { error: 'invalid_grant' }];
      return [200, { access_token: `access-${name}-${++this.tokens}`, refresh_token: `refresh-${name}|${given}`, expires_in: 3600, scope: given.split(',').map(k => SCOPES[k]).join(' ') }];
    }
    if (path === '/who') return [200, { id: `id-${who}`, email: `${who}@example.com`, verified_email: true }];
    if (path === '/revoke') { this.gone.push(form(body).token.replace('refresh-', '').split('|')[0]); return [200, {}]; }
    if (path === '/mail') { this.mails.push({ who, text: Buffer.from(JSON.parse(body).raw, 'base64url').toString() }); return [200, { id: `mail-${this.mails.length}` }]; }
    const [, meta, data] = body.split(/--[^\r\n]+(?:\r\n|--)/), inside = p => p.slice(p.indexOf('\r\n\r\n') + 4).replace(/\r\n$/, '');
    const { name } = JSON.parse(inside(meta)), file = Buffer.from(inside(data));
    this.files.push({ who, name, text: file.toString() });
    return [200, { id: `file-${this.files.length}`, name, size: String(file.length), sha256Checksum: createHash('sha256').update(file).digest('hex') }];
  }

  open() { return new Promise(ok => this.server.listen(this.port, '127.0.0.1', ok)); }
  close() { this.server.close(); this.server.closeAllConnections(); }

  /// 사람이 그 로그인 화면에서 동의하고(또는 거절하고) 돌아온다. given 은 정말로 체크한 기능.
  async back(address, name, given = ['mail', 'drive']) {
    const q = new URL(address).searchParams, to = new URL(q.get('redirect_uri'));
    this.gone = this.gone.filter(n => n !== name);
    to.searchParams.set('state', q.get('state'));
    to.searchParams.set(...(name ? ['code', `${name}|${given}`] : ['error', 'access_denied']));
    return (await fetch(to)).text();
  }
}
