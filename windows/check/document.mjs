// node windows/check/document.mjs — 인터넷과 앱을 열지 않고 배포하는 문서 양식을 그대로 검사한다.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)(process.env.PW || 'playwright');
const asset = name => readFileSync(new URL('../../server/skills/look/document.' + name, import.meta.url), 'utf8');
const fixture = `<!doctype html><html lang="ko"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>${asset('css')}</style><main>
<ol class="sequence sq across" id="lessons">${['대화','구도','편집','감상'].map((s,i)=>
  `<li><button class="step sq"><span class="node sq">${i+1}</span><span class="step-copy"><span class="step-name">${s}</span></span></button></li>`).join('')}</ol>
<div data-layout="auto" id="agenda"><div><time>09:30</time><span>준비</span></div><div><time>10:00</time><span>전시</span></div></div>
<section data-layout="choices" id="options"><article>서울</article><article>광주</article><article>부산</article><article>제주</article></section>
<div data-layout="auto" id="numbers"><div><data>3명</data></div><div><data>42명</data></div></div>
<div data-layout="auto" id="actions"><button>저장</button><button>다시 고르기</button></div>
<div data-layout="auto" id="notes"><p>관련 자료</p><p>주의 사항</p></div>
<div data-layout="auto" id="cards"><figure><img alt="연필"><figcaption>연필</figcaption></figure><figure><img alt="물감"><figcaption>물감</figcaption></figure></div>
<div data-layout="auto" id="todo"><label><input type="checkbox" checked> 파일 확인</label><label><input type="checkbox"> 제출</label></div>
<div class="tbl-wrap" id="prose"><table><thead><tr><th>과목</th><th>활동</th><th>자료</th></tr></thead>
<tbody><tr><td>미술</td><td>밑그림을 그린 후 구도를 두 가지로 바꾸고 차이를 설명한다.</td><td>활동지를 작성한 뒤 그림과 함께 제출한다.</td></tr></tbody></table></div>
<div class="tbl-wrap" id="scores"><table><thead><tr><th>팀</th><th>오전</th><th>오후</th></tr></thead>
<tbody><tr><td>가</td><td>3</td><td>6</td></tr></tbody></table></div>
<div class="tbl-wrap" id="merged"><table><thead><tr><th>시간</th><th>활동</th></tr></thead>
<tbody><tr><td colspan="2">함께 감상하기</td></tr></tbody></table></div>
<div data-layout="fixed"><div class="tbl-wrap" id="custom"><table><tr><td>인쇄용</td></tr></table></div></div>
<div data-layout="choices" hidden id="later"><div>가</div><div>나</div></div>
</main><script>${asset('js')}</script></html>`;
const browser = await chromium.launch({headless:true});
try {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', err => errors.push(err.message));
  await page.setContent(fixture);
  const settle = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))));
  const layout = id => page.locator('#'+id).getAttribute('data-fit');
  const main = page.locator('main');
  const body = await main.textContent();
  await page.locator('#lessons button').nth(1).focus();
  for (const width of [320,390,599,720,768,1280,390,1280]) {
    await page.setViewportSize({width,height:850});
    await settle();
    const narrow = width <= 720;
    const rects = await page.locator('#lessons li').evaluateAll(els => els.map(el => el.getBoundingClientRect().toJSON()));
    assert(rects.slice(1).every((r,i) => narrow ? r.x===rects[0].x && r.y>=rects[i].bottom : r.y===rects[0].y && r.x>=rects[i].right), '수업 순서 '+width);
    assert.equal(await layout('notes'),'list');
    assert.equal(await layout('todo'),'list');
    assert.equal(await layout('scores'),'table');
    assert.equal(await layout('merged'),'table');
    assert.equal(await layout('custom'),null);
    assert.equal(await layout('later'),null);
    assert.equal(await layout('agenda'),'agenda');
    if (width <= 390) assert.equal(await layout('prose'),'rows','width '+width);
    if (width >= 768) assert.equal(await layout('prose'),'table');
    assert.equal(await main.textContent(),body);
    assert(await page.evaluate(() => document.activeElement===document.querySelectorAll('#lessons button')[1]));
    assert(await page.evaluate(() => document.documentElement.scrollWidth<=innerWidth));
  }
  assert.equal(await layout('numbers'),'grid');
  assert.equal(await layout('cards'),'grid');
  assert.equal(await layout('actions'),'across');
  assert.equal(await layout('options'),'grid');
  // 창 너비가 일정한 채로 사이드바를 열고, 숨긴 탭을 보이고, 내용과 글꼴을 바꾼다.
  await main.evaluate(e => e.style.width='280px');
  await settle();
  assert.equal(await layout('lessons'),'list');
  assert.equal(await layout('options'),'list');
  assert.equal(await layout('prose'),'rows');
  await page.evaluate(() => {
    document.querySelector('main').style.width='';
    document.querySelector('#later').hidden=false;
    document.querySelector('#lessons .step-name').textContent='전시 작품을 두 점 고르고 공통점과 차이점을 이야기하기';
    document.querySelector('#agenda time').textContent='2027년 4월 18일 금요일 오전 10시 30분부터 오후 5시까지';
    document.querySelector('#actions button').textContent='서식과 모든 원본 첨부파일을 포함해서 다른 이름으로 저장';
  });
  await settle();
  assert.equal(await layout('lessons'),'list');
  assert.equal(await layout('agenda'),'list');
  assert.equal(await layout('actions'),'list');
  assert.equal(await layout('later'),'grid');
  await page.locator('#lessons .step-name').first().evaluate(e => e.textContent='준비');
  await settle();
  assert.equal(await layout('lessons'),'across');
  await main.evaluate(e => e.style.fontSize='32px');
  await settle();
  assert.equal(await layout('lessons'),'list');
  assert(await page.locator('#todo input').first().isChecked());
  await page.emulateMedia({media:'print'});
  assert(await page.locator('#prose thead').evaluate(e => e.getBoundingClientRect().width>1));
  assert.deepEqual(errors,[]);
  console.log('문서 배치, 전환, 확대와 인쇄 통과');
} finally { await browser.close(); }
