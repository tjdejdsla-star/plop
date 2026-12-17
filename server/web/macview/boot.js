/* 20초가 지나도 "연결하는 중"이면 다시 할 길을 보인다. app.js 나 novnc.js 를 못 받았을 때도 되게 따로 둔다. */
(function () {
  var timer = 0, $ = function (id) { return document.getElementById(id); };
  function watch() {
    clearTimeout(timer);
    if (document.body.dataset.state !== 'connecting') return;
    timer = setTimeout(function () {
      $('gateTitle').textContent = '연결하지 못했어요';
      $('gateText').textContent = '잠시 뒤에 다시 해 주세요.';
      $('retry').hidden = false;
      $('retry').addEventListener('click', function (e) { e.stopImmediatePropagation(); location.reload(); }, true);
    }, 20000);
  }
  new MutationObserver(watch).observe(document.body, { attributes: true, attributeFilter: ['data-state'] });
  watch();
})();
