// 설정 › 권한의 "터미널에서 묻는 것도 plop 에서 답하기": 켜면 Claude Code 의 설정에 훅이 걸리고, 그 훅이 부르는 plop 이 정한 권한대로 답하는지 진짜로 불러 본다.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { flip, lit, open, permit, row, said, toggle } from '../settings.mjs';

export const title = '설정 › 권한 › 터미널에서 묻는 것도 답하기';
const NAME = 'Claude Code';
const THEIRS = { model: 'opus', hooks: { Stop: [{ hooks: [{ type: 'command', command: 'echo 끝' }] }] } };

export async function run(t) {
  // 점검하는 사람의 진짜 설정을 고치지 않게 빈 자리를 준다
  const box = join(t.plop.box, 'claude-home'), file = join(box, 'settings.json');
  await t.start({ env: { CLAUDE_CONFIG_DIR: box } });
  mkdirSync(box, { recursive: true });
  writeFileSync(file, JSON.stringify(THEIRS));
  const kept = () => JSON.parse(readFileSync(file, 'utf8'));
  const on = async () => (await t.state()).notice.ai_hook.claude?.on;

  await t.check('터미널의 Claude Code: 켜면 그 설정에 훅이 걸리고 다시 읽어도 켜져 있음', async () => {
    await open(t, 'perm');
    await t.sees(row(NAME));
    if (await lit(t, NAME)) throw Error('켜기 전인데 켜져 있어요');
    await flip(t, 'perm', NAME, true, on);
    const hooks = kept().hooks;
    if (!hooks.PermissionRequest || hooks.Stop.length !== 2) throw Error(`훅이 걸리지 않았어요: ${JSON.stringify(hooks)}`);
  });
  await t.check('건 훅을 부르면: Super 에서는 허용, Basic 에서는 그 AI 의 화면에 맡김', async () => {
    const ask = command => call(t, kept().hooks.PermissionRequest[0].hooks[0], { hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: { command }, cwd: t.plop.work });
    await permit(t, { level: 'super' });
    const yes = ask('npm install left-pad'), secret = ask('cat .env');
    if (yes !== 'allow' || secret) throw Error(`Super 에서 답이 달라요: ${yes}, 비밀 파일에는 ${secret}`);
    await permit(t, { level: 'basic' });
    const left = ask('npm install left-pad');
    if (left) throw Error(`사람이 정할 것에 답했어요: ${left}`);
  });
  await t.check('기다린다는 훅을 부르면 plop 에 알림이 남고, 끝나면 걷힘', async () => {
    const hooks = kept().hooks, m = { session_id: 'check-1', cwd: t.plop.work, message: 'Claude needs your permission' };
    const waits = async () => (await t.state()).msgs.some(m => m.nid === 'wait-claude-check-1' && m.unread && m.text.endsWith('허용할지 묻고 있어요'));
    call(t, hooks.Notification[0].hooks[0], m);
    await t.same(waits, true, '기다린다는 알림이 없어요');
    call(t, hooks.UserPromptSubmit[0].hooks[0], m);
    await t.same(waits, false, '기다린다는 알림이 걷히지 않아요');
  });
  await t.check('터미널의 Claude Code: 끄면 건 것만 빠지고 사용자의 것은 그대로', async () => {
    await open(t, 'perm');
    await flip(t, 'perm', NAME, false, on);
    if (JSON.stringify(kept()) !== JSON.stringify(THEIRS)) throw Error(`설정이 처음과 달라요: ${JSON.stringify(kept())}`);
  });
  await t.check('설정 파일이 깨져 있으면 고치지 않고 알려 줌', async () => {
    writeFileSync(file, '{"model": ');
    await t.press(toggle(NAME));
    await said(t, /설정 파일을 고치지 못했어요/);
    if (readFileSync(file, 'utf8') !== '{"model": ') throw Error('깨진 파일을 고쳤어요');
  }, { fine: /500 POST \/notify\/ai_hook/ });
}

/// Claude Code 가 부르듯 훅을 부른다. 답(allow, deny)이나, 말이 없으면 빈 글.
function call(t, hook, told) {
  if (!existsSync(hook.command)) throw Error(`훅이 부를 프로그램이 없어요: ${hook.command}`);
  const { PLOP_INSIDE, ...env } = { ...t.plop.env, PLOP_URL: t.plop.url, CLAUDE_CODE_ENTRYPOINT: 'cli' };
  const { status, stdout, stderr } = spawnSync(hook.command, hook.args, { input: JSON.stringify(told), env, encoding: 'utf8', timeout: 15000 });
  if (status !== 0) throw Error(`훅이 ${status} 로 끝났어요: ${stderr}`);
  return stdout.trim() ? JSON.parse(stdout).hookSpecificOutput.decision.behavior : '';
}
