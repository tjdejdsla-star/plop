// 설정 › PC 의 키 보관소: 맡기기와 취소, 틀린 이름, 시험해 보기, 빼기, 그리고 키 값이 어디에도 남지 않는지.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { WIN } from '../plop.mjs';
import { open } from '../settings.mjs';

export const title = '키 보관소';
const NAME = 'shop-api', SECRET = 'plop-check-0123456789-wxyz';

export async function run(t) {
  await t.start();
  const show = async () => { await t.reload(); await open(t, 'mac'); };
  const keys = async () => (await t.get('/keybox')).keys;
  const form = '#wdS form[data-s3=kf]', line = '#wdS .s3kr:has-text("Shop-api")', ask = '#wdS .s3ask:has-text("Shop-api")';
  const put = async (name, value) => {
    await t.press('#wdS [data-s3=ka]');
    await t.write(`${form} [name=n]`, name);
    await t.write(`${form} [name=v]`, value);
    await t.press(`${form} [type=submit]`);
  };

  await t.check('키 더하기와 취소: 칸이 열리고, 취소하면 아무것도 맡기지 않음', async () => {
    await show();
    await t.press('#wdS [data-s3=ka]');
    await t.write(`${form} [name=n]`, NAME);
    await t.same(() => t.attr(`${form} [name=v]`, 'type'), 'password', '적는 동안 키 값이 화면에 보여요');
    await t.press(`${form} [data-s3=kx]`);
    await t.gone(form);
    await t.same(async () => (await keys()).length, 0, '취소했는데 맡겨졌어요');
  });
  await t.check('쓸 수 없는 이름: 까닭을 알리고 맡기지 않음', async () => {
    await show();
    await put('한글 이름', SECRET);
    await t.sees(/키 이름은 영문/);
    await t.same(async () => (await keys()).length, 0, '틀린 이름인데 맡겨졌어요');
  }, { fine: /POST \/keybox/ });
  await t.check('맡기기: 이름과 끝 네 글자만 보이고 다시 읽어도 그대로이며, 값은 화면과 답 어디에도 없음', async () => {
    await show();
    await put(NAME, SECRET);
    await t.sees(`${line} >> text=••••wxyz`);
    await show();
    await t.sees(`${line} >> text=••••wxyz`);
    if (JSON.stringify(await keys()).includes(SECRET) || (await t.page.content()).includes(SECRET)) throw Error('맡긴 값이 화면이나 답에 그대로 있어요');
  });
  await t.check('시험해 보기: 쓸 곳을 모르는 키는 바깥으로 보내지 않고 까닭을 적음', async () => {
    await show();
    await t.press(`${line} [data-s3=kbtest]`);
    await t.sees(`${line} >> text=/사용할 주소가 없어 테스트할 수 없어요/`);
  });
  await t.check('키 값은 자료 폴더의 어느 파일에도 글자 그대로 남지 않음', async () => {
    const files = readdirSync(t.plop.data, { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => join(f.parentPath ?? f.path, f.name));
    // 윈도우 밖에는 자격 증명 관리자가 없어 이 폴더가 그 노릇을 한다(os/unix.rs)
    const kept = WIN ? null : join(t.plop.data, 'secrets');
    const locked = join(t.plop.data, 'lock');   // 켜져 있는 동안 윈도우가 아무도 못 읽게 한다. 빈 파일이다
    const bare = files.filter(f => f !== locked && !(kept && f.startsWith(kept)) && readFileSync(f).includes(SECRET));
    if (bare.length) throw Error('키 값이 그대로 든 파일: ' + bare.map(f => f.slice(t.plop.data.length + 1)).join(', '));
  });
  await t.check('빼기: 되묻고, 취소하면 남고, 빼면 사라짐', async () => {
    await show();
    await t.press(`${line} [data-s3=kbask]`);
    await t.sees(ask + ' >> text=빼면 이 키를 쓰는 일이 멈춰요');
    await t.press(`${ask} [data-s3=kbno]`);
    await t.press(`${line} [data-s3=kbask]`);
    await t.press(`${ask} [data-s3=kbrm]`);
    await t.gone(line);
    await t.same(async () => (await keys()).length, 0, '뺐는데 남아 있어요');
    await show();
    await t.gone(line);
  });
}
