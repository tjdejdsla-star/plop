// Run with node tests/bubble_transition_test.cjs. All samples use the real web motion function.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const html = fs.readFileSync(process.env.PLOP_HTML || __dirname + '/../web/index.html', 'utf8');
const start = html.indexOf('function spreadPill(');
const end = html.indexOf('function bubSync(', start);
assert(start > 0 && end > start);
const spread = vm.runInNewContext(html.slice(start, end) + '\nspreadPill', {SLOW: 1.5});
const origin = vm.runInNewContext(html.slice(start, end) + '\npoolOffset');
const shader = html.split('<script id="fs" type="x-shader/x-fragment">')[1].split('</script>')[0];
assert.doesNotMatch(shader, /gPill|gFr\b|usePill/);
assert.match(shader, /pillLook\(vec3\(aG/);
for (const hz of [30, 60, 120]) {
  for (const [width, height] of [[84,44], [275,76], [338,280], [300,580]]) {
    for (const q of [false,true]) {
      const j = {w: 18.7, h: 18.7, vw: 0, vh: 0, q};
      let prev=origin(width,height,j.w,j.h);
      for (let i = 0; i <= 2*hz; ++i) {
        const {w,h} = j;
        spread(j,width,height,i/hz/1.5,1/hz);
        const [x,y]=origin(width,height,j.w,j.h);
        assert.equal(x, 0);   // 플롭-804: the water wells up at the bubble's left end and runs to the right; its left edge never moves
        if(j.w > 20 && j.w < .8*width) {
          assert(y < prev[1]);
          assert(x+j.w > prev[0]+w && y+j.h > prev[1]+h);
          const pw=(j.w-18.7)/(width-18.7), ph=(j.h-18.7)/(height-18.7);
          if (q) assert(Math.abs(pw-ph) < 1e-6);
          else assert(ph >= pw-1e-9);   // a new one swells up first and spreads sideways more slowly, so it stays a drop a little longer
        }
        prev=[x,y];
        assert(j.w >= w-1e-8 && j.h >= h-1e-8 && j.w <= width && j.h <= height);
        if (!i) assert(Math.abs(j.w-w) + Math.abs(j.h-h) < 1e-8);
      }
      assert.deepEqual([j.w,j.h,j.vw,j.vh],[width,height,0,0]);
    }
  }
  console.log('PASS', hz, 'Hz, new and reopened, four sizes');
}
