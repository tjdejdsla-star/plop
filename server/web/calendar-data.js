// The full page and compact calendar share one range, one visible date and one retry timer.
var calPending = null, calWake = null, calBackoff = {}, calFailed = {}, calAttempts = 0, calTarget = '';

function calNeed(selected, force) {
  const wide = typeof selected === 'string';
  if (!wide && (curV !== 'today' || document.documentElement.classList.contains('wd-on'))) return;
  const date = wide ? selected : calSel();
  const week = wkOf(date);
  const from = kAdd(week, -7), to = kAdd(week, 27);
  if (!live) {
    let changed = false;
    for (let key = from; key <= to; key = kAdd(key, 1)) {
      if (!DAYS[key]) { DAYS[key] = calDemo(key); changed = true; }
    }
    if (changed) calVer++;
    return;
  }
  if (calTarget !== week) {
    clearTimeout(calWake);
    calWake = null;
    calAttempts = 0;
    calTarget = week;
  }
  if (calPending) {
    if (!force && calPending.week === week && (!calPending.single || calPending.date === date)) {
      calPending.date = date;
      return;
    }
    calPending.abort.abort();
    calPending = null;
  }
  const now = Date.now();
  let needRange = force;
  if (!needRange && !(calBackoff[week] > now)) {
    for (let key = from; key <= to; key = kAdd(key, 1)) {
      if (!calAt[key] || now - calAt[key] > 300000) { needRange = true; break; }
    }
  }
  if (!needRange && (DAYS[date] || calFailed[date] > now)) return;
  if (force) {
    clearTimeout(calWake);
    calWake = null;
    delete calFailed[date];
  }
  const request = {week, from, to, date, abort: new AbortController(), single: !needRange, wide};
  calPending = request;
  calLoad(request);
}

async function calLoad(request) {
  const {week, from, to, abort, wide} = request;
  const read = async path => {
    const clock = setTimeout(() => abort.abort(), 12000);
    try {
      const result = await fetch(API + path, {signal: abort.signal});
      return result.ok ? await result.json() : null;
    } catch (_) { return null; }
    finally { clearTimeout(clock); }
  };
  if (!request.single) {
    const batch = await read('/days?from=' + from + '&to=' + to);
    if (calPending !== request) return;
    const rows = Array.isArray(batch?.days) ? batch.days.filter(d =>
      d && typeof d.day === 'string' && d.day >= from && d.day <= to) : [];
    if (rows.length) calPut(rows);
    // Sparse and old servers must not trigger another range fetch on each redraw.
    calBackoff[week] = Date.now() + 60000;
    if (batch?.filling && calAttempts < 6) {
      calAttempts++;
      clearTimeout(calWake);
      calWake = setTimeout(() => {
        if (calTarget !== week || document.hidden) return;
        if (wide) document.dispatchEvent(new Event('plop:calendar-retry'));
        else if (curV === 'today') calNeed(null, true);
      }, 2500);
    } else calAttempts = 0;
  }
  const key = request.date;
  if (!DAYS[key]) {
    request.single = true;
    const day = await read('/today?day=' + key);
    if (calPending !== request) return;
    if (day?.day === key) calPut([day]);
  }
  if (DAYS[key]) delete calFailed[key];
  else { calFailed[key] = Date.now() + 60000; calVer++; }
  calPending = null;
  if (wide) document.dispatchEvent(new Event('plop:calendar-loaded'));
  else if (curV === 'today') renderToday();
}
