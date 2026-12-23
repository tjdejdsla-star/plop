document.addEventListener('click', function (e) {
  var b = e.target.closest && e.target.closest('.copy-btn');
  if (!b) return;
  var c = b.closest('.code-card').querySelector('code'), t = c ? c.textContent : '', s = b.querySelector('span');
  function ok() {
    b.classList.add('ok');
    if (s) s.textContent = '복사됨';
    setTimeout(function () { b.classList.remove('ok'); if (s) s.textContent = '복사' }, 1500);
  }
  if (navigator.clipboard && navigator.clipboard.writeText) { navigator.clipboard.writeText(t).then(ok, function () {}); return }
  var a = document.createElement('textarea');
  a.value = t; document.body.appendChild(a); a.select();
  try { document.execCommand('copy'); ok() } catch (_) {}
  a.remove();
});
