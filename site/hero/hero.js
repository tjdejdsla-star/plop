/* plop hero
   The first screen is only the drop: a line falls in, the drop thinks it over, then shares it out as tasks.
   One scroll closes a Mac window around that same drop, the next closes the window in until it is an iPhone; the page stops at each.
   One body, one drop, one list of tasks and one message box go all the way through; only their places change.
   The drop is the app's own: water.js is a copy of server/web/desktop/live.js, so it moves the same, is as clear,
   and bends what lies behind it. The screens are drawn from the Mac app and from the iPhone app 2.0.3.
   Sound is the app's water set (water.wav beside this file, in balance as it is): only from the water, only after a first touch, with a switch.
   Self-contained: brings its own CSS and builds its DOM inside <section id="plopHero">. The drawn screens live in a closed shadow
   tree: their words are part of a picture, and browser add-ons that mark every block of text would leave dots all over it. */
(()=>{
"use strict";
const root=document.getElementById("plopHero");if(!root)return;root.classList.add("plh-on");
const SRC=(document.currentScript&&document.currentScript.src)||document.baseURI,file=p=>new URL(p,SRC).href;
const REDUCE=matchMedia("(prefers-reduced-motion: reduce)").matches;

/* ---------- words: examples anyone could have, in the app's own terms ---------- */
const T={
  en:{
    ideas:[
      {t:"Fix sign-in, add a test and draft the release notes",in:"Web app",p:[
        {n:"Fix sign-in",ai:"claude",now:"Following the sign-in flow",end:"Applied, and sign-in works again",ask:{q:"Apply the sign-in fix?",d:"2 files changed, all tests pass",no:"Later",yes:"Apply"}},
        {n:"Add a test",ai:"codex",now:"Covering each way to sign in",end:"Added 6 sign-in tests"},
        {n:"Release notes",ai:"gemini",now:"Collecting what changed",end:"A short note is ready to post"}]},
      {t:"Compare the two proposals and draft a reply",in:"New office",p:[
        {n:"Compare proposals",ai:"gemini",now:"Weighing cost against dates",end:"The second one is two weeks faster"},
        {n:"Draft a reply",ai:"claude",now:"Matching your tone",end:"The reply is on its way",ask:{q:"Send this reply?",d:"It picks the second proposal and asks for dates",no:"Edit",yes:"Send"}}]},
      {t:"Compare places to stay in Jeju and find a good walk",in:"Jeju trip",p:[
        {n:"Compare places to stay",ai:"claude",now:"Weighing price against distance",end:"Saved the one by the sea",ask:{q:"Go with the one by the sea?",d:"The closest of the three, five minutes on foot",no:"See others",yes:"Choose it"}},
        {n:"Find a walk",ai:"gemini",now:"Looking for an easy trail",end:"Two hours from the forest to the beach"}]}
    ],
    old:{n:"Polish the invitation",ai:"claude",end:"Three tones to choose from",when:"Yesterday"},
    capM:"Track tasks on your Mac",capP:"Approve changes on your iPhone",
    rail:["Home","Studio","Your turn","Memo","Made","Automations","Log"],set:"Settings",find:"Search",
    past:"Past chat",turn:"Your turn",news:"New result",see:"Check",now:"Just now",
    ph:"Type a message",on:"Connected",use:"Usage",snd:["Turn sound on","Turn sound off"]
  },
  ko:{
    ideas:[
      {t:"로그인 오류 고치고 테스트 추가한 뒤 공지 써 줘",in:"웹 앱",p:[
        {n:"오류 수정",ai:"claude",now:"로그인 흐름을 따라가고 있어요",end:"고친 코드를 반영했어요",ask:{q:"로그인 수정을 반영할까요?",d:"파일 2개를 고쳤고 테스트를 통과했어요",no:"나중에",yes:"반영하기"}},
        {n:"테스트 추가",ai:"codex",now:"로그인하는 경우를 하나씩 적고 있어요",end:"로그인 테스트 6개를 더했어요"},
        {n:"공지 작성",ai:"gemini",now:"바뀐 점을 모으고 있어요",end:"짧은 공지를 써 두었어요"}]},
      {t:"두 제안서를 비교하고 답장 초안 써 줘",in:"새 사무실",p:[
        {n:"제안서 비교",ai:"gemini",now:"값과 일정을 견주고 있어요",end:"두 번째 제안이 2주 빨라요"},
        {n:"답장 작성",ai:"claude",now:"평소 말투에 맞추고 있어요",end:"답장을 보냈어요",ask:{q:"이 답장을 보낼까요?",d:"두 번째 제안으로 정하고 일정을 물었어요",no:"고치기",yes:"보내기"}}]},
      {t:"제주 숙소 비교하고 걷기 좋은 길도 찾아 줘",in:"제주 여행",p:[
        {n:"숙소 비교",ai:"claude",now:"세 곳의 값과 거리를 견주고 있어요",end:"바다 앞 숙소로 적어 두었어요",ask:{q:"바다 앞 숙소로 정할까요?",d:"세 곳 가운데 가장 가깝고 걸어서 5분이에요",no:"다른 후보",yes:"이걸로 하기"}},
        {n:"산책길 찾기",ai:"gemini",now:"걷기 쉬운 길을 고르고 있어요",end:"숲에서 해변까지 두 시간이면 돼요"}]}
    ],
    old:{n:"초대장 문구 정리",ai:"claude",end:"세 가지 말투로 나눠 두었어요",when:"어제"},
    capM:"Mac에서 작업별 진행 상황 확인",capP:"iPhone에서 변경 사항 승인",
    rail:["홈","작업실","내 차례","메모","만든 것","자동화","기록"],set:"설정",find:"찾기",
    past:"지난 대화",turn:"내 차례",news:"새 결과",see:"확인하기",now:"방금",
    ph:"메시지 입력",on:"연결됨",use:"사용량",snd:["소리 켜기","소리 끄기"]
  }
};
const AI={claude:["Claude","#d97757"],codex:["Codex","#10a37f"],gemini:["Gemini","#7d8cf6"]};
const lang=()=>(document.documentElement.lang||"en").toLowerCase().startsWith("ko")?"ko":"en";
let LANG=lang(),TX=T[LANG];

/* ---------- look. 12u is 12 points of a device; 14~16u goes from the Mac's 14 to the iPhone's 16 as one becomes the other ---------- */
const CSS=`
.plh{position:relative;padding:0;--w-card:#fff;--w-frame:#f7f7f7;--w-tile:#e4e4e4;--w-fill:#eaeae9;--w-strong:#1a1a1a;--w-ink:#3c3c3c;--w-ink2:#5f5f5f;--w-mute:#707070;--w-faint:#a3a3a3;--w-line:#e8e8e7;--w-edge:#d5d5d4;--w-focus:#a2a2a1;--w-go:#cfcfce;--w-on:#fff;
  --i-bg:#f4f4f4;--i-fill:#ebebeb;--i-fill2:#e6e6e6;--i-ink:#0b0b0b;--i-ink2:#3a3a3a;--i-mute:#646464;--i-faint:#bfbfbf;--i-line:#e2e2e2;--i-glass:#f8f8f8;--i-rim:rgba(0,0,0,.13);--i-body:#0d0d0e;--turn:#ffda42;--turnink:#1d1909}
.plh.night{--w-card:#242424;--w-frame:#1c1c1c;--w-tile:#333;--w-fill:#2e2e2e;--w-strong:#ececec;--w-ink:#c4c4c4;--w-ink2:#a0a0a0;--w-mute:#8f8f8f;--w-faint:#666;--w-line:#2f2f2f;--w-edge:#3d3d3d;--w-focus:#6a6a6a;--w-go:#3f3f3f;--w-on:#111;
  --i-bg:#000;--i-fill:#1f1f1f;--i-fill2:#2e2e2e;--i-ink:#f2f2f2;--i-ink2:#d0d0d0;--i-mute:#a6a6a6;--i-faint:#5c5c5c;--i-line:#222;--i-glass:#202020;--i-rim:rgba(255,255,255,.16);--i-body:#1b1b1d;--turn:#ffd60a}
.plh *{box-sizing:border-box}
.plh-set,.plh-stage{display:contents}
.plh-stick{position:sticky;top:0;height:100vh;height:100lvh;min-height:520px;overflow:hidden;background:var(--bg,#fff);contain:layout paint;-webkit-user-select:none;user-select:none;-webkit-tap-highlight-color:transparent}
.plh-sea{position:absolute;left:0;right:0;bottom:0;z-index:4;pointer-events:none}
.plh-sea canvas{display:block;width:100%;height:100%}
.plh-head{position:absolute;left:0;right:0;z-index:5;text-align:center;padding:0 20px;will-change:transform,opacity}
.plh-head>*{transform-origin:50% 100%;will-change:transform,opacity}
.plh.pre .plh-head>*{opacity:0}
.plh[data-got] .plh-hero{opacity:0!important}
.plh[data-got] .plh-sea{transition:opacity .5s ease}
.plh[data-got=open]:not(.moved) .plh-sea{opacity:0}
.plh-hero{position:absolute;inset:0;z-index:3;pointer-events:none;will-change:opacity;font-family:inherit}
.plh-idea{position:absolute;left:0;right:0;top:0;text-align:center;padding:0 22px;font-size:clamp(15px,1.5vw,20px);line-height:1.35;color:var(--ink);letter-spacing:-.012em;text-wrap:balance}
.plh-idea b{display:inline-block;font-weight:inherit;transform:translateY(-50%)}
.plh-idea i{display:inline-block;font-style:normal;white-space:nowrap}
.plh-idea span{display:inline-block;opacity:0;transform:translateY(7px);white-space:pre}
.plh-idea.in span{opacity:1;transform:none;transition:opacity .3s ease,transform .5s cubic-bezier(.2,.8,.2,1);transition-delay:calc(var(--i)*15ms)}
.plh-idea.go b{transform:translateY(-50%) scale(.1,.4);opacity:0;transition:transform .24s cubic-bezier(.6,0,.9,.4),opacity .2s ease-in}
.plh-tk{position:absolute;left:0;top:0;width:210px;margin-left:-105px;text-align:center;opacity:0;transform:translateY(7px);transition:opacity .35s ease,transform .5s cubic-bezier(.2,.8,.2,1)}
.plh-tk.on{opacity:1;transform:none}
.plh-tk b{display:block;font-weight:500;font-size:clamp(13px,1.15vw,16px);line-height:1.3;letter-spacing:-.012em;color:var(--ink);transition:color .4s ease}
.plh-tk small{display:inline-flex;align-items:center;gap:6px;font-size:12.5px;color:var(--body);margin-top:3px}
.plh .plh-tk .d{width:7px;height:7px}
.plh-tick{fill:none;stroke:var(--w-mute);stroke-width:2;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:24;stroke-dashoffset:24;transition:stroke-dashoffset .4s ease .12s}
.done>.plh-tick{stroke-dashoffset:0}
.plh-tk .plh-tick{position:absolute;left:50%;top:-33px;width:22px;height:22px;margin-left:-11px}
.plh-tk.done b{color:var(--body)}
.plh.nar .plh-tk{width:min(29vw,180px);translate:-50% 0;margin-left:0}
.plh.nar .plh-tk small{font-size:11.5px}
.plh-cap{position:absolute;left:0;right:0;top:0;z-index:3;text-align:center;padding:0 20px;opacity:0;pointer-events:none;will-change:transform,opacity;color:var(--ink);font-weight:600;font-size:var(--title);line-height:1.2;letter-spacing:-.04em;text-wrap:balance}

/* the one body: a window, later a phone */
.plh-shade,.plh-shell{position:absolute;left:0;top:0;z-index:0;transform-origin:0 0;will-change:transform;pointer-events:none}
.plh-shade{border:1px solid rgba(0,0,0,.02)} /* the picture covers it; were it transparent, Safari would not draw the picture either */
.plh-shade2{border:0;background:0 0/100% 100% no-repeat}
.plh-fade{position:absolute;left:0;right:0;top:calc(100vh - 64px);top:calc(100svh - 64px);bottom:0;z-index:0;pointer-events:none;background:linear-gradient(transparent,color-mix(in srgb,var(--bg,#fff) 62%,transparent) 30px,var(--bg,#fff) 60px)} /* the shadow ends before the page's edge does, or before the bar of a phone's browser */
.plh-shell div{position:absolute;background:var(--w-frame)}
.plh-win,.plh-in,.plh-phone{position:absolute;left:0;top:0;transform-origin:0 0;will-change:transform;pointer-events:none;font-family:"Pretendard Variable",Pretendard,"Apple SD Gothic Neo",system-ui,sans-serif;color:var(--w-ink);font-size:13u;line-height:1.35;letter-spacing:-.012em;word-break:keep-all;white-space:nowrap}
.plh-win svg,.plh-in svg,.plh-phone svg{display:block;fill:none;stroke:currentColor;stroke-width:1.6;stroke-linecap:round;stroke-linejoin:round}
.plh-win *,.plh-in *,.plh-phone *{white-space:nowrap;font-style:normal}
.plh-win{z-index:1}
/* On the first screen the devices lie ready behind this sheet of page, at their own size: drawn there once, they are only moved and stretched later.
   Shown for the first time at three times their size, a browser would draw them at that size, piece by piece, and flash where a piece is late */
.plh-cover{position:absolute;inset:0;z-index:2;background:var(--bg,#fff);will-change:transform;pointer-events:none}
.plh-win>div{position:absolute;will-change:transform}
.plh-win .plh-warm,.plh-phone .plh-warm{position:absolute;left:0;top:0;width:0;height:0;overflow:hidden;visibility:hidden}
.plh-warm b{font-size:14u;font-weight:600;letter-spacing:-.022em}.plh-warm p{margin:0;font-size:13u;letter-spacing:-.012em}.plh-warm i{font-size:15u;letter-spacing:-.018em}.plh-phone .plh-warm b{font-size:16u;font-weight:500}.plh-phone .plh-warm i{font-size:16u}
.plh .d,.plw-stat i{flex:none;width:6.6u;height:6.6u;background:radial-gradient(circle closest-side,var(--c,var(--w-ink)) calc(100% - .5px),transparent)}
.plh-ring{animation:plh-turn 1s linear infinite;fill:none;stroke:var(--w-strong);stroke-width:1.5;stroke-linecap:round;stroke-dasharray:22.81 31.416}
.plh:not(.moved) .plh-ring{animation-play-state:paused}
@keyframes plh-turn{to{transform:rotate(360deg)}}

/* Mac: top bar, side bar, what to check, status */
.plw-top{left:0;right:0;top:0;height:49u}
.plw-tl i{position:absolute;top:9u;width:14u;height:14u;border-radius:50%;box-shadow:inset 0 0 0 .5px rgba(0,0,0,.14)}
.plw-tl i:nth-child(1){left:9u;background:#ff5f57}.plw-tl i:nth-child(2){left:32u;background:#febc2e}.plw-tl i:nth-child(3){left:55u;background:#28c840}
.plw-logo,.plh-sym{background:var(--w-strong);-webkit-mask:var(--src) center/contain no-repeat;mask:var(--src) center/contain no-repeat}
.plw-logo{position:absolute;left:78u;top:13u;width:63u;height:20.5u}
.plw-top>svg{position:absolute;top:15u;width:18u;height:18u;color:var(--w-faint)}
.plw-top .bk{left:157u}.plw-top .fw{left:189u}.plw-top .tn{right:15u;color:var(--w-ink);width:19u;height:19u}
.plw-find{position:absolute;left:50%;top:8u;width:410u;height:31u;margin-left:-205u;border-radius:9u;background:var(--w-tile);color:var(--w-ink2);display:flex;align-items:center;gap:8u;padding:0 13u 0 11u;font-size:13.5u}
.plw-find svg{width:17u;height:17u;stroke-width:1.7}
.plw-find em{margin-left:auto;font-size:12u;letter-spacing:.06em}
.plw-rail{left:0;top:0;width:69u;bottom:0}
.plw-rail div{position:absolute;left:6u;top:calc(var(--u)*(55 + 54*var(--n)));width:56u;height:52u;border-radius:10u;display:flex;flex-direction:column;align-items:center;padding-top:7u;gap:3u;color:var(--w-ink2);font-size:10.8u;font-weight:500;letter-spacing:-.02em;line-height:14u}
.plw-rail svg{width:21u;height:21u}
.plw-rail .now{background:var(--w-tile);color:var(--w-strong);font-weight:700}
.plw-rail .plh-sym{width:21u;height:21u}
.plw-rail em{position:absolute;left:33u;top:2u;min-width:17.5u;height:17.5u;border-radius:9u;background:var(--turn);color:var(--turnink);font-size:11u;font-weight:700;line-height:17.5u;text-align:center;letter-spacing:0;opacity:0;scale:.4;transition:opacity .2s ease,scale .4s cubic-bezier(.3,1.6,.5,1)}
.turn .plw-rail em{opacity:1;scale:1}
.plw-rail .end{top:auto;bottom:30u;will-change:transform}.plw-rail .kb{bottom:78u}
.plw-pane,.plw-side{width:342u;border-radius:12u;transform-origin:0 0}
.plw-pane{background:var(--w-card);box-shadow:0 0 0 .5px var(--w-line)}
.plw-side{overflow:hidden}
.plw-side .hd{height:44u;border-bottom:1px solid var(--w-line);display:flex;align-items:center;padding-left:7u;font-size:13.5u;color:var(--w-ink2);font-weight:500}
.plw-side .hd b{display:flex;align-items:center;gap:7u;height:30u;padding:0 10u;border-radius:9u;background:var(--w-fill);color:var(--w-strong);font-weight:650;margin-right:14u}
.plw-side .hd i{color:var(--w-mute);font-weight:500;font-variant-numeric:tabular-nums}
.plw-lb{height:35u;padding:13u 0 0 21u;font-size:12.5u;line-height:18u;font-weight:500;color:var(--w-ink2)}
.plh-fold{display:grid;grid-template-rows:0fr;opacity:0;transition:grid-template-rows .5s cubic-bezier(.25,.9,.3,1),opacity .3s ease}
.plh-fold.on{grid-template-rows:1fr;opacity:1}
.plh-fold>div{overflow:hidden;min-height:0}
.plw-ask{margin:1px 9u 8u;height:113u;border:1px solid var(--w-edge);border-radius:14u;padding:11u 13u 0;position:relative;color:var(--w-mute)}
.plw-ask p,.plw-nw p{margin:0;color:inherit;font-size:13u;line-height:18u;display:flex;align-items:center;gap:7u;letter-spacing:-.012em}
.plw-ask p em{margin-left:auto;font-size:12.5u}
.plw-ask strong{display:block;margin-top:6u;font-size:14.5u;line-height:20u;font-weight:650;letter-spacing:-.022em;color:var(--w-strong)}
.plw-ask .bt{position:absolute;right:13u;bottom:13u}
.plh .bt{height:33u;padding:0 13u;border-radius:17u;display:flex;align-items:center;background:var(--w-strong);color:var(--w-on);font-size:13u;font-weight:600;transition:transform .16s ease,opacity .16s ease}
.plh .bt.hit{transform:scale(.94);opacity:.72}
.plw-nw{padding:5u 14u 7u 21u;position:relative}
.plw-nw b{flex:1;font-size:14u;line-height:19u;font-weight:600;letter-spacing:-.02em;color:var(--w-ink);overflow:hidden;text-overflow:ellipsis}
.plw-nw p:first-child{color:var(--w-mute);font-size:12u}
.plw-nw p+p{display:block;overflow:hidden;text-overflow:ellipsis;padding-left:13.5u;color:var(--w-mute)}
.plw-stat{left:0;height:27u;display:flex;align-items:center;justify-content:flex-end;gap:24u;padding-right:17u;font-size:12u;color:var(--w-ink2)}
.plw-stat span{display:flex;align-items:center;gap:7u}
.plw-stat i{width:5.5u;height:5.5u}
/* the smaller window: the same places, closer together, and signs without their names */
.mini .plw-find{width:250u;margin-left:-125u}
.mini .plw-rail{width:56u}
.mini .plw-rail div{left:8u;top:calc(var(--u)*(51 + 42*var(--n)));width:40u;height:38u;padding-top:8.5u}
.mini .plw-rail .end{top:auto;bottom:12u}
.mini .plw-rail span,.mini .plw-rail .kb,.mini .plw-stat{display:none}
.mini .plw-rail em{left:23u;top:0}
.mini .plw-pane,.mini .plw-side{width:226u}
.mini .plh-cmp,.mini .plw-ask{border-width:.67px}

/* what both screens share: the paper, the tasks, the message box. Laying out words at a new size in every frame is slow work, so on the way from one screen
   to the other they keep the size of the nearer one (--tu, and --tm 0 or 1; what is not seen half-way, --su or --xu and --xm) and are stretched to the size in between (--kt, --kp). What fades in its own time changes half-way too, or a new fade would begin in every frame */
.plh-in{z-index:1}
.plh-card,.plh-rows{position:absolute;left:0;top:0}
.plh-card{transform-origin:0 0;will-change:transform}
.plh-card i{position:absolute;inset:0;border-radius:inherit;background:var(--bg,#fff);will-change:opacity}
.plh-rows{will-change:opacity}
.plh-row{position:absolute;left:0;top:0;width:0;height:0;transition:opacity .3s ease;opacity:0;will-change:transform,opacity}
.plh-row.on{opacity:1}
.plh-row>*{position:absolute}
.plh-row .t{left:0;top:0;translate:26~25.3u -17.6~-20.3u;transform-origin:0 0;scale:var(--kt);will-change:transform;transform:translateY(5u);transition:transform .5s cubic-bezier(.2,.8,.2,1)}
.plh-row.on .t{transform:none}
.plh-row b{display:block;font-size:calc(var(--tu)*(14 + 2*var(--tm)));line-height:calc(var(--tu)*(17.6 + 4.4*var(--tm)));font-weight:calc(600 - 100*var(--tm));letter-spacing:-.022em;color:color-mix(in srgb,var(--w-strong),var(--i-ink) calc(var(--tm)*100%));transition:color .4s ease}
.plh-row p{margin:0;display:flex;align-items:center;transform-origin:0 0;translate:0 var(--py);scale:var(--kp);will-change:transform;font-size:calc(var(--tu)*13);line-height:calc(var(--tu)*(17.6 + 2.4*var(--tm)));color:var(--w-mute);letter-spacing:-.012em}
.plh-row p .d{width:calc(var(--tu)*6.5*var(--m));height:calc(var(--tu)*6.5);margin-right:calc(var(--tu)*6.5*var(--m));opacity:var(--m)}
.plh-row p u{width:calc(var(--tu)*40*var(--m));height:calc(var(--tu)*3);margin-left:calc(var(--tu)*11*var(--m));border-radius:calc(var(--tu)*2);opacity:var(--m);background:linear-gradient(var(--w-ink),var(--w-ink)) 0/var(--f,20%) 100% no-repeat var(--i-line);transition:background-size 1.4s cubic-bezier(.3,.7,.2,1);text-decoration:none}
.plh-row .in,.plh-row .ai{top:-10u;font-size:calc(var(--su)*13);line-height:calc(var(--su)*20);color:var(--w-ink2);display:flex;align-items:center;gap:8u;opacity:calc(1 - 5*var(--m))}
.plh-row .in{left:var(--cin)}.plh-row .ai{left:var(--cai);opacity:calc(1 - 10*var(--m))} /* gone before the ring passes over it */
.plh-row .rg{left:calc(var(--crg)*1px);top:-6~-5u;margin-left:-6~-5.5u;width:12~11u;height:12~11u;transition:opacity .25s ease}
.plh-row .plh-tick{left:-10u;top:-10u;width:20u;height:20u}
.plh-row.done .rg{opacity:0}
.plh-row.done b{color:var(--w-mute)}
.plh-row.done p u{opacity:0}
.plh-cmp{position:absolute;will-change:transform,opacity;background:color-mix(in srgb,var(--w-card),var(--i-glass) calc(var(--m)*100%));border:1px solid var(--w-edge);border-color:color-mix(in srgb,var(--w-edge),var(--i-rim) calc(var(--tm)*100%));transition:border-color .25s ease;color:var(--w-ink)}
.plh-cmp.has{border-color:color-mix(in srgb,var(--w-focus),var(--i-rim) calc(var(--tm)*100%))}
.plh-cmp>*{position:absolute}
.plh-cmp .tx{left:calc(var(--xu)*(17 + 82*var(--xm)));right:calc(var(--xu)*(17 + 41*var(--xm)));top:12~13u;height:calc(var(--xu)*22);opacity:max(1 - 5*var(--m),4*var(--m) - 3);overflow:hidden;font-size:calc(var(--xu)*(15 + var(--xm)));line-height:calc(var(--xu)*22);letter-spacing:-.018em;color:color-mix(in srgb,var(--w-mute),var(--i-faint) calc(var(--m)*100%))}
.plh-cmp .tx span{display:inline-block;transition:opacity .16s ease}
.plh-cmp.has .tx{color:var(--w-strong)}
.plh-cmp.out .tx span{opacity:0}
.plh-cmp .tx::before{content:"";position:absolute;left:0;top:2u;width:1.5px;height:18u;background:var(--w-strong);opacity:0}
.plh-cmp .c{left:27u;bottom:6~4.5u;width:38u;height:38u;margin-left:-19u;border-radius:50%;display:grid;place-items:center}
.plh-cmp .c::before{content:"";position:absolute;inset:0;border-radius:50%;background:var(--i-fill2);opacity:var(--m)}
.plh-cmp .c svg{position:relative;width:20u;height:20u;stroke-width:1.7}
.plh-cmp .c+.c{left:62~71.6u}
.plh-cmp .c+.c svg{width:20~13u;height:20~13u;stroke-width:calc(1.7 + 1.2*var(--m));color:color-mix(in srgb,var(--w-ink),var(--i-mute) calc(var(--m)*100%))}
.plh-cmp .pj{left:87u;bottom:15u;height:20u;display:flex;align-items:center;color:var(--w-ink2);opacity:calc(1 - 6*var(--m))}
.plh-cmp .pj svg{width:19u;height:19u;stroke-width:1.6}
.plh-cmp .pj.end{left:auto;right:56u;gap:16u}
.plh-cmp .go{right:12~8.5u;bottom:9~4.5u;width:32~38u;height:32~38u;border-radius:50%;background:var(--w-go);display:grid;place-items:center;overflow:hidden}
.plh-cmp .go::before{content:"";position:absolute;inset:0;background:color-mix(in srgb,var(--w-strong),var(--i-ink) calc(var(--tm)*100%));opacity:var(--tm);transition:opacity .2s ease}
.plh-cmp .go svg{grid-area:1/1;position:relative;width:18~22u;height:18~22u;stroke-width:2;color:var(--w-card);transition:opacity .2s ease}
.plh-cmp .go .up{opacity:calc(1 - var(--tm))}
.plh-cmp .go .mc{opacity:var(--tm);stroke-width:2.1}
.plh-cmp.has .go::before,.plh-cmp.has .go .up{opacity:1}
.plh-cmp.has .go .mc{opacity:0}

/* iPhone: what only the phone has */
.plh-phone{z-index:2;width:402u;height:874u;border-radius:62u;overflow:hidden;opacity:0;color:var(--i-ink);will-change:transform,opacity}
.plh-phone>*,.plp-turn>*{position:absolute}
.plp-time{left:73u;top:21.5u;translate:-50% 0;font-size:18.6u;line-height:22u;font-weight:600;letter-spacing:-.01em}
.plp-isle{left:139u;top:14u;width:124u;height:36u;border-radius:18u;background:#000}
.plh.night .plp-isle{background:#0c0c0c}
.plh-phone .plp-bar{right:32.4u;top:24.5u;width:85u;height:15.7u;fill:currentColor;stroke:none}
.plp-rd{width:44u;height:44u;margin:-22u 0 0 -22u;border-radius:50%;background:var(--i-glass);box-shadow:inset 0 0 0 .75px var(--i-rim),0 3u 9u rgba(0,0,0,.05);display:grid;place-items:center}
.plp-rd svg{width:23u;height:23u;stroke-width:1.7}
.plp-rd.r svg{width:27u;height:27u;stroke-width:1.6}
.plp-rd.l{left:29.7u;top:87.4u}.plp-rd.r{left:372.3u;top:87.4u}
.plh-phone .rg{left:201u;top:87.4u;width:11u;height:11u;margin:-5.5u 0 0 -5.5u;opacity:0;transition:opacity .3s ease}
.busy .plh-phone .rg{opacity:1}
.plp-pill{left:201u;top:414.5u;height:48u;translate:-50% -50%;padding:0 11u 0 20u;border-radius:19u;background:var(--turn);color:var(--turnink);display:flex;align-items:center;gap:9u;font-size:15.5u;font-weight:600;letter-spacing:-.02em;opacity:0;scale:.7;transition:opacity .22s ease,scale .5s cubic-bezier(.3,1.5,.5,1)}
.turn .plp-pill{opacity:1;scale:1}
.turn .plp-pill.hit{scale:.95;opacity:.8;transition-duration:.14s}
.plp-pill i{width:22u;height:22u;border-radius:50%;background:var(--turnink);color:var(--turn);font-size:12u;line-height:22u;text-align:center;letter-spacing:0}
.plp-pill svg{width:15u;height:15u;stroke-width:2.2;margin-left:-3u;opacity:.65}
.plp-tabs{left:0;right:0;top:808u;height:42u;color:var(--i-ink)}
.plp-tabs i{position:absolute;left:60.6u;top:0;width:64u;height:42u;border-radius:21u;background:#fff;box-shadow:0 4u 9u rgba(0,0,0,.13)}
.plh.night .plp-tabs i{background:#3a3a3a;box-shadow:inset 0 0 0 .75px rgba(255,255,255,.08)}
.plp-tabs svg,.plp-tabs .plh-sym{position:absolute;top:21u;width:25u;height:25u;margin:-12.5u 0 0 -12.5u;stroke-width:1.7;opacity:.5}
.plp-tabs .plh-sym{left:92.6u;opacity:1;width:22u;height:22u;margin:-11u 0 0 -11u}
.plp-tabs svg:nth-of-type(1){left:164.6u}.plp-tabs svg:nth-of-type(2){left:236.8u}.plp-tabs svg:nth-of-type(3){left:308.8u}
.plp-turn{inset:0;background:var(--i-bg);transform:translateX(102%);visibility:hidden;transition:transform .46s cubic-bezier(.25,.9,.3,1),visibility 0s .46s;box-shadow:-1px 0 0 var(--i-line)}
.open .plp-turn{transform:none;visibility:visible;transition-delay:0s}
.plp-turn h6{left:0;right:0;top:76u;margin:0;text-align:center;font-size:17u;line-height:23u;font-weight:600;letter-spacing:-.02em}
.plp-turn p,.plp-turn strong{left:20u;margin:0;letter-spacing:-.018em}
.plp-turn .w{top:124u;display:flex;align-items:center;gap:7u;font-size:13u;line-height:18u;color:var(--i-mute)}
.plp-turn strong{top:143u;font-size:16.5u;line-height:23u;font-weight:600}
.plp-turn .y{top:169u;font-size:15u;line-height:22u;color:var(--i-ink2)}
.plp-turn .bs{left:20u;top:203u;display:flex;gap:9u}
.plp-turn .bt{height:33u;padding:0 14u;background:var(--i-ink);color:var(--i-bg);font-weight:500}
.plp-turn .bt:first-child{background:var(--i-fill);color:var(--i-ink)}
.plp-turn hr{left:20u;right:0;top:253u;margin:0;border:0;height:1px;background:var(--i-line)}
.plp-tap{width:46u;height:46u;margin:-23u 0 0 -23u;border-radius:50%;background:rgba(90,90,90,.34);opacity:0;scale:1.5}
.plp-tap.go{animation:plh-tap .56s ease both}
@keyframes plh-tap{0%{opacity:0;scale:1.6}38%{opacity:1;scale:1}62%{opacity:1;scale:.9}100%{opacity:0;scale:1.25}}

.plh-snd{position:absolute;right:16px;z-index:6;width:38px;height:38px;padding:0;border:0;border-radius:50%;background:none;color:var(--body);cursor:pointer;display:grid;place-items:center;transition:color .2s ease,opacity .5s ease;-webkit-tap-highlight-color:transparent}
.plh-snd:hover{color:var(--ink)}
.plh-snd:focus-visible{outline:2px solid var(--ink);outline-offset:1px}
.plh-snd svg{width:20px;height:20px;fill:none;stroke:currentColor;stroke-width:1.6;stroke-linecap:round;stroke-linejoin:round}
.plh-snd path{transition:opacity .2s ease}
.plh-snd .x,.plh-snd[aria-pressed=false] .w{opacity:0}
.plh-snd[aria-pressed=false] .x{opacity:1}
.plh.pre .plh-snd{opacity:0}
.plh.nar .plh-snd{right:8px}
/* a phone's browser shows a strip of the page behind its lower bar, more than 100lvh: the next part must not peek in there */
@media (hover:none) and (pointer:coarse){.plh{padding-bottom:72px}}
.plh.still{height:300vh}
.plh.still .plh-snd{display:none}
@media (prefers-reduced-motion:reduce){.plh *{transition:none!important;animation:none!important}}
`.replace(/(-?[\d.]+)~(-?[\d.]+)u\b/g,(_,a,b)=>`calc(var(--u)*(${a} + ${+(b-a).toFixed(3)}*var(--m)))`).replace(/(-?\d*\.?\d+)u\b/g,"calc(var(--u)*$1)");
document.head.appendChild(Object.assign(document.createElement("style"),{textContent:CSS}));

/* ---------- small tools ---------- */
const clamp=(v,a,b)=>v<a?a:v>b?b:v,lerp=(a,b,t)=>a+(b-a)*t,seg=(x,a,b)=>clamp((x-a)/(b-a),0,1);
const sstep=u=>u*u*(3-2*u),smoother=u=>u*u*u*(u*(u*6-15)+10);
const el=(cls,html="",tag="div")=>{const e=document.createElement(tag);e.className=cls;e.innerHTML=html;return e};
/* the app's own line icons (server/web/desktop/core.js); "=" is a filled part */
const ICON={
  wb:"M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M9.25 5v14|M9.25 12h11.25",
  tray:"M3.75 13.4 6 7.05A3 3 0 0 1 8.83 5.05h6.34A3 3 0 0 1 18 7.05l2.25 6.35v2.85a2.75 2.75 0 0 1-2.75 2.75h-11a2.75 2.75 0 0 1-2.75-2.75z|M3.75 13.4h4.35c.5 0 .8.3.95.7a3.1 3.1 0 0 0 5.9 0c.15-.4.45-.7.95-.7h4.35",
  note:"M6.75 4.5h10.5a2.75 2.75 0 0 1 2.75 2.75v9.5a2.75 2.75 0 0 1-2.75 2.75h-10.5a2.75 2.75 0 0 1-2.75-2.75v-9.5a2.75 2.75 0 0 1 2.75-2.75z|=M6.75 4.5h10.5A2.75 2.75 0 0 1 20 7.25V9H4V7.25A2.75 2.75 0 0 1 6.75 4.5z|M7.5 12.4h9|M7.5 15.9h5.5",
  box:"M12 3.6l7.5 4.15v8.5L12 20.4l-7.5-4.15v-8.5z|M4.5 7.75 12 11.9l7.5-4.15|M12 11.9v8.5|M8.2 5.7l7.55 4.15",
  loop:"M3.75 11.5v-.75A3.5 3.5 0 0 1 7.25 7.25h9|M20.25 12.5v.75a3.5 3.5 0 0 1-3.5 3.5h-9|=M16.25 4.2v6.1a.5.5 0 0 0 .8.4l3.9-3.05a.5.5 0 0 0 0-.8l-3.9-3.05a.5.5 0 0 0-.8.4z|=M7.75 13.7v6.1a.5.5 0 0 1-.8.4l-3.9-3.05a.5.5 0 0 1 0-.8l3.9-3.05a.5.5 0 0 1 .8.4z",
  record:"M4.75 11.25A7.75 7.75 0 1 1 7.15 17.7|=M2.5 10.5h4.6a.45.45 0 0 1 .35.75l-2.3 2.7a.45.45 0 0 1-.7 0l-2.3-2.7a.45.45 0 0 1 .35-.75z|M12.5 7.75V12l2.75 1.9",
  keyb:"M5.75 6h12.5a2.75 2.75 0 0 1 2.75 2.75v6.5a2.75 2.75 0 0 1-2.75 2.75h-12.5a2.75 2.75 0 0 1-2.75-2.75v-6.5a2.75 2.75 0 0 1 2.75-2.75z|=M7.5 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M10.15 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M12.8 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M15.45 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M18.1 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|M8.5 14.25h7",
  settings:"M12 3.3L12.2 3.3L12.5 3.3L12.8 3.3L13.1 3.4L13.3 3.6L13.5 4.1L13.6 4.8L13.7 5.3L13.9 5.5L14.1 5.7L14.3 5.8L14.5 5.8L14.7 5.9L14.9 6.0L15.1 6.0L15.4 6.0L15.8 5.7L16.4 5.3L16.9 5.1L17.2 5.1L17.5 5.2L17.7 5.4L17.9 5.6L18.1 5.8L18.3 6.0L18.5 6.2L18.7 6.5L18.8 6.7L18.8 7.0L18.6 7.5L18.2 8.1L17.9 8.5L17.9 8.8L17.9 9.0L18.0 9.2L18.1 9.4L18.2 9.6L18.2 9.8L18.4 10.0L18.6 10.2L19.1 10.3L19.8 10.4L20.3 10.6L20.5 10.8L20.6 11.1L20.6 11.4L20.6 11.7L20.6 12L20.6 12.2L20.6 12.5L20.6 12.8L20.5 13.1L20.3 13.3L19.8 13.5L19.1 13.6L18.6 13.7L18.4 13.9L18.2 14.1L18.2 14.3L18.1 14.5L18.0 14.7L17.9 14.9L17.9 15.1L17.9 15.4L18.2 15.8L18.6 16.4L18.8 16.9L18.8 17.2L18.7 17.5L18.5 17.7L18.3 17.9L18.1 18.1L17.9 18.3L17.7 18.5L17.5 18.7L17.2 18.8L16.9 18.8L16.4 18.6L15.8 18.2L15.4 17.9L15.1 17.9L14.9 17.9L14.7 18.0L14.5 18.1L14.3 18.2L14.1 18.2L13.9 18.4L13.7 18.6L13.6 19.1L13.5 19.8L13.3 20.3L13.1 20.5L12.8 20.6L12.5 20.6L12.2 20.6L12 20.6L11.7 20.6L11.4 20.6L11.1 20.6L10.8 20.5L10.6 20.3L10.4 19.8L10.3 19.1L10.2 18.6L10.0 18.4L9.8 18.2L9.6 18.2L9.4 18.1L9.2 18.0L9.0 17.9L8.8 17.9L8.5 17.9L8.1 18.2L7.5 18.6L7.0 18.8L6.7 18.8L6.5 18.7L6.2 18.5L6.0 18.3L5.8 18.1L5.6 17.9L5.4 17.7L5.2 17.5L5.1 17.2L5.1 16.9L5.3 16.4L5.7 15.8L6.0 15.4L6.0 15.1L6.0 14.9L5.9 14.7L5.8 14.5L5.8 14.3L5.7 14.1L5.5 13.9L5.3 13.7L4.8 13.6L4.1 13.5L3.6 13.3L3.4 13.1L3.3 12.8L3.3 12.5L3.3 12.2L3.3 12L3.3 11.7L3.3 11.4L3.3 11.1L3.4 10.8L3.6 10.6L4.1 10.4L4.8 10.3L5.3 10.2L5.5 10.0L5.7 9.8L5.8 9.6L5.8 9.4L5.9 9.2L6.0 9.0L6.0 8.8L6.0 8.5L5.7 8.1L5.3 7.5L5.1 7.0L5.1 6.7L5.2 6.5L5.4 6.2L5.6 6.0L5.8 5.8L6.0 5.6L6.2 5.4L6.5 5.2L6.7 5.1L7.0 5.1L7.5 5.3L8.1 5.7L8.5 6.0L8.8 6.0L9.0 6.0L9.2 5.9L9.4 5.8L9.6 5.8L9.8 5.7L10.0 5.5L10.2 5.3L10.3 4.8L10.4 4.1L10.6 3.6L10.8 3.4L11.1 3.3L11.4 3.3L11.7 3.3z|M14.7 12a2.7 2.7 0 1 1-5.5 0 2.7 2.7 0 1 1 5.5 0z",
  tune:"M4 6.5h9|M17.5 6.5H20|M4 12h2.5|M11 12h9|M4 17.5h9|M17.5 17.5H20|M17.25 6.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M10.75 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M17.25 17.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z",
  plus:"M12 5v14|M5 12h14",
  back:"M14.75 5.5 8.25 12l6.5 6.5",
  fwd:"M9.25 5.5l6.5 6.5-6.5 6.5",
  up:"M12 19V5.25|M6 11.25l6-6 6 6",
  search:"M17 10.75a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 1 1 12.5 0z|M15.35 15.35 20 20",
  talk:"M6.75 4.5h10.5A2.75 2.75 0 0 1 20 7.25v7A2.75 2.75 0 0 1 17.25 17H12.1l-3.25 3c-.3.3-.85.05-.85-.35V17H6.75A2.75 2.75 0 0 1 4 14.25v-7A2.75 2.75 0 0 1 6.75 4.5z",
  folder:"M3.5 8.25V7.5a2.5 2.5 0 0 1 2.5-2.5h3.1c.7 0 1.35.25 1.85.75l.9.85c.5.45 1.15.7 1.85.7H18a2.5 2.5 0 0 1 2.5 2.5v6.7a2.5 2.5 0 0 1-2.5 2.5H6a2.5 2.5 0 0 1-2.5-2.5z|M3.5 10h17",
  shield:"=M12 3.5L19.08 6.1V11.53C19.08 16.01 15.54 19.08 12 20.5C8.46 19.08 4.92 16.01 4.92 11.53V6.1ZM13.77 6.69L8.46 13.3H11.76L10.47 17.78L15.66 10.82H12.47Z",
  mic:"M12 4a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V7a3 3 0 0 0-3-3z|M6 11.5a6 6 0 0 0 12 0|M12 17.5V21"
};
const ic=(n,c="")=>`<svg viewBox="0 0 24 24" class="${c}">${ICON[n].split("|").map(d=>d[0]==="="?`<path d="${d.slice(1)}" fill="currentColor" stroke="none" fill-rule="evenodd"/>`:`<path d="${d}"/>`).join("")}</svg>`;
const RING='<svg viewBox="0 0 12 12" class="plh-ring rg"><circle cx="6" cy="6" r="5"/></svg>',TICK='<svg viewBox="0 0 24 24" class="plh-tick"><path d="M5 12.5l4.5 4.5L19 7"/></svg>';
const SYM='<b class="plh-sym"></b>',say=k=>`<span data-x="${k}"></span>`;

/* ---------- dom ---------- */
const head=root.querySelector(".plh-head")||el("plh-head");
const stick=el("plh-stick"),sea=el("plh-sea","<canvas></canvas>"),shade=el("plh-shade"),shade2=el("plh-shade plh-shade2"),fade=el("plh-fade"),cover=el("plh-cover"),shell=el("plh-shell","<div></div>"),scr=shell.firstChild,capM=el("plh-cap"),capP=el("plh-cap");
const heroL=el("plh-hero",`<div class="plh-idea"><b></b></div>${`<div class="plh-tk">${TICK}<b></b><small><i class="d"></i><span></span></small></div>`.repeat(3)}`);
const win=el("plh-win",`<div class="plw-top"><div class="plw-tl"><i></i><i></i><i></i></div><b class="plw-logo"></b>${ic("back","bk")}${ic("fwd","fw")}<div class="plw-find">${ic("search")}${say("find")}<em>⌘ K</em></div>${ic("tune","tn")}</div>
<div class="plw-rail">${["","wb","tray","note","box","loop","record"].map((k,i)=>`<div${i?"":' class="now"'} style="--n:${i}">${k?ic(k):SYM}<span data-r="${i}"></span>${i===2?"<em>1</em>":""}</div>`).join("")}<div class="end kb">${ic("keyb")}</div><div class="end">${ic("settings")}${say("set")}</div></div>
<div class="plw-pane"></div><div class="plw-side"><div class="hd"><b>${say("turn")}<i></i></b>${say("past")}</div>
<div class="plh-fold"><div><div class="plw-lb" data-x="turn"></div><div class="plw-ask"><p><i class="d"></i><span></span><em></em></p><strong></strong><span class="bt" data-x="see"></span></div></div></div>
<div class="plw-lb" data-x="news"></div><div class="plw-news"></div></div>
<div class="plw-stat"><span><i></i>${say("on")}</span>${say("use")}</div><div class="plh-warm"><b></b><p></p><i></i></div>`);
const inn=el("plh-in",`<div class="plh-card"><i></i></div><div class="plh-rows">${`<div class="plh-row">${TICK}<div class="t"><b></b><p><i class="d"></i><span></span><u></u></p></div><span class="in"></span><span class="ai"><i class="d"></i><span></span></span>${RING}</div>`.repeat(3)}</div>
<div class="plh-cmp"><div class="tx"><span></span></div><i class="c">${ic("plus")}</i><i class="c"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.3"/></svg></i><div class="pj">${ic("folder")}</div><div class="pj end">${ic("shield")}${ic("mic")}</div><div class="go">${ic("up","up")}${ic("mic","mc")}</div></div>`);
const phone=el("plh-phone",`<div class="plp-rd l"><svg viewBox="0 0 24 24"><path d="M4.5 8.5h15M4.5 15.5h10" stroke-width="2.1"/></svg></div>${RING}<div class="plp-rd r">${ic("talk")}</div>
<div class="plp-pill">${say("turn")}<i>1</i>${ic("fwd")}</div><div class="plp-tabs"><i></i>${SYM}${ic("note")}${ic("wb")}${ic("folder")}</div>
<div class="plp-turn"><div class="plp-rd l">${ic("back")}</div><h6 data-x="turn"></h6><p class="w"><i class="d"></i><span></span></p><strong></strong><p class="y"></p><div class="bs"><span class="bt"></span><span class="bt"></span></div><hr></div>
<div class="plp-time">9:41</div><div class="plp-isle"></div>
<svg class="plp-bar" viewBox="0 0 85 15.7"><path d="M1 10.4h1.2a1 1 0 0 1 1 1v2.6a1 1 0 0 1-1 1h-1.2a1 1 0 0 1-1-1v-2.6a1 1 0 0 1 1-1zM6.45 8.1h1.2a1 1 0 0 1 1 1v4.9a1 1 0 0 1-1 1h-1.2a1 1 0 0 1-1-1v-4.9a1 1 0 0 1 1-1zM11.9 5.4h1.2a1 1 0 0 1 1 1v7.6a1 1 0 0 1-1 1h-1.2a1 1 0 0 1-1-1v-7.6a1 1 0 0 1 1-1zM17.35 2.4h1.2a1 1 0 0 1 1 1v10.6a1 1 0 0 1-1 1h-1.2a1 1 0 0 1-1-1v-10.6a1 1 0 0 1 1-1zM38.1 14.8l-3.2-3.2a4.5 4.5 0 0 1 6.4 0zM83.2 5.7v4.2c.9-.35 1.5-1.2 1.5-2.1s-.6-1.75-1.5-2.1z"/><g fill="none" stroke="currentColor" stroke-linecap="butt"><path d="M29.7 6.3a11.9 11.9 0 0 1 16.8 0M32.6 9.25a7.8 7.8 0 0 1 11 0" stroke-width="2.4"/><rect x="56.4" y="1.3" width="25.4" height="13" rx="4.1" stroke-width="1.1" opacity=".4"/></g><rect x="58.4" y="3.3" width="21.4" height="9" rx="2.4"/></svg>
<div class="plp-tap"></div><div class="plh-warm"><b></b><p></p><i></i></div>`);
const sndB=el("plh-snd",'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9.5v5h3.2l4.3 3.6V5.9L7.2 9.5z"/><path class="w" d="M15 9.2a4 4 0 0 1 0 5.6M17.6 6.8a7.4 7.4 0 0 1 0 10.4"/><path class="x" d="M15.5 9.8l4.4 4.4M19.9 9.8l-4.4 4.4"/></svg>',"button");sndB.type="button";
for(const e of[heroL,win,inn,phone,shade,shade2,shell,sea])e.setAttribute("aria-hidden","true");
/* the headline and the buttons stay in the page; the rest is laid out as if it lay beside them (display:contents), with the same state on its own top element */
const set=el("plh-set"),stage=el("plh plh-stage"),flag=(k,v)=>{for(const e of[root,stage])e.classList.toggle(k,v)};
stage.append(shade,shade2,fade,shell,win,inn,phone,cover,heroL,capM,capP,sea);
set.attachShadow({mode:"closed"}).append(Object.assign(document.createElement("style"),{textContent:CSS}),stage);
const carryGot=()=>{if("got" in root.dataset)stage.dataset.got=root.dataset.got;else delete stage.dataset.got};carryGot();
new MutationObserver(carryGot).observe(root,{attributes:true,attributeFilter:["data-got"]});
root.replaceChildren(stick);stick.append(set,head,sndB);
const $=(s,e=stage)=>e.querySelector(s),$$=(s,e=stage)=>[...e.querySelectorAll(s)];
for(const[s,f]of[[".plw-logo","logo-black.svg"],[".plh-sym","symbol-black.svg"]])$$(s).forEach(e=>e.style.setProperty("--src",`url("${file("../assets/"+f)}")`));
const ideaEl=$(".plh-idea"),ideaIn=ideaEl.firstChild,tks=$$(".plh-tk"),rows=$$(".plh-row"),rowsL=$(".plh-rows"),card=$(".plh-card"),tint=card.firstChild,cmp=$(".plh-cmp"),cmpB=$(".tx",cmp),cmpT=cmpB.firstChild;
const wTop=$(".plw-top"),wRail=$(".plw-rail"),wEnd=$$(".plw-rail .end"),wPane=$(".plw-pane"),wSide=$(".plw-side"),wStat=$(".plw-stat"),fold=$(".plh-fold"),askB=$(".plw-ask .bt"),newsL=$(".plw-news"),count=$(".hd i"),pill=$(".plp-pill"),page=$(".plp-turn"),yesB=$(".bs .bt:last-child"),touch=$(".plp-tap");
/* every word of the examples once, unseen, in the sizes to come: its fonts are fetched and ready before a scene needs them */
function warm(){const all=o=>typeof o==="string"?o+" ":Object.values(o).map(all).join(""),t=all([TX.ideas,TX.old]);$$(".plh-warm>*").forEach(e=>{if(e.textContent!==t)e.textContent=t});if(!ask)write(TX.ideas[0].p.find(p=>p.ask))}
function words(){
  LANG=lang();TX=T[LANG];
  $$("[data-x]").forEach(e=>{e.textContent=TX[e.dataset.x]});$$("[data-r]").forEach(e=>{e.textContent=TX.rail[e.dataset.r]});
  capM.textContent=TX.capM;capP.textContent=TX.capP;sndLabel();if(!cmp.classList.contains("has"))cmpT.textContent=TX.ph;
}

/* ---------- state ---------- */
let vw=0,vh=0,NAV=0,rootTop=0,narrow=false,DPR=1,dprCap=2,night=false;
let P=0,Pgoal=0,Pv=0,q1=0,q2=0,e1=0,de=0; // the way from the first screen (0) over the Mac (.5) to the iPhone (1), how far the window has closed, how far it has become the phone, both eased
let stop=0,aim=0,since=-1e9; // the screen we are at or on the way to (0, 1, 2), its place on the way, and when it was called for
let clock=0,timers=[],waits=[],epoch=0,started=false,introA=0,rise=null,nIdea=0;
let mx=0,my=0,mIn=false,leanX=0,leanY=0,unit=1,grey=255,grab=null;
const G={},Wt={x:0,y:0,k:1,ex:0},Sh={},Cd={},Cm={}; // geometry; where the window's insides are; the body; the paper; the message box
const at=(ms,fn)=>timers.push({t:clock+ms/1000,fn,ep:epoch}),until=(ok,fn)=>waits.push({ok,fn,ep:epoch}),mine=fn=>{const e=epoch;return()=>{if(e===epoch)fn()}}; // what was planned before a restart does not happen after it

/* ---------- geometry: points of the Mac app at 1280x800 (on a small screen a smaller window of the same shape, so that its words stay large enough) and of the iPhone app at 402x874 ---------- */
const WIDE={W:1280,H:800,l:69,t:49,r:361,b:27,ax:494,ay:200,R:104.5,rx:140,ry:402,rp:56,bead:11.8,in:502,ai:621,rg:714,cl:119,cr:869,cb:751,ch:96},
  MINI={W:760,H:475,l:56,t:46,r:245,b:12,ax:285,ay:122,R:58,rx:94,ry:235,rp:48,bead:11.8,in:0,ai:292,rg:384,cl:78,cr:493,cb:450,ch:80},
  PH={W:422,H:894,b:10,R:62,x:201,y:252,r:61.5,rx:36.7,ry:486,rp:64,bead:8.7,rg:331,cl:11.6,cr:390.4,cb:794.6,ch:50.4};
let WD=WIDE;
const whole=v=>{const d=devicePixelRatio||1;return Math.round(v*d)/d}; // words are sharp where their layer lies on whole dots of the display, so that is where everything comes to rest
// the height that stays free even while a phone's browser shows its bars: when they slide away nothing here changes size
const SVH=window.CSS.supports("height","1svh"),span=()=>Math.max(520,Math.min(SVH?fade.offsetTop+64:innerHeight,stick.clientHeight));
function layout(){
  vw=stick.clientWidth;vh=span();
  narrow=vw<760;flag("nar",narrow);WD=vw<900?MINI:WIDE;flag("mini",WD===MINI);
  const nav=document.querySelector("nav");NAV=nav&&getComputedStyle(nav).position==="sticky"?nav.offsetHeight:0;
  root.style.marginTop="";const top=root.getBoundingClientRect().top+scrollY;root.style.marginTop=NAV&&Math.abs(top-NAV)<2?-NAV+"px":"";
  measure();
  // first screen: headline, the line that falls in, the drop, three seats under it
  head.style.top=NAV+clamp(vh*.068,32,76)+"px";sndB.style.top=NAV+(narrow?2:10)+"px";
  const hb=head.offsetTop+head.offsetHeight,av=Math.max(180,vh-hb),R0=clamp((av-88)*.22,24,Math.min(116,vw*.21));
  const dy=hb+Math.max((av-64)*.5,64+R0),spread=Math.min(258,vw*.31),ty=dy+R0+av*.12;
  G.R0=R0;G.drop={x:vw/2,y:dy};G.idea={x:vw/2,y:hb+Math.max(34,av*.13)};G.hsR=narrow?10:14;ideaEl.style.top=G.idea.y+"px";
  G.hs={3:[-1,0,1].map(i=>({x:vw/2+i*spread,y:ty+(i?0:av*.035)})),2:[-1,1].map(i=>({x:vw/2+i*spread*.62,y:ty}))};placeTk();
  // the captions, and the room under them
  const capTop=NAV+clamp(vh*.05,26,44);capM.style.top=capP.style.top=capTop+"px";
  const top0=capTop+Math.max(capM.offsetHeight,capP.offsetHeight)+clamp(vh*.03,12,30),room=vh-top0-clamp(vh*.036,12,40),D=WD;
  const s1=G.s1=Math.min(1.12,(vw-(narrow?20:64))/D.W,room/D.H),W=D.W*s1,H=D.H*s1;
  G.w1={x:whole((vw-W)/2),y:whole(top0+Math.max(0,room-H)*(narrow?.38:.4))};
  win.style.width=inn.style.width=W+"px";win.style.height=inn.style.height=H+"px";win.style.setProperty("--u",s1.toFixed(4)+"px");
  wStat.style.width=W+"px";wStat.style.top=(D.H-D.b)*s1+"px";
  inn.style.setProperty("--cin",D.in*s1+"px");inn.style.setProperty("--cai",D.ai*s1+"px");$$(".in",inn).forEach(e=>{e.style.display=D.in?"":"none"});
  // at the start the window is so near that its paper fills the view; its top is held higher still, since the drop sits low on the first screen
  const m=40,dx=G.drop.x;G.k0=Math.max(1,(dx+m)/((D.ax-D.l)*s1),(vw-dx+m)/((D.W-D.r-D.ax)*s1),(vh-dy+m)/((D.H-D.b-D.ay)*s1));
  G.ex0=Math.max(0,D.t*s1+(dy-D.ay*s1*G.k0+m)/G.k0);
  const sp=G.sp=Math.min(1,room/PH.H,(vw-36)/PH.W);phone.style.setProperty("--u",sp.toFixed(4)+"px");
  const pb=PH.b*sp;G.p2={x:whole((vw-PH.W*sp)/2+pb)-pb,y:whole(top0+Math.max(0,room-PH.H*sp)*.4+pb)-pb};
  const off=v=>whole(v)-v,row=D=>[0,1,2].map(n=>({x:off(D.rx),y:off(D.ry+D.rp*n)})),X=G.p2.x-G.w1.x+pb,Y=G.p2.y-G.w1.y+pb;
  G.off={sx:off((D.W-D.r+9)*s1),sy:off(D.t*s1),cl:off(D.cl*s1),ct:off((D.cb-D.ch)*s1),pl:off(X+PH.cl*sp),pt:off(Y+(PH.cb-PH.ch)*sp),
    w:row({rx:D.rx*s1,ry:D.ry*s1,rp:D.rp*s1}),p:row({rx:X+PH.rx*sp,ry:Y+PH.ry*sp,rp:PH.rp*sp})};
  paintShade();sizeGL();
}
/* the shadows are one picture, the phone's, cut in quarters that lie apart for the window: a live blur this wide is slow to paint. As one body becomes the other, the two are stretched along and fade into each other */
const SHADE={x:84,t:30,b:142};
function paintShade(){
  const s=G.sp,k=.5,far=2e4,{x,t,b}=SHADE;
  const draw=(W,H,R,layers)=>{const c=document.createElement("canvas"),g=c.getContext("2d");c.width=Math.round((W+2*x*s)*k);c.height=Math.round((H+(t+b)*s)*k);
    for(const[y,blur,less,a]of layers){g.shadowColor=`rgba(0,0,0,${a})`;g.shadowBlur=blur*s*k;g.shadowOffsetX=far;g.shadowOffsetY=y*s*k;g.beginPath();g.roundRect((x+less)*s*k-far,(t+less)*s*k,(W-2*less*s)*k,(H-2*less*s)*k,Math.max(0,R-less*s)*k);g.fill()}
    return[`url(${c.toDataURL()})`,c]};
  const size=(e,W,H)=>{e.style.width=W+2*x*s+"px";e.style.height=H+(t+b)*s+"px"},W=WD.W*G.s1,H=WD.H*G.s1,small=WD===MINI;
  const[url,c]=draw(PH.W*s,PH.H*s,(PH.R+PH.b)*s,[[60,120,50,.5],[22,44,22,.24]]),i=(c.width>>1)-1,j=(c.height>>1)-1;
  // the small window is lower than the quarters are, so it has a picture of its own
  shade.style.borderImage=small?"none":`${url} ${j} ${i} / ${j/k}px ${i/k}px`;shade.style.borderColor=small?"transparent":"";shade.style.background=small?`${draw(W,H,13*G.s1,[[46,84,34,.5],[16,32,14,.26]])[0]} 0/100% 100% no-repeat`:"";
  size(shade,W,H);shade2.style.backgroundImage=url;size(shade2,PH.W*s,PH.H*s);
}
function measure(){rootTop=root.getBoundingClientRect().top+scrollY}
const seats=()=>G.hs[tasks.length]||G.hs[3];
function placeTk(){tks.forEach((e,i)=>{const s=seats()[i];if(s){e.style.left=s.x+"px";e.style.top=s.y+G.hsR+13+"px"}})}
const wpt=(x,y)=>({x:Wt.x+x*G.s1*Wt.k,y:Wt.y+y*G.s1*Wt.k}),ppt=(x,y)=>({x:G.p2.x+(PH.b+x)*G.sp,y:G.p2.y+(PH.b+y)*G.sp});

/* ---------- where things are on the way ---------- */
const A1=[.01,.49],A2=[.51,.99];
function pose(){
  q1=seg(P,A1[0],A1[1]);q2=seg(P,A2[0],A2[1]);e1=smoother(q1);de=smoother(seg(q2,.04,.74));
  const s=G.s1,sp=G.sp,D=WD,w=G.w1,W=D.W*s,H=D.H*s;
  // the camera pulls back while the drop's seat in the window stays under the drop
  const k=Wt.k=Math.exp(Math.log(G.k0)*(1-e1)),ex=Wt.ex=G.ex0*(1-smoother(seg(q1,0,.88)));
  Wt.x=lerp(G.drop.x,w.x+D.ax*s,e1)-D.ax*s*k;Wt.y=lerp(G.drop.y,w.y+D.ay*s,e1)-D.ay*s*k;
  // then the walls close in around it: sides first, then the height, and the edge of a phone inks in
  const ml=smoother(seg(q2,0,.62)),mr=smoother(seg(q2,.05,.68)),mh=smoother(seg(q2,.12,.76)),m=Cm.m=(ml+mr)/2,b=Sh.b=PH.b*sp*smoother(seg(q2,.28,.78));
  const xl=lerp(w.x,G.p2.x,ml),xr=lerp(w.x+W,G.p2.x+PH.W*sp,mr),yt=lerp(w.y,G.p2.y,mh),yb=lerp(w.y+H,G.p2.y+PH.H*sp,mh);
  Sh.r=lerp(13*s,(PH.R+PH.b)*sp,smoother(seg(q2,.06,.74)));Sh.m=m;
  if(q2<=0)Object.assign(Sh,{x:Wt.x,y:Wt.y-ex*k,w:W,h:H,k,v:1+ex/H});else Object.assign(Sh,{x:xl,y:yt,w:xr-xl,h:yb-yt,k:1,v:1});
  // the paper, in the window's own space: its margins are where the side bar, the top bar and the right side live, and they shut
  const cl=smoother(seg(q2,0,.46)),cr=smoother(seg(q2,.02,.48)),ct=smoother(seg(q2,.02,.6)),l=xl-w.x+b,t=yt-w.y+b,r=xr-w.x-b,o=yb-w.y-b;
  Cd.l=l+D.l*s*(1-cl);Cd.r=r-D.r*s*(1-cr);Cd.t=t+D.t*s*(1-ct);Cd.b=o-D.b*s*(1-ct);Cd.R=lerp(12*s,Math.max(0,Sh.r-b),ct);
  const c=night?[17.5,36,0]:[255,255,244];grey=lerp(lerp(c[0],c[1],e1),c[2],ct);
  // the message box narrows with the walls and ends where the phone's sits
  const px=G.p2.x-w.x+PH.b*sp,py=G.p2.y-w.y+PH.b*sp;
  Cm.u=lerp(s,sp,m);Cm.l=lerp(D.cl*s+G.off.cl,px+PH.cl*sp+G.off.pl,ml);Cm.r=lerp(D.cr*s,px+PH.cr*sp,mr);Cm.b=lerp(D.cb*s+G.off.ct,py+PH.cb*sp+G.off.pt,mh);Cm.h=lerp(D.ch*s,PH.ch*sp,m);
}
function mainSeat(){
  const a=wpt(WD.ax,WD.ay),ra=Math.exp(lerp(Math.log(G.R0),Math.log(WD.R*G.s1*Wt.k),e1));if(de<=0)return{x:a.x,y:a.y,r:ra};
  const b=ppt(PH.x,PH.y),up=Math.sin(Math.PI*de);
  return{x:lerp(a.x,b.x,de),y:lerp(a.y,b.y,de)-up*Math.min(Math.hypot(b.x-a.x,b.y-a.y)*.1,30),r:lerp(ra,PH.r*G.sp,de)*(1-.08*up)};
}
function rowSeat(i,n=i){ // under the drop, then the task's line (n) in the window, then its line on the phone
  const h=seats()[i]||seats()[1],D=WD,f=smoother(seg(q1,.12+i*.03,.86+i*.03)),m=wpt(D.rx,D.ry+D.rp*n);let x=lerp(h.x,m.x,f),y=lerp(h.y,m.y,f),r=lerp(G.hsR,D.bead*G.s1*Wt.k,f);
  if(q2>0){const p=ppt(PH.rx,PH.ry+PH.rp*n),j=p.y>m.y?2-n:n,d=smoother(seg(q2,.04+j*.03,.68+j*.05)); // the one in front sets off first, or they would run into each other
    x=lerp(x,p.x,smoother(seg(q2,i*.004,.62+i*.004)));y=lerp(y,p.y,d);r=lerp(r,PH.bead*G.sp,d)}
  return{x,y,r};
}

/* ---------- sound: the app's water set, cut from its bank (44.1 kHz mono; places are [start, length] in samples) ----------
   Only the water makes a sound. A browser stays silent until a first press or key, so that is when it begins.
   It stops by itself when nobody has touched the page for a while: the loop runs on, the sound does not. */
const SND={bloom:[0,3138],join:[3579,4228,8248,4254,12943,3614],think:[16998,3182,20621,4444,25506,4376,30323,4078],pinch:[34842,3972,39255,3930,43626,3948],land:[48015,4046,52502,4820,57763,3946],poke:[62150,4676]};
const SND_G=2,SND_IDLE=45;
let sndWant=false,actx=null,abank=null,aload=false,acache={},ajit=0,lastAct=-1e9;
try{sndWant=localStorage.getItem("plop.hero.sound")==="1"}catch(_){}
const sndLive=()=>sndWant&&!!actx&&actx.state==="running";
function sndLabel(){const on=sndLive();sndB.setAttribute("aria-pressed",String(on));sndB.setAttribute("aria-label",TX.snd[on?1:0]);sndB.title=TX.snd[on?1:0]}
function sndOpen(){ // call from a press or a key
  if(!sndWant)return;
  try{if(!actx){const AC=window.AudioContext||window.webkitAudioContext;if(!AC)return;actx=new AC();actx.onstatechange=sndLabel}
    if(actx.state!=="running")actx.resume().then(sndLabel,()=>{});
    if(!abank&&!aload){aload=true;fetch(file("water.wav")).then(r=>r.ok?r.arrayBuffer():Promise.reject()).then(b=>actx.decodeAudioData(b)).then(b=>{abank=b},()=>{aload=false})}
  }catch(_){}
  sndLabel();
}
function sfx(name,i=0){
  if(!abank||!sndLive()||document.hidden||!vis||manual||clock-lastAct>SND_IDLE)return;
  const sp=SND[name],k=i%(sp.length/2),key=name+k;let buf=acache[key];
  if(!buf){const r=abank.sampleRate/44100,st=Math.floor(sp[k*2]*r),n=Math.min(Math.floor(sp[k*2+1]*r),abank.length-st);if(n<2)return;
    const src=abank.getChannelData(0),fi=abank.sampleRate*.0003,fo=Math.min(abank.sampleRate*.025,n*.4);
    buf=acache[key]=actx.createBuffer(1,n,abank.sampleRate);const d=buf.getChannelData(0);for(let j=0;j<n;j++)d[j]=src[st+j]*Math.min(1,j/fi,(n-1-j)/fo)}
  let j;do{j=(Math.random()*2-1)*.0075}while(Math.abs(j-ajit)<.0025);ajit=j; // never twice the same: pitch within 0.75%, level within 1 dB (as the app does)
  const s=actx.createBufferSource(),g=actx.createGain();s.buffer=buf;s.playbackRate.value=1+j;g.gain.value=SND_G*Math.pow(10,(Math.random()*2-1)/20);
  s.connect(g);g.connect(actx.destination);s.start();
}

/* ---------- the water: the app's own (water.js). Lengths in there are units of which the big drop's radius is 62 ---------- */
const water=liveWater(),M=water.M,held={x:0,y:0},heard=new WeakSet();
let paint=null,see=null,seen=null,chime=0,strays=[];
/* The canvas begins under the page's bar: with an opaque bar over its top, Chrome cuts as much off its bottom (seen in 159). So the water's own y is NAV less than the stage's.
   The page scrolls under the drop: it is carried along, and a little of the way is left for the water to catch up by itself */
function carry(){
  const s=mainSeat(),u=unit=s.r/62,x=s.x+leanX,y=s.y+leanY-NAV;
  water.carry(x/u,y/u);M.x-=(x-held.x)/u*.12;M.y-=(y-held.y)/u*.12;held.x=x;held.y=y;
  for(const t of tasks){
    const q=rowSeat(t.i,t.s);t.x=q.x;t.y=q.y;water.V.bead=q.r/u;if(!t.r)continue;
    water.moveRow(t.r,q.x/u,(q.y-NAV)/u);const b=t.r.b;if(b&&b.seat&&!b.dry&&b.at>1e-5)b.at=(q.r/u/62)**2;
  }
  strays=strays.filter(r=>!r.b||water.V.rows.includes(r)||water.dropRow(r)); // drops still on their way when their task was called off dry where they land
  const V=water.V.box,y0=G.w1.y-NAV,B=q1<1?{l:0,t:0,r:vw,b:vh-NAV}:{l:G.w1.x+Cd.l,t:y0+Cd.t,r:G.w1.x+Cd.r,b:y0+Cm.b-Cm.h};for(const k in B)V[k]=B[k]/u;
}
function listen(){ // the sounds follow what the water really does: a drop pinched off, a drop taken in
  for(const s of water.sats){
    if(s.hit===1&&!heard.has(s)){heard.add(s);sfx("join",chime++)}
    if(water.now()==="split"&&s.own&&s.row!=null&&!s.told){s.told=1;sfx("pinch",s.row)}
  }
}
function ratio(){const d=Math.min(dprCap,devicePixelRatio||1);return stick.clientWidth*(stick.clientHeight-NAV)*d*d>7e6?Math.min(d,1.5):d}
function sizeGL(){
  const W=stick.clientWidth,H=stick.clientHeight-NAV,c=sea.firstChild;sea.style.top=NAV+"px";DPR=ratio();
  const w=Math.round(W*DPR),h=Math.round(H*DPR);if(c.width!==w||c.height!==h){c.width=w;c.height=h}
}
function openGL(again){ // a lost context is asked for once more; without WebGL 2 the drops are drawn flat
  try{paint=waterGL(sea.firstChild,()=>{fresh();again?flat():openGL(true)})}catch(_){paint=null}
  if(!paint){fresh();flat()}
}
function fresh(){sea.replaceChildren(document.createElement("canvas"));sizeGL()}
function flat(){
  const g=sea.firstChild.getContext("2d");if(!g){paint=()=>{};return}
  const disc=(x,y,r,...stops)=>{const f=g.createRadialGradient(x,y,0,x,y,r);for(const[at,c]of stops)f.addColorStop(at,c);g.fillStyle=f;g.beginPath();g.arc(x,y,r,0,7);g.fill()};
  paint=(w,{unit:u,dpr,dark,paper})=>{
    g.setTransform(dpr,0,0,dpr,0,0);g.clearRect(0,0,vw,vh);const ink=dark?"255,255,255":"0,0,0";
    for(const d of w.drops()){
      const x=d.x*u,y=d.y*u,r=d.r*u;if(r<1)continue;if(!dark)disc(x+r*.22,y+r*.44,r*1.3,[.45,"rgba(0,0,0,.17)"],[1,"rgba(0,0,0,0)"]);
      g.fillStyle=`rgb(${paper},${paper},${paper})`;g.beginPath();g.arc(x,y,r,0,7);g.fill();
      disc(x,y,r,[.55,`rgba(${ink},.02)`],[.86,`rgba(${ink},.07)`],[1,`rgba(${ink},.34)`]);
      g.save();g.translate(x-r*.42,y-r*.5);g.rotate(-.7);g.scale(1,.5);disc(0,0,r*.3,[.5,"rgba(255,255,255,.95)"],[1,"rgba(255,255,255,0)"]);g.restore();
    }
  };
}
const moved=()=>{if(see)see.forEach(s=>s.moved())};
function draw(){
  const calm=q1<=0||q1>=1&&q2<=0||q2>=1,on=see&&see[q1>0?1:0]; // what is behind bends only while it stands still
  if(on!==seen){seen=on;if(on)on.moved()}
  paint(water,{unit,dpr:DPR,dark:night,paper:grey,see:calm?on:null});
}

/* ---------- the story: a line arrives, falls in, is thought over and shared out; tasks come home one by one, and one of them asks ---------- */
let tasks=[],news=[],ask=null,open=false,got;
/* The next step of the story. Whoever comes to the Mac or the iPhone sees at once what that screen is for, a result or a question:
   until then (rush) every step takes its short time, and the one already waiting is brought forward. "land" steps wait until the screen has arrived */
let beat=null,rush=0;const WAY=1.05,short=ms=>rush?ms:0; // WAY: seconds from one screen to the next
const then=(ms,quick,fn,land)=>{beat={t:clock+(short(quick)||ms)/1000,quick:clock+quick/1000,land,fn:()=>{beat=null;fn()},ep:epoch};timers.push(beat)};
function visit(way){
  rush=stop;if(!rush)return;if(["split","done","send"].includes(water.now()))water.V.tempo=Math.max(water.V.tempo,1.8);if(!beat||beat.ep!==epoch)return;
  const there=clock+way+.25;beat.t=beat.land?clamp(beat.t,there,there+.3):Math.max(clock+.05,Math.min(beat.t,beat.quick));
}
const dot=ai=>`<i class="d" style="--c:${AI[ai][1]}"></i>`;
const fill=(e,ai)=>e.style.setProperty("--c",AI[ai][1]);
function typeIdea(t){
  ideaEl.className="plh-idea";ideaIn.textContent="";let i=0;
  for(const w of t.split(" ")){const g=el("","","i");for(const ch of w){const s=el("","","span");s.textContent=ch;s.style.setProperty("--i",i++);g.appendChild(s)}ideaIn.append(g," ");i++}
  void ideaEl.offsetWidth;ideaEl.classList.add("in");
  const n=t.length,step=Math.min(38,(short(650)||1000)/n);cmp.classList.add("has");cmpT.textContent="";
  for(let k=1;k<=n;k++)at(k*step,()=>{cmpT.textContent=t.slice(0,k);cmpT.style.transform=`translateX(${Math.min(0,cmpB.clientWidth-cmpT.offsetWidth)}px)`;water.hear(t[k-1]===" ")});
  return n*step;
}
function cycle(){
  if(resting()){at(600,cycle);return}
  const idea=TX.ideas[nIdea++%TX.ideas.length],ms=typeIdea(idea.t);then(ms+900,ms+250,()=>send(idea));
}
function send(idea){
  water.unhear();ideaEl.classList.add("go");cmp.classList.add("out");at(190,()=>{cmp.classList.remove("has","out");cmpT.textContent=TX.ph;cmpT.style.transform=""});
  if(q1<.5){ // on the first screen the line is above the drop and falls in
    const s=water.add(.09,G.idea.x/unit,(G.idea.y-NAV)/unit,{a0:.002,ga:12,free:1,vx:0,vy:0,jolt:1.15});at(260,()=>s.home());until(()=>!water.sats.includes(s),()=>think(idea));
  }else{ // on a device it is written in the message box and rises
    water.V.from={x:(G.w1.x+Cm.l+Math.min(90*Cm.u,(Cm.r-Cm.l)/4))/unit,y:(G.w1.y+Cm.b-Cm.h+14*Cm.u-NAV)/unit};water.play("send",{then:mine(()=>think(idea))});
  }
}
function think(idea){water.mood("think");sfx("think",nIdea);then(stop?2200:3300,600,()=>{water.mood("work");share(idea)})} // a ring while it thinks, a chain once the tasks are out
function deal(idea){ // its tasks, written where each screen shows them
  tasks=idea.p.map((p,i)=>({...p,i,s:i,in:idea.in,el:rows[i],r:{id:i,x:0,y:0,b:null}}));placeTk();
  for(const t of tasks){
    const k=tks[t.i],e=t.el;k.className="plh-tk";e.className="plh-row";
    $("b",k).textContent=$("b",e).textContent=t.n;$("small span",k).textContent=$(".ai span",e).textContent=AI[t.ai][0];$("p span",e).textContent=t.now;$(".in",e).textContent=t.in;
    [k,e].forEach(e=>fill(e,t.ai));$("u",e).style.setProperty("--f","14%");
  }
}
function share(idea){
  deal(idea);carry();
  // under the big drop the seats lie side by side, so only the ways of sharing that visit each seat by itself fit there
  water.play("split",{rows:tasks.map(t=>t.r),only:q1<.4?[0,4][nIdea%2]:undefined,tempo:rush?1.5:1,then:mine(run)});
}
water.seat(r=>{const t=tasks.find(t=>t.r===r);if(!t||t.on)return;t.on=1;tks[t.i].classList.add("on");t.el.classList.add("on");flag("busy",true);sfx("land",t.i);
  [38,62,84].forEach((f,k)=>at(900+k*1700+t.i*350,()=>$("u",t.el).style.setProperty("--f",f+"%")))});
function run(){
  for(const t of tasks)if(t.r&&t.r.b)t.r.b.busy=1+t.i;
  const line=[...tasks.filter(t=>!t.ask),...tasks.filter(t=>t.ask)];
  const next=(wait,quick=700)=>{if(!line.length){then(1500,300,()=>rush===2?share(TX.ideas[nIdea++%TX.ideas.length]):cycle());return}
    then(wait,quick,()=>{const t=rush===2&&line[line.length-1].ask?line.pop():line.shift();t.ask&&q1>.3?asks(t,next):finish(t,next)},true)};next(3000,600);
}
function leave(t,ms){t.over=1;if(tasks.every(k=>k.over))flag("busy",false);at(ms,()=>{t.gone=q1>.5;tks[t.i].classList.remove("on");t.el.classList.remove("on")})}
function finish(t,next){ // its drop comes home and is taken in; the result is waiting on the right
  const r={...t.r,gone:1};t.r=null;$("u",t.el).style.setProperty("--f","100%");if(tasks.every(k=>k.over||k===t))water.mood("idle");
  until(()=>!r.b,()=>{tks[t.i].classList.add("done");t.el.classList.add("done");leave(t,1200)});
  water.play("done",{done:r,tempo:rush?1.5:1,then:mine(()=>{tell(t);if(rush===1&&q1>=1)rush=0;next(1500)})});
}
function asks(t,next){ // it needs a word from you: on the Mac a card on the right, on the phone the yellow button
  water.dropRow(t.r);t.r=null;leave(t,0);ask=t;paintAsk();water.mood("ask");water.knock();
  const where=()=>{if(stop<2)then(1700,1200,()=>{if(stop===2)return where();askB.classList.add("hit");at(330,()=>answer(t,next))},true);else if(q2>.96)openAsk(t,next);else then(150,150,where)};
  then(1900,1200,where,true);
}
function openAsk(t,next){
  tap(pill);at(330,()=>{open=true;phone.classList.add("open");water.mood("idle",true);M.hide=true});
  at(2700,()=>{if(open)tap(yesB)});at(3250,()=>{shut();answer(t,next)});
}
function shut(fast){if(!open)return;open=false;phone.classList.remove("open");water.play("born",{tempo:fast?4:1.5})}
function answer(t,next){ask=null;rush=0;paintAsk();water.mood("idle");tell(t);at(500,()=>{if(!open)water.bow()});next(900)}
function tap(e){ // a fingertip, so it is clear that someone presses
  const a=e.getBoundingClientRect(),b=phone.getBoundingClientRect();touch.style.left=a.left+a.width*.62-b.left+"px";touch.style.top=a.top+a.height*.56-b.top+"px";
  touch.classList.remove("go");void touch.offsetWidth;touch.classList.add("go");at(210,()=>e.classList.add("hit"));at(520,()=>e.classList.remove("hit"));
}
function write(t){ // a question, on the Mac's card and on the phone's page
  const a=t.ask;$(".plw-ask p span").textContent=t.n;$(".plw-ask p em").textContent=t.in||"";$(".plw-ask strong").textContent=a.q;fill($(".plw-ask .d"),t.ai);askB.classList.remove("hit");
  $(".w span",page).textContent=t.n;$("strong",page).textContent=a.q;$(".y",page).textContent=a.d;fill($(".d",page),t.ai);const b=$$(".bt",page);b[0].textContent=a.no;b[1].textContent=a.yes;
}
function paintAsk(){
  if(ask)write(ask);
  flag("turn",!!ask);fold.classList.toggle("on",!!ask);tally();
}
function tally(){count.textContent=news.length+(ask?1:0)}
let nTold=0;
function tell(t,when=TX.now){nTold++;
  const e=el("plh-fold",`<div><div class="plw-nw"><p>${dot(t.ai)}<b></b><span></span></p><p></p></div></div>`),p=$$("p",e);$("b",e).textContent=t.n;$("span",e).textContent=when;p[1].textContent=t.end;
  newsL.prepend(e);news.unshift(e);void e.offsetWidth;e.classList.add("on");
  if(news.length>4){const o=news.pop();o.classList.remove("on");at(600,()=>o.remove())}
  tally();
}
/* the file is on its way: whatever was out goes home, and the drop thinks until the page says it is there (data-got, see index.html) */
const resting=()=>"got" in root.dataset&&(q1<=0||water.now()==="spin");
function clear(){
  // Changing languages or starting a download cancels the intro timer. Keep the controls visible.
  started=true;rise=null;flag("pre",false);
  epoch++;timers=[];waits=[];for(const t of tasks)if(t.r)strays.push(t.r);if(water.now()==="split")water.V.tempo=2.4;tasks=[];ask=null;shut(true);paintAsk();flag("busy",false);
  tks.forEach(e=>e.classList.remove("on","done"));rows.forEach(e=>e.classList.remove("on","done"));ideaEl.className="plh-idea";cmp.classList.remove("has","out");cmpT.style.transform="";
}
function follow(){
  flag("moved",q1>0);if(got===root.dataset.got)return;got=root.dataset.got;
  if(got==="wait"){clear();cmpT.textContent=TX.ph;water.unhear();water.mood("work");at(600,cycle)}else water.mood("idle");
}
function restart(){ // the language changed: begin again in it
  clear();news.forEach(e=>e.remove());news=[];words();warm();layout();tell(TX.old,TX.old.when);water.unhear();water.mood("idle");
  then(700,700,cycle);
}

/* ---------- page -> styles ---------- */
const memo=new Map(),px=v=>v.toFixed(2)+"px";
function css(e,k,v){let m=memo.get(e);if(!m)memo.set(e,m={});if(m[k]!==v){m[k]=v;if(k[0]==="-")e.style.setProperty(k,v);else e.style[k]=v}}
function applyDOM(){
  const s=G.s1,D=WD,b=Sh.b,w=G.w1,m=Sh.m,sp=G.sp;
  // while the first screen covers them, the devices lie at their own size (see .plh-cover); on the way to the Mac nothing is laid out or drawn anew, only moved, stretched and faded
  const hid=q1<=0,{x,y,k,ex}=hid?{x:w.x,y:w.y,k:1,ex:0}:Wt,place=`translate3d(${px(x)},${px(y)},0) scale(${k.toFixed(4)})`;
  const lie=(e,x,y,k,v)=>css(e,"transform",`translate3d(${px(x)},${px(y)},0) scale(${k.toFixed(4)},${(k*v).toFixed(4)})`);
  css(cover,"visibility",hid?"visible":"hidden");
  const S=hid?{...Sh,x,y,k,v:1}:Sh;
  lie(shell,S.x,S.y,S.k,S.v);css(shell,"width",px(S.w));css(shell,"height",px(S.h));css(shell,"borderRadius",px(S.r));css(shell,"background",b>0?"var(--i-body)":"var(--w-frame)");
  css(shell,"boxShadow",`0 0 0 ${b>0?"1px rgba(128,128,132,.5)":night?".5px rgba(255,255,255,.2)":".5px rgba(0,0,0,.2)"},inset 0 0 0 1px rgba(255,255,255,${(.14*m).toFixed(3)})`);
  for(const[e,W,H,o]of[[shade,D.W*s,D.H*s,.66*(1-m)],[shade2,PH.W*sp,PH.H*sp,hid?1:m]]){const kx=S.k*S.w/W,ky=S.k*S.v*S.h/H;lie(e,S.x-SHADE.x*sp*kx,S.y-SHADE.t*sp*ky,kx,ky/kx);css(e,"opacity",o.toFixed(3))}
  css(scr,"left",px(b));css(scr,"top",px(b));css(scr,"width",px(S.w-2*b));css(scr,"height",px(S.h-2*b));css(scr,"borderRadius",px(Math.max(0,S.r-b)));
  // the window's own parts sit at the edges of the paper and slide out under the closing walls
  css(win,"transform",place);
  if(q2<.62){
    const t=Cd.t-ex,h=Cd.b-Cd.t,so=(1-seg(q2,.02,.3)).toFixed(3);
    css(win,"clipPath",q2>0?`inset(${px(Sh.y+b-w.y)} ${px(w.x+D.W*s-Sh.x-Sh.w+b)} ${px(w.y+D.H*s-Sh.y-Sh.h+b)} ${px(Sh.x+b-w.x)} round ${px(Math.max(0,Sh.r-b))})`:"none");
    css(wTop,"transform",`translate3d(0,${px(t-D.t*s)},0)`);css(wTop,"opacity",(1-seg(q2,.02,.24)).toFixed(3));css(wTop,"left",px(q2>0?Sh.x-w.x:0));css(wTop,"right",px(q2>0?w.x+D.W*s-Sh.x-Sh.w:0));
    css(wRail,"transform",`translate3d(${px(Cd.l-D.l*s)},${px(-ex)},0)`);css(wRail,"opacity",(1-seg(q2,.06,.34)).toFixed(3));for(const e of wEnd)css(e,"transform",`translate3d(0,${px(ex)},0)`);
    const sx=Cd.r+9*s+G.off.sx,sy=t+G.off.sy;lie(wPane,sx,sy,1,1+ex/h);css(wPane,"height",px(h));css(wPane,"opacity",so);css(wSide,"transform",`translate3d(${px(sx)},${px(sy)},0)`);css(wSide,"height",px(h));css(wSide,"opacity",so);css(wStat,"opacity",(1-seg(q2,0,.16)).toFixed(3));
  }else for(const e of[wTop,wRail,wPane,wSide,wStat])css(e,"opacity","0.000");
  const mc=Cm.m,tm=mc<.5?0:1,tu=tm?sp:s,kt=(14+2*mc)*Cm.u/((14+2*tm)*tu); // words keep one size on either half of the way and are stretched to fit (see css)
  css(inn,"transform",place);css(inn,"--u",Cm.u.toFixed(4)+"px");css(inn,"--m",mc.toFixed(4));css(inn,"--crg",lerp(D.rg*s,PH.rg*sp,mc).toFixed(2));
  css(inn,"--tu",tu.toFixed(4)+"px");css(inn,"--tm",String(tm));css(inn,"--su",s.toFixed(4)+"px");css(inn,"--xu",(mc<.35?s:sp).toFixed(4)+"px");css(inn,"--xm",mc<.35?"0":"1");css(inn,"--kt",kt.toFixed(4));css(inn,"--kp",(Cm.u/tu/kt).toFixed(4));css(inn,"--py",px((17.6+4.4*mc)*Cm.u/kt-(17.6+4.4*tm)*tu));
  const ch=Cd.b-Cd.t,paper=Math.round(q2>0?grey:night?36:255);
  lie(card,Cd.l,Cd.t-ex,1,1+ex/ch);css(card,"width",px(Cd.r-Cd.l));css(card,"height",px(ch));css(card,"borderRadius",px(Cd.R));css(card,"boxShadow",q2<1?`0 0 0 .5px rgba(${night?"255,255,255":"0,0,0"},${(.07*(1-seg(q2,.3,.8))).toFixed(3)})`:"none");
  css(card,"background",`rgb(${paper},${paper},${paper})`);css(tint,"opacity",hid?"0":(1-e1).toFixed(4)); // at first the paper has the page's own colour
  css(cmp,"left",px(Cm.l));css(cmp,"width",px(Cm.r-Cm.l));css(cmp,"top",px(Cm.b-Cm.h));css(cmp,"height",px(Cm.h));css(cmp,"borderRadius",px(lerp(21*s,25.2*sp,Cm.m)));css(cmp,"opacity",hid?"1":seg(q1,.5,.86).toFixed(3));
  css(rowsL,"opacity",hid?"1":seg(q1,.55,.9).toFixed(3));for(const t of tasks){const n=clamp(Math.floor(t.s),0,1),f=clamp(t.s-n,0,1),of=a=>lerp(lerp(G.off.w[n][a],G.off.w[n+1][a],f),lerp(G.off.p[n][a],G.off.p[n+1][a],f),m);css(t.el,"transform",`translate3d(${px((t.x-Wt.x)/Wt.k+of("x"))},${px((t.y-Wt.y)/Wt.k+of("y"))},0)`)}
  css(phone,"transform",`translate3d(${px(G.p2.x+PH.b*sp)},${px(G.p2.y+PH.b*sp)},0)`);css(phone,"opacity",hid?"1":seg(q2,.58,.86).toFixed(3));
  const ho=1-seg(q1,0,.24);css(head,"opacity",ho.toFixed(3));css(head,"transform",`translate3d(0,${(-seg(q1,0,.3)*46).toFixed(1)}px,0)`);if(head.inert!==(ho<=0))head.inert=ho<=0;
  css(heroL,"opacity",((1-seg(q1,.02,.3))*sstep(introA)).toFixed(3));
  // the words come up out of the drop's swelling: same moment, the buttons a breath behind
  const hc=head.children;for(let i=0;i<hc.length;i++){const v=rise?(i?rise.b:rise.a):1;
    css(hc[i],"opacity",rise?sstep(seg(v,.05,.82)).toFixed(3):"");css(hc[i],"transform",rise?`translate3d(0,${((1-v)*(i?24:34)).toFixed(2)}px,0) scale(${(.95+.05*v).toFixed(4)})`:"")}
  const cm=seg(q1,.74,1)*(1-seg(q2,0,.26)),cp=seg(q2,.56,.9);
  css(capM,"opacity",cm.toFixed(3));css(capM,"transform",`translate3d(0,${((1-seg(q1,.74,1))*16-seg(q2,0,.26)*12).toFixed(1)}px,0)`);
  css(capP,"opacity",cp.toFixed(3));css(capP,"transform",`translate3d(0,${((1-cp)*16).toFixed(1)}px,0)`);
}

/* ---------- one frame ---------- */
let last=0,late=-1e9,fr=0,vis=true,slow=0,manual=!!window.__plhManual;
function frame(ts){
  requestAnimationFrame(frame);if(last&&ts-last>90)late=ts;if(manual||!vis||document.hidden){last=ts;return}
  const real=Math.min(.05,(ts-last)/1000||0);last=ts;advance(real);
}
function due(){
  if(timers.length){const now=timers.filter(t=>t.t<=clock);if(now.length){timers=timers.filter(t=>t.t>clock);now.sort((a,b)=>a.t-b.t).forEach(t=>{if(t.ep===epoch)t.fn()})}}
  for(const w of waits.slice())if(w.ok()){waits.splice(waits.indexOf(w),1);if(w.ep===epoch)w.fn()}
}
function advance(real,show=true){
  if((fr++&63)===0)measure();
  if(real>.024)slow++;else if(slow>0)slow-=.25; // a display that cannot keep up gets a lighter canvas, never a stutter
  const least=devicePixelRatio>2?1.5:1;if(slow>24&&dprCap>least){dprCap=dprCap>1.5?1.5:least;slow=0;sizeGL()} // (a phone saving power runs at 30 frames too, so it stays sharp enough)
  clock+=real;follow();due();if(started&&introA<1)introA=Math.min(1,introA+real/.9);
  const go=real*.5/WAY;Pgoal+=clamp(aim-Pgoal,-go,go); // an even pace towards the screen that was called for; turning round or going one further on the way needs no stop
  for(let n=Math.max(1,Math.ceil(real/.006)),dt=real/n;n--;){Pv+=(-256*(P-Pgoal)-32*Pv)*dt;P+=Pv*dt}
  if(Pgoal===aim&&Math.abs(P-aim)<4e-4&&Math.abs(Pv)<4e-3){P=aim;Pv=0}
  const tl=mIn&&q1<.2&&!narrow&&!grab?1:0,f=Math.min(1,real*5);leanX+=(clamp((mx-G.drop.x)*.035,-12,12)*tl-leanX)*f;leanY+=(clamp((my+NAV-G.drop.y)*.035,-9,9)*tl-leanY)*f;
  let n=0;for(const t of tasks){if(t.gone)continue;t.s+=(n++-t.s)*Math.min(1,real*7)} // the line above is done: the rest move up
  pose();carry();if(open&&q2<.86)shut(true);
  water.advance(real);listen();
  if(rise){const g=started?M.r/62:0,h=Math.min(1,real/.07);rise.a+=(g-rise.a)*h;rise.b+=(rise.a-rise.b)*Math.min(1,real/.13)}
  applyDOM();if(show)draw();
}

/* ---------- start ---------- */
const scheme=matchMedia("(prefers-color-scheme: dark)");
function theme(){const t=document.documentElement.dataset.theme;night=t?t==="dark":scheme.matches;flag("night",night);moved()}
/* fewer moving things: the same three places as still pictures. Scrolling changes one for the next in a single cut */
let spot=-1;
const near=()=>{const p=clamp((scrollY-rootTop)/Math.max(1,root.offsetHeight-stick.offsetHeight),0,1);return p<.25?0:p<.75?.5:1};
function renderStill(){
  words();layout();P=spot=near();introA=1;pose();deal(TX.ideas[0]);ideaIn.textContent=TX.ideas[0].t;if(P<=0&&"got" in root.dataset)tasks=[];
  flag("moved",P>0);flag("busy",tasks.length>0);news.forEach(e=>e.remove());news=[];tell(TX.old,TX.old.when);
  const s=mainSeat(),u=unit=s.r/62;water.still(s.x/u,(s.y-NAV)/u,62);
  tasks.forEach((t,i)=>{const q=rowSeat(i);t.x=q.x;t.y=q.y;water.V.bead=q.r/u;water.plant({id:i,x:q.x/u,y:(q.y-NAV)/u,b:null});tks[i].classList.add("on");t.el.classList.add("on");$("u",t.el).style.setProperty("--f",[62,38,84][i]+"%")});
  water.fix();applyDOM();moved();draw();
}
function begin(){
  theme();openGL();see=[seeThrough(sea,[heroL]),seeThrough(sea,[win,inn,phone])];
  const change=new MutationObserver(m=>{theme();if(REDUCE)renderStill();else if(lang()!==LANG)restart()});change.observe(document.documentElement,{attributes:true,attributeFilter:["lang","data-theme"]});
  if(REDUCE){flag("still",true);renderStill();addEventListener("resize",renderStill);addEventListener("scroll",()=>{if(near()!==spot)renderStill()},{passive:true});scheme.addEventListener("change",()=>{theme();renderStill()});change.observe(root,{attributes:true,attributeFilter:["data-got"]});document.fonts.ready.then(renderStill);return}
  scheme.addEventListener("change",theme);words();layout();if(scrollY-rootTop>vh*.5)turn(2,true);pose();tell(TX.old,TX.old.when);
  const s=mainSeat(),u=unit=s.r/62,y=(s.y-NAV)/u;held.x=s.x;held.y=s.y-NAV;
  if(!stop){ // the opening is the app's own: a bead forms, then wells up to size, and the words rise with it
    flag("pre",true);rise={a:0,b:0};water.still(s.x/u,y,0);
    at(120,()=>{started=true;flag("pre",false);water.play("born");sfx("bloom");at(1300,()=>{rise=null});then(1300,1300,cycle)});
  }else{started=true;water.still(s.x/u,y,62);then(300,300,cycle)}
  let rt=0;addEventListener("resize",()=>{cancelAnimationFrame(rt);rt=requestAnimationFrame(()=>{if(vw===stick.clientWidth&&vh===span()&&DPR===ratio())return;layout();pose();const s=mainSeat();held.x=s.x;held.y=s.y-NAV})});
  hands();steps();
  const live=()=>{lastAct=clock};["scroll","pointermove","pointerdown","keydown","wheel","touchmove"].forEach(n=>addEventListener(n,live,{passive:true}));
  ["pointerup","keydown","click"].forEach(n=>addEventListener(n,()=>{if(!sndLive())sndOpen()},{passive:true,capture:true}));
  sndB.addEventListener("click",()=>{const on=sndLive();sndWant=!on;try{localStorage.setItem("plop.hero.sound",sndWant?"1":"0")}catch(_){}
    if(sndWant){sndOpen();lastAct=clock;setTimeout(()=>sfx("poke"),abank?0:400)}else if(actx)actx.suspend();sndLabel()});
  new IntersectionObserver(e=>{vis=e[e.length-1].isIntersecting}).observe(root);
  document.fonts.ready.then(()=>{layout();moved();warm()});
  requestAnimationFrame(frame);
}
/* ---------- one screen at a time ----------
   Scrolling down the page catches at the first screen, at the Mac and at the iPhone. One go of the wheel, the trackpad, a finger or a key plays
   the way to the next one in its own time, however hard it was; the next go, even on the way, leads one further, and after the iPhone the page scrolls on.
   The page itself stands still at its top meanwhile, so coming back up it stops by itself, at the iPhone. */
function turn(i,cut){
  if(i===stop&&!cut)return;stop=i;since=performance.now();const way=Math.abs(i/2-Pgoal)/.5*WAY;aim=i/2;
  if(cut){P=Pgoal=aim;Pv=0}visit(cut?0:way);
}
function steps(){
  const HOLD=600,LEAVE=900,top=()=>scrollY-rootTop<2,zoomed=()=>!!window.visualViewport&&visualViewport.scale>1.01,can=i=>i>=0&&i<=2;
  let wasTop=top(),scrolled=-1e9,used=-1e9,jump=false,later=0;
  const early=(t,i)=>t-since<(can(i)?HOLD:LEAVE);
  addEventListener("scroll",()=>{const t=performance.now(),is=top();if(t-scrolled>200)jump=t-used>200;scrolled=t;
    if(is&&!wasTop){since=t;if(jump)turn(0)}wasTop=is},{passive:true}); // back at the top by the page's own means (Home, the logo, a tap on the status bar): the first screen

  for(const n of["wheel","touchmove","touchend"])addEventListener(n,()=>{used=performance.now()},{passive:true});

  /* wheel and trackpad: what one go is has to be read from the stream, since a trackpad rolls on for a second or two after the fingers have left */
  const W={last:-1e9,dir:0,sum:0,at:-1e9,done:false,free:false,low:0,odd:-1e9,lump:-1e9,log:[]};
  const speed=(t,a,b)=>{let s=0;for(const l of W.log)if(l.t>t-b&&l.t<=t-a)s+=l.d;return s/(b-a)};
  const again=t=>{ // a second push while the first still rolls: it speeds up again, or simply does not fade
    const w=t-W.at;if(w<300)return false;
    if(t-W.odd>70){const v=speed(t,0,70);if(v>W.low*1.7+.25)return true;W.low=Math.min(W.low,v)} // just after a gap its speed cannot be told
    const n=speed(t,0,200);return w>1100&&t-W.lump>600&&n>.4&&n>.8*speed(t,200,600);
  };
  const mark=t=>{W.at=t;W.low=1e9};
  const wheel=e=>{
    if(e.ctrlKey||zoomed())return;const y=e.deltaY*(e.deltaMode===1?16:e.deltaMode===2?innerHeight:1),d=Math.abs(y);if(!y||Math.abs(e.deltaX)>d)return;
    const t=e.timeStamp,dir=y>0?1:-1,stay=()=>{if(e.cancelable)e.preventDefault()};
    const now=performance.now(),busy=now-last>90||now-late<120,gap=t-W.last,pause=gap>160&&!(busy&&gap<1000); // a computer that is busy hands over a roll in lumps: a gap of its making is no new push
    if(!pause&&dir!==W.dir&&d<4){if(!W.free)stay();return} // fingers that lift may twitch back
    const fresh=pause||dir!==W.dir;W.last=t;W.dir=dir;if(fresh)W.log=[];else if(gap>45){W.odd=t;if(d>1.8*W.log[W.log.length-1].d)W.lump=t}else if(gap<4&&t-W.odd<20)W.lump=t;
    W.log.push({t,d});while(W.log[0].t<t-600)W.log.shift();
    if(!top()){W.free=true;mark(t);return}
    if(fresh||(W.done||W.free)&&again(t)){W.sum=0;W.done=false;W.free=t-scrolled<200;if(W.free)mark(t)} // what has just scrolled the page to its top is spent there
    if(W.free)return;
    const i=stop+dir;if(W.done){stay();return}
    if(early(t,i)){W.sum+=d;stay();return}
    if(!can(i)){W.free=true;mark(t);return}
    stay();W.sum+=d;if(W.sum>=16){W.done=true;mark(t);turn(i)}
  };
  for(const e of[stick,document.querySelector("nav")])if(e)e.addEventListener("wheel",wheel,{passive:false});

  /* a finger: one swipe, one screen */
  let F=null;
  stick.addEventListener("touchstart",e=>{F=e.touches.length===1&&!zoomed()?{x:e.touches[0].clientX,y:e.touches[0].clientY,mine:null}:null},{passive:true});
  stick.addEventListener("touchmove",e=>{
    const t=performance.now();if(!F||F.mine===false)return;if(e.touches.length>1){F.mine=false;return}
    const x=e.touches[0].clientX-F.x,y=F.y-e.touches[0].clientY,d=Math.abs(y);
    if(F.mine===null){if(d<2&&Math.abs(x)<2)return;F.dir=y>0?1:-1;const i=stop+F.dir;F.mine=top()&&e.cancelable&&d>=Math.abs(x)&&(can(i)||F.dir>0&&early(t,i));if(!F.mine)return}
    if(e.cancelable)e.preventDefault();if(F.done||y*F.dir<12)return;
    F.done=true;const i=stop+F.dir;if(!can(i))return;if(early(t,i)){later=F.dir;setTimeout(()=>{if(later&&can(stop+later))turn(stop+later);later=0},HOLD-(t-since))}else turn(i);
  },{passive:false});
  const lift=()=>{F=null};stick.addEventListener("touchend",lift,{passive:true});stick.addEventListener("touchcancel",lift,{passive:true});

  /* keys that would scroll the page */
  addEventListener("keydown",e=>{
    if(e.defaultPrevented||e.altKey||e.ctrlKey)return;const k=e.key,o=e.target;
    if(k==="Home"||k==="ArrowUp"&&e.metaKey){if(top())turn(0);return}
    if(e.metaKey||o.closest&&o.closest("input,textarea,select,[contenteditable],[role=menu]")||k===" "&&o.closest&&o.closest("button,summary"))return;
    const dir=k==="ArrowDown"||k==="PageDown"||k===" "&&!e.shiftKey?1:k==="ArrowUp"||k==="PageUp"||k===" "&&e.shiftKey?-1:0;if(!dir)return;
    const t=used=performance.now(),i=stop+dir;if(!top())return;
    if(can(i)){e.preventDefault();if(t-since>(e.repeat?1100:250))turn(i)}else if(dir>0&&t-since<LEAVE)e.preventDefault();
  });
  document.addEventListener("click",e=>{if(e.target.closest&&e.target.closest('a[href="#top"]')&&top())turn(0)});
}
/* a press on the drop pinches one or two small ones off, a mouse can pull it along, and a press beside it sends a small one over: all as in the app */
function hands(){
  const where=e=>{const r=sea.getBoundingClientRect();return[(e.clientX-r.left)/unit,(e.clientY-r.top)/unit]},on=(x,y)=>!M.hide&&Math.hypot(x-M.x,y-M.y)<M.r+10/unit;
  stick.addEventListener("pointermove",e=>{
    const[x,y]=where(e);mx=x*unit;my=y*unit;mIn=e.pointerType==="mouse";
    if(!grab){stick.style.cursor=mIn&&on(x,y)&&!e.target.closest("a,button")?"grab":"";return}
    if(!grab.mouse){if(!grab.far&&Math.hypot(x-grab.x,y-grab.y)*unit>14){grab=null;water.release()}return} // a finger that moves on is a swipe, not a press
    if(Math.hypot(x-grab.x,y-grab.y)*unit>5)grab.go=1;if(!grab.go)return;
    const h=water.V.home,V=water.V.box,g=44;water.drag(clamp(h.x+x-grab.x,V.l+g,V.r-g)-h.x,clamp(h.y+y-grab.y,V.t+g,V.b-g)-h.y);
  },{passive:true});
  stick.addEventListener("pointerleave",()=>{mIn=false},{passive:true});
  stick.addEventListener("pointerdown",e=>{
    if(e.button||e.target.closest("a,button"))return;const[x,y]=where(e);if(!on(x,y)){grab={far:1,x,y};return}
    grab={x,y,mouse:e.pointerType==="mouse",u:clamp((x-M.x)/Math.max(M.r,20),-.9,.9),v:clamp((y-M.y)/Math.max(M.r,20),-.9,.9)};water.press(grab.u,grab.v);
    if(grab.mouse){stick.setPointerCapture(e.pointerId);stick.style.cursor="grabbing"}
  },{passive:true});
  const free=e=>{const g=grab;grab=null;if(!g)return;stick.style.cursor="";const[x,y]=where(e),tap=e.type==="pointerup"&&!g.go&&Math.hypot(x-g.x,y-g.y)*unit<9;
    if(g.far){if(tap)water.toward(x,y);return}water.release();if(tap){water.tap(g.u,g.v);sfx("poke")}};
  stick.addEventListener("pointerup",free,{passive:true});stick.addEventListener("pointercancel",free,{passive:true});
}
window.plopHero={water,get state(){return{stop,P,q1,q2,rush,news:news.length,got:nTold,clock,now:water.now(),tasks:tasks.length,ask:!!ask,open,r:M.r*unit,unit}},manual(v){manual=!!v},go(p,cut){turn(Math.round(p*2),cut);if(cut)aim=P=Pgoal=p},tick(ms){for(let n=Math.max(1,Math.round(ms*.12));n--;)advance(1/120,!n)}};
begin();
})();
