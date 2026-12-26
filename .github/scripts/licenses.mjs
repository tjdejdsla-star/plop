// The licenses of every crate inside plop for Windows or the Mac, as one text file: node licenses.mjs windows|mac <out.txt>
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const [, , system, out] = process.argv;
const { targets, app, name } = {
  windows: { targets: ['x86_64-pc-windows-msvc'], app: ['plop-app', 'plop-core'], name: 'Windows' },
  mac: { targets: ['aarch64-apple-darwin', 'x86_64-apple-darwin'], app: ['plop-core'], name: 'Mac' },
}[system];
const ROOTS = { windows: app, 'windows/hwp': ['plop-hwp'] };
const FILE = /^(licen[sc]e|copying|notice|copyright|unlicense)/i;

/// The crates that end up in the programs: normal dependencies only, not the ones for building or testing.
function shipped(dir, roots, target) {
  const args = ['metadata', '--locked', '--format-version', '1', '--filter-platform', target, '--manifest-path', join(dir, 'Cargo.toml')];
  const { packages, resolve } = JSON.parse(execFileSync('cargo', args, { maxBuffer: 1 << 28 }));
  const byId = new Map(packages.map(p => [p.id, p])), nodes = new Map(resolve.nodes.map(n => [n.id, n]));
  const seen = new Set(), next = packages.filter(p => roots.includes(p.name)).map(p => p.id);
  if (next.length !== roots.length) throw new Error(`${dir}: ${roots} not found`);
  while (next.length) {
    const id = next.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some(k => k.kind === null)) next.push(d.pkg);
  }
  return [...seen].map(id => byId.get(id)).filter(p => p.source);
}

function texts(crate) {
  const dir = dirname(crate.manifest_path);
  const names = readdirSync(dir, { withFileTypes: true }).filter(f => f.isFile() && FILE.test(f.name)).map(f => f.name);
  if (crate.license_file && !names.includes(crate.license_file) && existsSync(join(dir, crate.license_file))) names.push(crate.license_file);
  return names.sort().map(n => readFileSync(join(dir, n), 'utf8').replace(/\r\n/g, '\n').trim());
}

const crates = new Map();
for (const target of targets) for (const [dir, roots] of Object.entries(ROOTS)) for (const p of shipped(dir, roots, target)) crates.set(`${p.name} ${p.version}`, p);
const list = [...crates].sort(([a], [b]) => a.localeCompare(b));
const same = new Map();   // the same text is printed once, under everyone it belongs to
for (const [name, p] of list) for (const t of texts(p)) same.set(t, [...(same.get(t) ?? []), name]);

const line = '-'.repeat(78);
const text = [
  `plop for ${name} is under the MIT License. It contains the open source software below.`, '',
  ...list.map(([crate, p]) => `${crate} | ${p.license ?? 'see the text below'} | ${p.repository ?? ''}`.trimEnd()),
  ...[...same].flatMap(([t, who]) => ['', line, who.join(', '), line, '', t]), '',
];
writeFileSync(out, text.join('\n'));
const bare = list.filter(([, p]) => !texts(p).length).map(([crate, p]) => `${crate} (${p.license})`);
console.log(`${list.length} crates, ${same.size} texts. Without a text of their own: ${bare.join(', ') || 'none'}`);
