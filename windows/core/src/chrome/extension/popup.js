const $ = (id) => document.getElementById(id);
const ask = (m) => chrome.runtime.sendMessage(m);

const WHY = {
  code: '연결 글이 맞지 않아요. plop 에서 다시 복사해 붙여 넣어 주세요.',
  away: 'plop 이 꺼져 있어요. plop 을 켠 뒤 다시 해 주세요.',
};

async function show(why) {
  const { on, key } = await ask({ do: 'state' });
  $('head').textContent = on ? 'plop 과 이어져 있어요' : key ? 'plop 을 기다리고 있어요' : 'plop 과 이어 주세요';
  $('say').textContent = why || (on ? 'plop 이 직접 연 탭에서만 일해요.' : key ? 'plop 이 켜지면 저절로 이어져요.' : 'plop 의 연결 글을 복사해 붙여 넣어 주세요.');
  $('pair').hidden = on;
  $('off').hidden = !key;
}

$('pair').addEventListener('submit', async (e) => {
  e.preventDefault();
  const got = await ask({ do: 'pair', code: $('code').value });
  show(got === 'on' ? '' : WHY[got] || WHY.code);
});
$('off').addEventListener('click', async () => {
  await ask({ do: 'forget' });
  show();
});
show();
