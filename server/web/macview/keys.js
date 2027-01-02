// 컴퓨터의 진짜 키보드로 상대를 조작하기. 글자는 이 컴퓨터의 입력기가 만든 대로 글자 칸(#kbd)에서 보내고(app.js 의 input),
// 여기서는 글자가 되지 않는 키와 ⌘·⌃·⌥·⇧ 를 맡는다. 어느 키를 누르고 있는지는 늘 이벤트에 적힌 대로 맞춘다.

/** 손가락이 아니라 마우스와 키보드로 쓰는 컴퓨터인가 */
export const desktop = () => matchMedia('(hover:hover) and (pointer:fine)').matches;

const NAMED = {
  Escape: 0xff1b, Tab: 0xff09, Enter: 0xff0d, Backspace: 0xff08, Delete: 0xffff,
  ArrowLeft: 0xff51, ArrowUp: 0xff52, ArrowRight: 0xff53, ArrowDown: 0xff54,
  Home: 0xff50, End: 0xff57, PageUp: 0xff55, PageDown: 0xff56,
};
for (let n = 1; n <= 12; n++) NAMED['F' + n] = 0xffbe + n - 1;
const MARKS = { Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Backslash: '\\', Semicolon: ';', Quote: "'", Comma: ',', Period: '.', Slash: '/', Backquote: '`', Space: ' ' };
const MODS = ['Meta', 'Control', 'Alt', 'Shift'];
/** 조합하던 글자가 끝나기를 기다리는 시간 */
const SETTLE_MS = 30;

/** 글쇠에 적힌 글자. 한글 상태이거나 ⌥ 로 다른 글자가 되어도 단축키는 영문 자리로 보낸다 */
export function plain(e) {
  if (/^[a-z]$/i.test(e.key)) return e.key.toLowerCase();
  const m = /^(?:Key([A-Z])|(?:Digit|Numpad)(\d))$/.exec(e.code);
  return m ? (m[1] || m[2]).toLowerCase() : MARKS[e.code] || '';
}

/**
 * box: 글자 칸, tap(번호): 눌렀다 떼기, mod(이름, 눌림): cmd·ctrl·opt·shift, settle(): 치던 글자 끝내기, on(): 연결되어 있나
 */
export function keyboard({ box, tap, mod, settle, on }) {
  const held = new Set();
  let late = 0, line = [];                 // line: 조합을 끝내는 줄바꿈과 함께 누르고 있던 ⇧ 등
  function hold(want) {
    for (const m of [...held].reverse()) if (!want.includes(m)) { held.delete(m); mod(m, false); }
    for (const m of want) if (!held.has(m)) { held.add(m); mod(m, true); }
  }
  /** ⇧ 는 글자 모양에 이미 들어 있으므로, 누르기나 글자가 아닌 키와 함께일 때만 보낸다 */
  const mods = (e, shift) => [e.metaKey && 'cmd', e.ctrlKey && 'ctrl', e.altKey && 'opt', shift && e.shiftKey && 'shift'].filter(Boolean);
  const sync = (e, shift) => hold(mods(e, shift));
  function press(e, sym) { e.preventDefault(); settle(); sync(e, true); tap(sym); }

  box.addEventListener('keydown', (e) => {
    if (!on()) return;
    clearTimeout(late); line = [];
    const named = NAMED[e.key], ch = e.metaKey || e.ctrlKey || e.altKey ? plain(e) : '';
    if (e.metaKey && named) return press(e, named);
    if (ch && (e.metaKey || e.keyCode !== 229)) return press(e, ch.codePointAt(0));     // 229: 입력기가 가져간 키. ⌘ 는 가져가지 않는다
    if (e.isComposing || e.keyCode === 229) {
      // 조합 중인 글자를 먼저 끝내고 보낸다. 줄바꿈과 지우기는 글자 칸이 바뀌면서 저절로 간다
      const want = mods(e, true);
      if (e.key === 'Enter') line = want;
      else if (named && e.key !== 'Backspace') {
        late = setTimeout(() => {
          if (box.dataset.composing) return;          // 입력기가 스스로 쓴 키
          box.focus({ preventScroll: true }); settle();
          hold(want); tap(named); hold([]);
        }, SETTLE_MS);
      }
      return;
    }
    if (MODS.includes(e.key)) return sync(e, held.has('shift'));
    if (named) press(e, named);
  });
  box.addEventListener('compositionstart', () => { box.dataset.composing = '1'; });
  box.addEventListener('compositionend', () => { delete box.dataset.composing; });
  box.addEventListener('keyup', (e) => { if (on()) sync(e, held.has('shift')); });
  box.addEventListener('blur', () => hold([]));
  return { sync, free: () => hold([]), enter() { hold(line); line = []; tap(NAMED.Enter); hold([]); } };
}
