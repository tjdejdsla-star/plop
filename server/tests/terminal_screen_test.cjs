// 터미널의 글을 칸에 놓는 일(web/desktop/screen.js). 돌리기: node tests/terminal_screen_test.cjs
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync(__dirname + '/../web/desktop/screen.js', 'utf8');
const Screen = vm.runInNewContext(source + '\nScreen', { clamp: (a, v, b) => Math.max(a, Math.min(b, v)) });
const text = l => l.text.join('').trimEnd();
const see = s => s.lines.map(text).join('\n').trimEnd();
const play = (cols, rows, ...said) => { const s = new Screen(cols, rows); said.forEach(t => s.write(t)); return s; };
const looks = (s, n) => Array.from(s.lines[0].look.slice(0, n));

// 한글은 두 칸이고, 줄 끝에 한 칸만 남으면 다음 줄로 간다
assert.equal(see(play(9, 3, '안녕하세요')), '안녕하세\n요');
assert.equal(see(play(10, 3, '가나다\x1b[1;2Hx')), ' x나다');
assert.deepEqual(Array.from(play(10, 2, '\u1112\u1161\u11ab글').lines[0].text.slice(0, 4)), ['\u1112\u1161\u11ab', '', '글', '']);

// 줄이 꽉 차도 다음 글자가 올 때까지는 줄을 바꾸지 않는다
assert.equal(see(play(5, 2, '12345\r\nx')), '12345\nx');
assert.equal(play(5, 2, '123456').lines[0].wrap, true);

// 화면을 벗어난 줄은 지난 글이 되고, 구역 안에서 지운 줄은 되지 않는다
const rolled = play(10, 3, 'a\r\nb\r\nc\r\nd');
assert.deepEqual([see(rolled), Array.from(rolled.gone, text)], ['b\nc\nd', ['a']]);
const part = play(10, 4, '1\r\n2\r\n3\r\n4\x1b[2;3r\x1b[2;1H\x1b[M');
assert.deepEqual([see(part), part.gone.length], ['1\n3\n\n4', 0]);

// top, vim 은 화면을 통째로 빌렸다가 돌려준다
const whole = play(10, 3, 'main\x1b[?1049h\x1b[Htop');
assert.equal(see(whole), 'top');
whole.write('\x1b[?1049l');
assert.equal(see(whole), 'main');

// 명령이 가운데서 끊겨 와도 이어서 읽는다
assert.deepEqual(looks(play(10, 2, '\x1b[3', '1mred\x1b[0m.'), 4), ['#f0716f||', '#f0716f||', '#f0716f||', '']);
assert.deepEqual(looks(play(10, 2, '\x1b[38;2;1;2;3mA\x1b[48;5;196mB\x1b[38:2::9:8:7mC\x1b[7mD'), 4),
  ['rgb(1,2,3)||', 'rgb(1,2,3)|rgb(255,0,0)|', 'rgb(9,8,7)|rgb(255,0,0)|', 'rgb(9,8,7)|rgb(255,0,0)|r']);

// 창 제목과 링크 주소는 글이 아니다
assert.equal(see(play(20, 2, '\x1b]0;title\x07x\x1b]8;;http://a\x1b\\link\x1b]8;;\x1b\\')), 'xlink');
assert.equal(see(play(10, 2, '\x1b(0qqx\x1b(B|')), '──│|');
assert.equal(see(play(10, 2, 'abcdef\x1b[3D\x1b[2P\x1b[@')), 'abc f');

// 낮아지면 커서 위의 줄부터 지난 글로 보낸다
const small = play(10, 3, 'one\r\ntwo\r\nthree');
small.resize(8, 2);
assert.deepEqual([see(small), small.y, Array.from(small.gone, text)], ['two\nthree', 1, ['one']]);
// 줄 속의 웹 주소: 마침표와 한글은 빼고, 모든 곳에서 듣는다는 주소는 열 수 있게, 다음 줄로 잘린 것은 잇지 않는다
const links = vm.runInNewContext(fs.readFileSync(__dirname + '/../web/desktop/terminal.js', 'utf8') + '\nlinks', {});
const urls = s => Array.from(links(s.lines[0]), m => m.url);
assert.deepEqual(urls(play(70, 2, '보기 http://0.0.0.0:5173/a?b=1. (https://plop.kr/문서)')), ['http://localhost:5173/a?b=1', 'https://plop.kr/']);
assert.deepEqual(urls(play(20, 2, 'http://localhost:5173/index')), []);
console.log('terminal screen: ok');
