"""PDF 미리 보기가 다섯 번에 한 번 안 그려지는 까닭을 찾는 임시 점검(까닭을 찾으면 지운다).
점검 도구(CDP)를 떼어 낸 채 화면이 스스로 PDF 를 열게 하고, 바탕 화면을 찍어 그려졌는지 본다. 여는 방법도 견준다."""
from pathlib import Path

areas = Path("check/areas")
s = (areas / "review-kinds.mjs").read_text(encoding="utf-8")


def put(old, new):
    global s
    assert s.count(old) == 1, old
    s = s.replace(old, new)


put("  await page(t, lines['가게 화면 만들기']);\n  await words(t, lines);\n  await media(t, lines);\n  await files(t, lines);\n  await shots(t, lines[SHOTS]);\n  await unfinished(t);\n",
    "  await alone(t, lines);\n")
s += r"""
import { spawnSync } from 'node:child_process';

const STEP = 3500, TIMES = +(process.env.TIMES || 25);

async function alone(t, lines) {
  const modes = (process.env.MODES || 'plop,light,shadow,embed,object,same').split(',');
  await open(t, lines['계약 문서 만들기']);
  await t.sees('#output iframe.pdf');
  const from = Date.now() + 8000;
  await t.page.evaluate(({ from, step, times, modes, pdf, text }) => {
    const roots = [document], walk = r => r.querySelectorAll('*').forEach(e => e.shadowRoot && (roots.push(e.shadowRoot), walk(e.shadowRoot)));
    walk(document);
    const one = q => roots.map(r => r.querySelector(q)).find(Boolean);
    const file = one('iframe.pdf').src.split('?')[0], src = n => `${file}?v=${n}`;
    const box = 'position:fixed;left:200px;top:100px;width:700px;height:560px;z-index:99999;border:0;background:#fff';
    const host = document.createElement('div'), root = host.attachShadow({ mode: 'open' });
    document.body.append(host);
    let now, kept;
    const show = {
      plop: () => one(`#tree [data-do="thread"][data-id="${pdf}"]`).click(),
      light: n => { now = Object.assign(document.createElement('iframe'), { src: src(n) }); now.style = box; document.body.append(now); },
      shadow: n => { now = Object.assign(document.createElement('iframe'), { src: src(n) }); now.style = box; root.append(now); },
      embed: n => { now = Object.assign(document.createElement('embed'), { type: 'application/pdf', src: src(n) }); now.style = box; document.body.append(now); },
      object: n => { now = Object.assign(document.createElement('object'), { type: 'application/pdf', data: src(n) }); now.style = box; document.body.append(now); },
      same: n => { if (!kept) { kept = document.createElement('iframe'); kept.style = box; document.body.append(kept); } kept.src = src(n); },
    };
    const hide = { plop: () => one(`#tree [data-do="thread"][data-id="${text}"]`).click(), same: () => { kept.src = 'about:blank'; } };
    modes.forEach((mode, m) => {
      for (let i = 0; i < times; i++) {
        const at = from + (m * times + i) * step - Date.now();
        setTimeout(() => show[mode](m * 1000 + i), at);
        setTimeout(() => (hide[mode] || (() => now.remove()))(), at + step - 500);
      }
      if (mode === 'same') setTimeout(() => kept.remove(), from + ((m + 1) * times) * step - 100 - Date.now());
    });
  }, { from, step: STEP, times: TIMES, modes, pdf: lines['계약 문서 만들기'].id, text: lines['안내 글 쓰기'].id });
  if (process.env.APART !== '0') await t.plop.browser.close();
  console.log('떼어 냄: ' + process.env.APART);
  const out = join(process.env.RUNNER_TEMP, 'press', 'shots');
  const r = spawnSync('pwsh', ['-NoProfile', '-File', join(process.env.GITHUB_WORKSPACE, '.github', 'pdf-look', 'eyes.ps1'), '-From', from, '-Step', STEP, '-Times', TIMES, '-Modes', modes.join(','), '-Out', out], { encoding: 'utf8' });
  console.log(r.stdout + r.stderr);
  process.exit(0);
}
"""
(areas / "pdf-look.mjs").write_text(s, encoding="utf-8")
