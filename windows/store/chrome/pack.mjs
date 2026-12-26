// Chrome 웹 스토어에 올릴 묶음을 만든다.
//   node windows/store/chrome/pack.mjs [둘 폴더] [--key 공개열쇠]
// 확장의 글은 windows/core/src/chrome/extension 이 원본이고, 여기서는 스토어에만 드는 것(아이콘, 두 나라 말의 이름과 설명)을 얹는다.
// manifest 의 key 는 뺀다: 처음 올리는 묶음에 있으면 스토어가 받지 않는다. 그래서 스토어의 번호는 폴더로 깐 것과 다르다.
// --key 는 스토어가 준 공개 열쇠를 넣어, 올리기 전에 스토어와 같은 번호로 깔아 볼 때만 쓴다(그 묶음은 올리지 않는다).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const source = path.join(here, '../../core/src/chrome/extension');
const ICONS = [16, 32, 48, 128];
const WORDS = 132; // 스토어가 받는 설명의 길이

export function pack(out, key = '') {
  const dir = path.join(out, 'plop');
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, 'icons'), { recursive: true });
  fs.cpSync(source, dir, { recursive: true });
  for (const n of ICONS) fs.copyFileSync(path.join(here, `icons/icon-${n}.png`), path.join(dir, `icons/icon-${n}.png`));
  for (const lang of ['ko', 'en']) {
    const read = (from) => JSON.parse(fs.readFileSync(path.join(from, '_locales', lang, 'messages.json'), 'utf8'));
    const all = { ...(fs.existsSync(path.join(source, '_locales')) ? read(source) : {}), ...read(here) };
    if (all.about.message.length > WORDS) throw new Error(`${lang}: 설명이 ${WORDS}자를 넘어요`);
    fs.mkdirSync(path.join(dir, '_locales', lang), { recursive: true });
    fs.writeFileSync(path.join(dir, '_locales', lang, 'messages.json'), `${JSON.stringify(all, null, 2)}\n`);
  }
  const { key: _, ...base } = JSON.parse(fs.readFileSync(path.join(source, 'manifest.json'), 'utf8'));
  const icons = Object.fromEntries(ICONS.map((n) => [n, `icons/icon-${n}.png`]));
  const { 128: big, ...bar } = icons;
  const manifest = { ...base, name: '__MSG_name__', description: '__MSG_about__', default_locale: 'en', icons, action: { ...base.action, default_icon: bar }, ...(key && { key }) };
  if (!/^\d+(\.\d+){0,3}$/.test(manifest.version)) throw new Error('판 번호가 숫자와 점이 아니에요');
  fs.writeFileSync(path.join(dir, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
  if (key) return { dir, manifest };
  const zip = path.join(out, `plop-chrome-${manifest.version}.zip`);
  fs.rmSync(zip, { force: true });
  execFileSync('zip', ['-q', '-X', '-r', zip, '.'], { cwd: dir });
  return { dir, zip, manifest };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const at = args.indexOf('--key');
  const key = at < 0 ? '' : args.splice(at, 2)[1];
  const made = pack(path.resolve(args[0] || 'store-out'), key);
  console.log(made.zip || made.dir, made.manifest.version);
}
