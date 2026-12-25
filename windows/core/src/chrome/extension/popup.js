const $ = (id) => document.getElementById(id);

chrome.runtime.sendMessage({ do: 'state' }).then((on) => {
  $('head').textContent = on ? 'plop 과 이어져 있어요' : 'plop 과 이어져 있지 않아요';
  $('say').textContent = on ? 'plop 이 직접 연 탭에서만 일해요.' : 'plop 을 켜고 설정 › Mac › Mac 제어와 Google 의 Chrome 에서 연결해 주세요.';
});
