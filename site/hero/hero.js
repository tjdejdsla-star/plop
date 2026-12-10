/* plop hero
   The first screen is only the drop: one line falls in, the drop thinks, then splits the line into tasks.
   Scrolling pulls the camera back until a Mac window closes around the same drop, then that window closes in and becomes an iPhone.
   Sound is the app's own xylophone set, its sounds for the drop (wood.wav beside this file): only from the water, only after a first touch, with a switch.
   Self-contained: injects its own CSS, builds its DOM inside <section id="plopHero">, draws the drop with the app's own shader.
   Everything the page scrolls is transform/opacity only; the drop follows its targets with springs. */
(()=>{
"use strict";
const root=document.getElementById("plopHero");if(!root)return;root.classList.add("plh-on"); // the page keeps the headline back until this script has it (see index.html)
const SRC=(document.currentScript&&document.currentScript.src)||"";
const LOGO=root.dataset.logo||(SRC?new URL("../assets/logo-white.svg",SRC).href:"");
const REDUCE=matchMedia("(prefers-reduced-motion: reduce)").matches;

/* ---------- words ---------- */
const T={
  en:{
    ideas:[
      {t:"Draft the pitch deck, book the meeting, and check flight prices",p:[["Draft the pitch deck","c"],["Book the meeting","g"],["Check flight prices","x"]]},
      {t:"Fix the Safari login bug and plan a dark mode",p:[["Fix Safari login","c"],["Plan dark mode","g"]]},
      {t:"Summarize this video, draft the post, and make a thumbnail",p:[["Summarize the video","g"],["Draft the post","c"],["Make a thumbnail","l"]]}
    ],
    ai:{c:"Claude Code",g:"Gemini",x:"Codex",l:"Local model"},
    pts:["Nothing to write down","The right AI for every piece","An agent of your own"],
    capM:["Mac","On your Mac, wide open.","Every piece you handed off, in one window."],
    capP:["iPhone","Out the door, in your pocket.","Drop a line from anywhere. Your Mac does the work."],
    col:"Handed off",ph:"Hand it off or ask",auto:"Auto",menu:["Today","Notes","Made","Automations"],plb:"PROJECTS",
    proj:["Web app","My app","Reading list","Home","Everything else"],use:"AI usage",hint:"Scroll",snd:["Turn sound on","Turn sound off"]
  },
  ko:{
    ideas:[
      {t:"발표 자료 만들고, 회의 잡고, 항공권 가격도 알아봐 줘",p:[["발표 자료 만들기","c"],["회의 일정 잡기","g"],["항공권 가격 알아보기","x"]]},
      {t:"사파리 로그인 버그 고치고, 다크 모드도 계획해 줘",p:[["사파리 로그인 고치기","c"],["다크 모드 계획하기","g"]]},
      {t:"이 영상 요약하고, 글 초안 쓰고, 썸네일도 만들어 줘",p:[["영상 요약하기","g"],["글 초안 쓰기","c"],["썸네일 만들기","l"]]}
    ],
    ai:{c:"Claude Code",g:"Gemini",x:"Codex",l:"로컬 모델"},
    pts:["적어 두지 않아도 돼요","일마다 알맞은 AI 에게","나만의 에이전트가 돼요"],
    capM:["Mac","집 Mac 에서는 넓게.","맡긴 일이 어디까지 왔는지 한 창에서 봐요."],
    capP:["iPhone","밖에서는 주머니 속에서.","어디서든 한 줄만 떨어뜨리면, 일은 집 Mac 이 해요."],
    col:"맡긴 일",ph:"맡기거나 물어보세요",auto:"알아서",menu:["오늘","메모","만든 것","자동화"],plb:"프로젝트",
    proj:["웹 앱","내 앱","모아 보기","집","그 밖의 일"],use:"AI 사용량",hint:"아래로",snd:["소리 켜기","소리 끄기"]
  }
};
const AIC={c:"#d97757",g:"#6b8cff",x:"#8d8d8d",l:"var(--pi)"};
let LANG=(document.documentElement.lang||"en").toLowerCase().startsWith("ko")?"ko":"en",TX=T[LANG];

/* ---------- css (Nu = N design pixels of a device, scaled by that device's --u) ---------- */
const CSS=`
.plh{position:relative;height:440vh;padding:0;--pp:light-dark(#f3f3f1,#0c0c0c);--pc:light-dark(#ffffff,#1a1a1a);--pf:light-dark(#dcdcd8,#333333);--pl:light-dark(rgba(0,0,0,.09),rgba(255,255,255,.1));--pm:light-dark(#767676,#8f8f8f);--pi:light-dark(#121212,#f1f1f1);--pi2:light-dark(#3a3a3a,#cfcfcf);--bz:light-dark(#1b1b1b,#2c2c2c)}
.plh *{box-sizing:border-box}
.plh-stick{position:sticky;top:0;height:100vh;height:100lvh;overflow:hidden;background:var(--bg,#fff);contain:layout paint;-webkit-user-select:none;user-select:none}
.plh-gl{position:absolute;left:0;top:0;z-index:4;pointer-events:none}
.plh-head{position:absolute;left:0;right:0;z-index:5;text-align:center;padding:0 20px;will-change:transform,opacity}
.plh-head h1{font-weight:400;font-size:clamp(36px,min(6vw,9.6vh),84px);line-height:1.02;letter-spacing:-.045em;margin:0 auto;max-width:14em;text-wrap:balance;color:var(--pi)}
html:lang(ko) .plh-head h1{font-weight:500;font-size:clamp(28px,min(4.7vw,7.6vh),66px);line-height:1.14;letter-spacing:-.04em;max-width:none;word-break:keep-all}
html:lang(ko) .plh.nar .plh-head h1{font-size:clamp(21px,6.3vw,30px)}
.plh-head .cta{display:flex;flex-wrap:wrap;justify-content:center;gap:10px;margin-top:clamp(14px,3vh,26px)}
.plh-head .btn{min-height:44px;padding:0 20px;font-size:15px}
.plh-head>*{transform-origin:50% 100%;will-change:transform,opacity}
.plh.pre .plh-head>*{opacity:0}
.plh-hero{position:absolute;inset:0;z-index:3;pointer-events:none;will-change:opacity}
.plh-idea{position:absolute;left:0;right:0;top:0;text-align:center;padding:0 22px;font-size:clamp(16px,1.7vw,23px);line-height:1.35;color:var(--pi);letter-spacing:-.012em;text-wrap:balance}
.plh-idea b{display:inline-block;font-weight:inherit;transform:translateY(-50%)}
.plh-idea i{display:inline-block;font-style:normal;white-space:nowrap}
.plh-idea span{display:inline-block;opacity:0;transform:translateY(7px);white-space:pre}
.plh-idea.in span{opacity:1;transform:none;transition:opacity .3s ease,transform .5s cubic-bezier(.2,.8,.2,1);transition-delay:calc(var(--i)*15ms)}
.plh-idea.go b{transform:translateY(-50%) scale(.1,.4);opacity:0;transition:transform .24s cubic-bezier(.6,0,.9,.4),opacity .2s ease-in}
.plh-tk{position:absolute;left:0;top:0;width:210px;margin-left:-105px;text-align:center;opacity:0;transform:translateY(7px);transition:opacity .35s ease,transform .5s cubic-bezier(.2,.8,.2,1)}
.plh-tk.on{opacity:1;transform:none}
.plh-tk b{display:block;font-weight:500;font-size:clamp(13px,1.15vw,16px);line-height:1.3;letter-spacing:-.012em;color:var(--pi);transition:color .4s ease}
.plh-tk small{display:inline-flex;align-items:center;gap:6px;font-size:12.5px;color:var(--pm);margin-top:3px}
.plh-tk small i,.plh-row small i{width:6px;height:6px;border-radius:50%;flex:none}
.plh-tk svg{position:absolute;left:50%;top:-33px;width:22px;height:22px;margin-left:-11px;fill:none;stroke:var(--pm);stroke-width:2;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:24;stroke-dashoffset:24;transition:stroke-dashoffset .4s ease .12s}
.plh-tk.done svg{stroke-dashoffset:0}
.plh-tk.done b{color:var(--pm)}
.plh.nar .plh-tk{width:116px;margin-left:-58px}
.plh.nar .plh-tk small{font-size:11.5px}
.plh-pts{position:absolute;left:0;right:0;display:flex;justify-content:center;gap:clamp(18px,3.4vw,52px);font-size:clamp(13px,1.1vw,15px);color:var(--pm);letter-spacing:-.005em}
.plh-pts span{display:flex;align-items:center;gap:9px;white-space:nowrap;transition:color .45s ease,opacity .45s ease}
.plh-pts span::before{content:"";width:5px;height:5px;border-radius:50%;background:currentColor;opacity:.4;transition:opacity .45s ease,transform .45s cubic-bezier(.2,.8,.2,1)}
.plh-pts span.on{color:var(--pi)}
.plh-pts span.on::before{opacity:1;transform:scale(1.5)}
.plh.nar .plh-pts span{position:absolute;opacity:0}
.plh.nar .plh-pts span.on{opacity:1}
.plh-hint{position:absolute;left:50%;width:22px;height:22px;margin-left:-11px;color:var(--pm);animation:phbob 2.2s ease-in-out infinite}
.plh-hint svg{width:22px;height:22px;fill:none;stroke:currentColor;stroke-width:1.6;stroke-linecap:round;stroke-linejoin:round}
@keyframes phbob{0%,100%{transform:translateY(-2px);opacity:.5}50%{transform:translateY(3px);opacity:1}}
.plh-cap{position:absolute;left:0;right:0;top:0;z-index:3;text-align:center;padding:0 20px;opacity:0;pointer-events:none;will-change:transform,opacity;color:var(--pi)}
.plh-cap em{display:block;font-style:normal;font-size:12.5px;letter-spacing:.16em;text-transform:uppercase;color:var(--pm);font-weight:500}
.plh-cap b{display:block;font-weight:400;font-size:clamp(24px,min(3.3vw,5.4vh),46px);letter-spacing:-.04em;line-height:1.1;margin-top:8px}
html:lang(ko) .plh-cap b{font-weight:500;letter-spacing:-.035em;font-size:clamp(22px,min(3vw,5vh),42px);line-height:1.18}
.plh-cap span{display:block;font-size:clamp(14px,1.25vw,17px);color:var(--pi2);margin-top:8px;text-wrap:balance}

.plh-win,.plh-phone{position:absolute;left:0;top:0;transform-origin:0 0;will-change:transform;color:var(--pi);font-size:15u;line-height:1.3;letter-spacing:-.01em;pointer-events:none}
.plh-shell{position:absolute;left:0;top:0;z-index:0;transform-origin:0 0;will-change:transform;pointer-events:none}
.plh-shell div{position:absolute;background:var(--pp);box-shadow:0 0 0 1px var(--pl)}
.plh-win{z-index:1;border-radius:14u;overflow:hidden}
.plh-win svg,.plh-phone svg{fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
.plw-side{position:absolute;left:0;top:0;bottom:0;background:#101010;color:#f2f2f2}
.plw-tl{position:absolute;left:14u;top:14u;display:flex;gap:7u}
.plw-tl i{width:11u;height:11u;border-radius:50%;background:#343434}
.plw-lg{position:absolute;left:20u;right:18u;top:44u;height:32u;display:flex;align-items:center;justify-content:space-between}
.plw-lg img{height:22u;width:auto;display:block}
.plw-lg b{font-weight:600;font-size:23u;letter-spacing:-.03em}
.plw-bell{width:32u;height:32u;border-radius:50%;background:#222;display:grid;place-items:center}
.plw-bell svg{width:15u;height:15u}
.plw-menu{position:absolute;left:8u;right:8u;top:94u}
.plw-menu div{display:flex;align-items:center;gap:12u;height:36u;padding:0 12u;font-size:15u;font-weight:500;white-space:nowrap}
.plw-menu svg{width:16u;height:16u;flex:none}
.plw-menu em{margin-left:auto;font-style:normal;font-weight:400;font-size:12.5u;color:#8a8a8a}
.plw-hr{position:absolute;left:20u;right:20u;top:256u;height:1px;background:#2a2a2a}
.plw-plb{position:absolute;left:20u;top:272u;font-size:11.5u;letter-spacing:.06em;color:#8a8a8a}
.plw-proj{position:absolute;left:8u;right:8u;top:294u}
.plw-proj div{display:flex;align-items:center;height:34u;padding:0 12u;font-size:14.5u;white-space:nowrap}
.plw-proj i{margin-left:auto;width:5u;height:5u;border-radius:50%;background:#5c5c5c}
.plw-use{position:absolute;left:20u;right:20u;bottom:16u;padding-top:13u;border-top:1px solid #2a2a2a;display:flex;align-items:center;gap:10u;font-size:11.5u;color:#8a8a8a;white-space:nowrap}
.plw-use span{display:inline-flex;align-items:center;gap:5u}
.plw-use span i{width:5u;height:5u;border-radius:50%}
.plw-use span u{width:26u;height:2u;border-radius:2u;background:linear-gradient(90deg,#f2f2f2 var(--f),#3a3a3a var(--f))}
.plw-stage{position:absolute;top:0;bottom:0}
.plw-in{position:absolute;inset:0;opacity:0;will-change:opacity}
.plw-col{position:absolute;right:0;top:0;bottom:0;border-left:1px solid var(--pl)}
.plw-col h4{position:absolute;left:20u;top:22u;margin:0;font-size:15u;font-weight:600;letter-spacing:-.01em}
.plh-rows{position:absolute;left:0;right:0}
.plh-row{position:relative;height:64u;padding:9u 14u 0 58u;opacity:0;transform:translateY(6u);transition:opacity .35s ease,transform .5s cubic-bezier(.2,.8,.2,1)}
.plh-row.on{opacity:1;transform:none}
.plh-row b{display:block;font-size:16.5u;font-weight:500;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;transition:color .4s ease}
.plh-row small{display:flex;align-items:center;gap:6u;font-size:12.5u;color:var(--pm);margin-top:2u}
.plh-row small i{width:6u;height:6u}
.plh-row svg{position:absolute;left:24u;top:22u;width:20u;height:20u;stroke:var(--pm);stroke-width:2;stroke-dasharray:24;stroke-dashoffset:24;transition:stroke-dashoffset .4s ease .12s}
.plh-row.done svg{stroke-dashoffset:0}
.plh-row.done b{color:var(--pm)}
.plh-cmp{position:absolute;left:44u;right:44u;bottom:24u;height:100u;border-radius:28u;background:var(--pc);box-shadow:0 0 0 1px var(--pl),0 16u 36u -18u rgba(0,0,0,.24)}
.plh-cmp p{position:absolute;left:20u;right:20u;top:16u;margin:0;font-size:16.5u;color:var(--pm);white-space:nowrap;overflow:hidden;transition:opacity .18s ease}
.plh-cmp p.has{color:var(--pi)}
.plh-cmp p.out{opacity:0}
.plh-cmp .pl{position:absolute;left:16u;bottom:15u;width:24u;height:24u}
.plh-cmp .chip{position:absolute;left:52u;bottom:12u;height:30u;padding:0 10u 0 12u;border-radius:99u;box-shadow:inset 0 0 0 1px var(--pl);font-size:13.5u;display:flex;align-items:center;gap:3u}
.plh-cmp .chip svg{width:13u;height:13u}
.plh-cmp .cb{position:absolute;right:11u;bottom:11u;width:36u;height:36u;border-radius:50%;background:var(--pi);color:var(--pc);display:grid;place-items:center}
.plh-cmp .cb svg{width:17u;height:17u;stroke-width:2}
.plh-phone{z-index:2;width:412u;height:822u;opacity:0;will-change:transform,opacity}
.plp-scr{position:absolute;left:11u;top:11u;right:11u;bottom:11u;border-radius:49u;overflow:hidden}
.plp-sb{position:absolute;left:34u;right:30u;top:19u;display:flex;justify-content:space-between;align-items:center;font-size:15.5u;font-weight:600}
.plp-sb i{font-style:normal;font-size:8u;letter-spacing:2.5u}
.plp-is{position:absolute;left:50%;top:11u;width:120u;height:35u;margin-left:-60u;border-radius:20u;background:#000}
.plp-hd{position:absolute;left:28u;right:28u;top:74u;display:flex;justify-content:space-between}
.plp-hd svg{width:24u;height:24u}
.plp-scr .plh-rows{top:470u}
.plp-scr .plh-row{padding-left:56u}
.plp-scr .plh-row svg{left:22u}
.plp-scr .plh-cmp{left:12u;right:12u;bottom:14u;border-radius:30u}
.plh-snd{position:absolute;right:16px;z-index:6;width:38px;height:38px;padding:0;border:0;border-radius:50%;background:none;color:var(--pm);cursor:pointer;display:grid;place-items:center;transition:color .2s ease,opacity .5s ease;-webkit-tap-highlight-color:transparent}
.plh-snd:hover{color:var(--pi)}
.plh-snd:focus-visible{outline:2px solid var(--pi);outline-offset:1px}
.plh-snd svg{width:20px;height:20px;fill:none;stroke:currentColor;stroke-width:1.6;stroke-linecap:round;stroke-linejoin:round}
.plh-snd .w{transition:opacity .2s ease}
.plh-snd .x{opacity:0;transition:opacity .2s ease}
.plh-snd[aria-pressed=false] .w{opacity:0}
.plh-snd[aria-pressed=false] .x{opacity:1}
.plh.pre .plh-snd{opacity:0}
.plh.nar .plh-snd{right:8px}
.plh.still .plh-snd{display:none}
.plh-fb{position:absolute;z-index:4;border-radius:50%;background:radial-gradient(circle at 34% 28%,rgba(255,255,255,.95) 0 6%,transparent 22%),radial-gradient(circle at 50% 50%,transparent 58%,rgba(0,0,0,.1) 100%);box-shadow:8px 22px 40px -10px rgba(0,0,0,.25),inset 0 0 0 1px rgba(0,0,0,.06);display:none}
.plh.nogl .plh-fb{display:block}
.plh.still{height:auto}
.plh.still .plh-stick{position:relative;background:var(--pp)}
.plh.still .plh-shell,.plh.still .plh-win,.plh.still .plh-phone,.plh.still .plh-cap,.plh.still .plh-hint{display:none}
@media (prefers-reduced-motion:reduce){.plh *{transition:none!important;animation:none!important}}
`.replace(/(-?\d*\.?\d+)u\b/g,"calc(var(--u)*$1)");
document.head.appendChild(Object.assign(document.createElement("style"),{textContent:CSS}));

/* ---------- small tools ---------- */
const clamp=(v,a,b)=>v<a?a:v>b?b:v,lerp=(a,b,t)=>a+(b-a)*t,seg=(x,a,b)=>clamp((x-a)/(b-a),0,1);
const sstep=u=>{u=clamp(u,0,1);return u*u*(3-2*u)},smoother=u=>{u=clamp(u,0,1);return u*u*u*(u*(u*6-15)+10)};
const easeOut=u=>1-Math.pow(1-u,3),easeIO=sstep,easeSuck=u=>Math.pow(u,1.8);
function el(tag,cls,html){const e=document.createElement(tag);if(cls)e.className=cls;if(html!=null)e.innerHTML=html;return e}
const IC={
  cal:'<svg viewBox="0 0 24 24"><rect x="4" y="5.5" width="16" height="14.5" rx="3"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/></svg>',
  doc:'<svg viewBox="0 0 24 24"><path d="M7 3.5h7l4 4V19a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5A1.5 1.5 0 0 1 7.5 3.5zM9.5 12h5M9.5 16h5"/></svg>',
  box:'<svg viewBox="0 0 24 24"><path d="M12 3.5l7.5 4.2v8.6L12 20.5l-7.5-4.2V7.7zM4.8 7.9L12 12l7.2-4.1M12 12v8.3"/></svg>',
  loop:'<svg viewBox="0 0 24 24"><path d="M19 8.5A7.5 7.5 0 0 0 5.6 8M5 15.5a7.5 7.5 0 0 0 13.4.5M19 4v4.5h-4.5M5 20v-4.5h4.5"/></svg>',
  bell:'<svg viewBox="0 0 24 24"><path d="M6 17V11a6 6 0 0 1 12 0v6l1.5 2h-15zM10 21h4"/></svg>',
  plus:'<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  down:'<svg viewBox="0 0 24 24"><path d="M6 9l6 6 6-6"/></svg>',
  up:'<svg viewBox="0 0 24 24"><path d="M12 19V6M6 11l6-6 6 6"/></svg>',
  check:'<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7"/></svg>',
  menu:'<svg viewBox="0 0 24 24"><path d="M4 8h16M4 15h10"/></svg>',
  talk:'<svg viewBox="0 0 24 24"><path d="M20 12a7.5 7.5 0 0 1-11 6.6L4.5 20l1.2-4A7.5 7.5 0 1 1 20 12z"/></svg>'
};

/* ---------- dom ---------- */
const head=root.querySelector(".plh-head")||el("div","plh-head");
const stick=el("div","plh-stick"),cv=el("canvas","plh-gl"),heroL=el("div","plh-hero"),shell=el("div","plh-shell","<div></div>"),scr=shell.firstChild,win=el("div","plh-win"),phone=el("div","plh-phone"),fb=el("div","plh-fb");
const capM=el("div","plh-cap"),capP=el("div","plh-cap");
const sndB=el("button","plh-snd",'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9.5v5h3.2l4.3 3.6V5.9L7.2 9.5z"/><path class="w" d="M15 9.2a4 4 0 0 1 0 5.6M17.6 6.8a7.4 7.4 0 0 1 0 10.4"/><path class="x" d="M15.5 9.8l4.4 4.4M19.9 9.8l-4.4 4.4"/></svg>');sndB.type="button";
const cmpHTML=()=>`<div class="plh-cmp"><p></p><span class="pl">${IC.plus}</span><span class="chip"><b style="font-weight:inherit" data-x="auto"></b>${IC.down}</span><span class="cb">${IC.up}</span></div>`;
const rowHTML=()=>`<div class="plh-row">${IC.check}<b></b><small><span></span><i></i></small></div>`;
win.innerHTML=`<div class="plw-side"><div class="plw-tl"><i></i><i></i><i></i></div><div class="plw-lg">${LOGO?`<img src="${LOGO}" alt="">`:"<b>plop</b>"}<span class="plw-bell">${IC.bell}</span></div><div class="plw-menu"></div><div class="plw-hr"></div><div class="plw-plb"></div><div class="plw-proj"></div><div class="plw-use"><b style="font-weight:inherit" data-x="use"></b><span><i style="background:#d97757"></i><u style="--f:62%"></u></span><span><i style="background:#6b8cff"></i><u style="--f:34%"></u></span></div></div>
<div class="plw-stage"><div class="plw-in">${cmpHTML()}</div></div>
<div class="plw-col"><h4 data-x="col"></h4><div class="plh-rows" style="top:calc(var(--u)*64)">${rowHTML().repeat(3)}</div></div>`;
phone.innerHTML=`<div class="plp-scr"><div class="plp-sb"><span>9:41</span><i>●●●</i></div><div class="plp-is"></div><div class="plp-hd">${IC.menu}${IC.talk}</div><div class="plh-rows">${rowHTML().repeat(3)}</div>${cmpHTML()}</div>`;
heroL.innerHTML=`<div class="plh-idea"><b></b></div>${`<div class="plh-tk">${IC.check}<b></b><small><i></i><span></span></small></div>`.repeat(3)}<div class="plh-pts"><span></span><span></span><span></span></div><div class="plh-hint">${IC.down}</div>`;
capM.innerHTML=capP.innerHTML="<em></em><b></b><span></span>";
while(root.firstChild)root.removeChild(root.firstChild);
stick.append(shell,win,phone,heroL,capM,capP,fb,cv,head,sndB);root.appendChild(stick);
const ideaEl=heroL.querySelector(".plh-idea"),ideaIn=ideaEl.firstChild,tks=[...heroL.querySelectorAll(".plh-tk")],ptsEl=heroL.querySelector(".plh-pts"),pts=[...ptsEl.children],hint=heroL.querySelector(".plh-hint");
const wSide=win.querySelector(".plw-side"),wStage=win.querySelector(".plw-stage"),wCol=win.querySelector(".plw-col"),wIn=win.querySelector(".plw-in"),wCmp=wIn.querySelector(".plh-cmp"),pCmp=phone.querySelector(".plh-cmp");
const pRowsEl=phone.querySelector(".plh-rows"),wRows=[...win.querySelectorAll(".plh-row")],pRows=[...phone.querySelectorAll(".plh-row")],cmpP=[win.querySelector(".plh-cmp p"),phone.querySelector(".plh-cmp p")];
function words(){
  TX=T[LANG];
  root.querySelectorAll("[data-x]").forEach(e=>{e.textContent=TX[e.dataset.x]});sndLabel();
  const ic=[IC.cal,IC.doc,IC.box,IC.loop],n=[2,4,7,3];
  win.querySelector(".plw-menu").innerHTML=TX.menu.map((m,i)=>`<div>${ic[i]}${m}<em>${n[i]}</em></div>`).join("");
  win.querySelector(".plw-plb").textContent=TX.plb;
  win.querySelector(".plw-proj").innerHTML=TX.proj.map((m,i)=>`<div>${m}${i===1||i===4?"<i></i>":""}</div>`).join("");
  pts.forEach((e,i)=>e.textContent=TX.pts[i]);
  [[capM,TX.capM],[capP,TX.capP]].forEach(([c,t])=>{c.children[0].textContent=t[0];c.children[1].textContent=t[1];c.children[2].textContent=t[2]});
  cmpP.forEach(p=>{if(!p.classList.contains("has"))p.textContent=TX.ph});
}

/* ---------- state ---------- */
let vw=0,vh=0,NAV=0,rootTop=0,scrollLen=1,narrow=false,DPR=1,dprCap=2;
let P=0,Pgoal=0,Pv=0,q1=0,q2=0,e1=0,de=0; // scroll progress (smoothed), act 1 and act 2 amounts, eased zoom, eased crossing
let clock=0,timers=[],epoch=0,balls=[],main=null,pnd=null,rgLast="",K=12,started=false,phase=0,nIdea=0,nTask=3;
let mx=0,my=0,mIn=false,leanX=0,leanY=0,phNudge=0,phNudgeV=0,landed=0,introA=0,seed=null,rise=null;
const G={}; // geometry, rebuilt on resize
const Wt={x:0,y:0,k:1},Ph={x:0,y:0,k:1}; // where the window's and the phone's insides are right now
const Sh={x:0,y:0,w:0,h:0,k:1,r:0,b:0,m:0},Cm={l:0,r:0,b:0,u:1,m:0}; // the one body both share: a window that closes in around the drop and becomes the phone
const at=(ms,fn)=>{timers.push({t:clock+ms/1000,fn,ep:epoch})};

class Ball{constructor(x,y,r){this.x=x;this.y=y;this.r=r;this.z=0;this.vx=0;this.vy=0;this.vr=0;this.vz=0;this.tx=x;this.ty=y;this.tr=r;this.tz=0;
  this.k=170;this.c=19;this.kr=150;this.cr=17;this.w=.035;this.tw=.035;this.vw=0;this.seed=Math.random()*9;this.sh=1;this.path=null;this.anchor=null;this.pa=null;this.ff=.8;this.sx=0;this.sy=0;this.crisp=1;this.cap=.2}}
const add=b=>{if(balls.length<16)balls.push(b);return b};
const drop=b=>{const i=balls.indexOf(b);if(i>0)balls.splice(i,1)};

/* ---------- geometry ---------- */
const WD={W:1160,H:700,S:216,C:312};
function layout(){
  vw=stick.clientWidth;vh=Math.min(window.innerHeight,stick.clientHeight)||stick.clientHeight;
  narrow=vw<760;root.classList.toggle("nar",narrow);
  const nav=document.querySelector("nav");NAV=nav&&getComputedStyle(nav).position==="sticky"?nav.offsetHeight:0;
  if(root.classList.contains("still")){stick.style.height=Math.max(420,window.innerHeight-NAV)+"px";vh=stick.clientHeight;NAV=0}
  if(!root.classList.contains("still")){root.style.marginTop="";const top=root.getBoundingClientRect().top+window.scrollY;root.style.marginTop=NAV&&Math.abs(top-NAV)<2?-NAV+"px":""}
  const r=root.getBoundingClientRect();rootTop=r.top+window.scrollY;scrollLen=Math.max(1,root.offsetHeight-stick.offsetHeight);
  Object.assign(WD,narrow?{W:900,H:640,S:168,C:276}:{W:1160,H:700,S:216,C:312});
  // first screen
  head.style.top=NAV+clamp(vh*.05,14,48)+"px";sndB.style.top=NAV+(narrow?4:12)+"px";
  const hb=head.offsetTop+head.offsetHeight,floor=vh-(narrow?64:78),av=Math.max(240,floor-hb);
  const R0=clamp(av*.18,40,Math.min(112,vw*.2));
  const iy=hb+av*.07,dy=iy+Math.max(58,av*.24)+R0,spread=Math.min(270,vw*.31),ty=dy+R0+av*.13;
  G.R0=R0;G.drop={x:vw/2,y:dy};G.idea={x:vw/2,y:iy};
  G.hs={3:[-1,0,1].map(i=>({x:vw/2+i*spread,y:ty+(i?0:av*.035)})),2:[-1,1].map(i=>({x:vw/2+i*spread*.62,y:ty}))};G.hsR=narrow?10:14;
  ideaEl.style.top=G.idea.y+"px";ptsEl.style.top=floor+(narrow?8:14)+"px";hint.style.top=vh-30+"px";hint.style.display=vh<620?"none":"";
  placeTk();
  // captions, the window and the phone
  const capTop=NAV+clamp(vh*.034,12,34);capM.style.top=capP.style.top=capTop+"px";
  const capH=Math.max(capM.offsetHeight,capP.offsetHeight)+clamp(vh*.03,12,30),top0=capTop+capH,room=vh-top0-22;
  const s1=Math.min(1,(vw-(narrow?20:64))/WD.W,room/WD.H);G.s1=s1;
  win.style.setProperty("--u",s1+"px");win.style.width=WD.W*s1+"px";win.style.height=WD.H*s1+"px";
  wSide.style.width=WD.S*s1+"px";wStage.style.left=WD.S*s1+"px";wStage.style.right=wCol.style.width=WD.C*s1+"px";
  G.ax=WD.S+(WD.W-WD.S-WD.C)/2;G.ay=WD.H*.37;G.Rw=clamp(WD.H*.115,54,84);
  G.w1={x:(vw-WD.W*s1)/2,y:top0+Math.max(0,room-WD.H*s1)*(narrow?.3:.4)};
  const m=40,dx=G.drop.x,ddy=G.drop.y; // at the start the window is so close that its stage fills the whole view
  G.k0=Math.max(1,(dx+m)/((G.ax-WD.S)*s1),(vw-dx+m)/((WD.W-WD.C-G.ax)*s1),(ddy+m)/(G.ay*s1),(vh-ddy+m)/((WD.H-G.ay)*s1));
  const sp=Math.min(1,(vh-top0+8-16)/822,(vw-36)/412);G.sp=sp;phone.style.setProperty("--u",sp+"px");
  const pw=412*sp,pH=822*sp;
  G.p2={x:(vw-pw)/2,y:top0+Math.max(0,vh-top0-16-pH)*.4};G.p2c={x:vw/2,y:G.p2.y+pH/2};
  G.w1c={x:G.w1.x+WD.W*s1/2,y:G.w1.y+WD.H*s1/2};
  resizeGL();
}
function placeTk(){const hs=G.hs[nTask]||G.hs[3];tks.forEach((e,i)=>{const s=hs[i];if(s){e.style.left=s.x+"px";e.style.top=s.y+G.hsR+13+"px"}})}
const wpt=(x,y)=>({x:Wt.x+x*G.s1*Wt.k,y:Wt.y+y*G.s1*Wt.k}),ppt=(x,y)=>({x:Ph.x+x*G.sp*Ph.k,y:Ph.y+y*G.sp*Ph.k});

/* ---------- where things are for this much scroll ---------- */
const A1=[.04,.42],A2=[.52,.9];
function pose(){
  q1=seg(P,A1[0],A1[1]);q2=seg(P,A2[0],A2[1]);e1=smoother(q1);de=smoother(seg(q2,.04,.74));
  // window: the drop's seat inside it stays under the drop while the camera pulls back
  const s1=G.s1,sp=G.sp,Ww=WD.W*s1,Wh=WD.H*s1,fa={x:G.w1.x+G.ax*s1,y:G.w1.y+G.ay*s1},k1=Math.exp(Math.log(G.k0)*(1-e1));
  const ax=lerp(G.drop.x,fa.x,e1),ay=lerp(G.drop.y,fa.y,e1);
  Wt.k=k1;Wt.x=ax-G.ax*s1*k1;Wt.y=ay-G.ay*s1*k1;
  // then its walls close in around the drop: the side list goes first, the task column next, the body grows tall and a bezel inks in
  const pw=412*sp,pH=822*sp;
  if(q2<=0){Sh.x=Wt.x;Sh.y=Wt.y;Sh.w=Ww;Sh.h=Wh;Sh.k=k1;Sh.r=14*s1;Sh.b=0;Sh.m=0;Ph.x=G.p2.x;Ph.y=G.p2.y}
  else{
    const ml=smoother(seg(q2,0,.62)),mr=smoother(seg(q2,.07,.72)),mh=smoother(seg(q2,.14,.76)),m=(ml+mr)/2;
    const xl=lerp(G.w1.x,G.p2.x,ml),xr=lerp(G.w1.x+Ww,G.p2.x+pw,mr),h=lerp(Wh,pH,mh),cy=lerp(G.w1c.y,G.p2c.y,mh)+phNudge*mh;
    Sh.x=xl;Sh.w=xr-xl;Sh.h=h;Sh.y=cy-h/2;Sh.k=1;Sh.m=m;Sh.r=lerp(14*s1,60*sp,smoother(seg(q2,.1,.74)));Sh.b=11*sp*smoother(seg(q2,.3,.8));
    Ph.x=xl+(Sh.w-pw)/2;Ph.y=cy-pH/2;
    // the composer is the same one all the way: it narrows with the walls and ends exactly where the phone's sits
    Cm.m=m;Cm.u=lerp(s1,sp,m);Cm.l=lerp(G.w1.x+(WD.S+44)*s1,G.p2.x+23*sp,ml);Cm.r=lerp(G.w1.x+(WD.W-WD.C-44)*s1,G.p2.x+pw-23*sp,mr);Cm.b=Sh.y+Sh.h-Sh.b-lerp(24*s1,14*sp,mh);
  }
  Ph.k=1;
}
function mainSeat(){
  const a=wpt(G.ax,G.ay),ra=Math.exp(lerp(Math.log(G.R0),Math.log(G.Rw*G.s1*Wt.k),e1));
  if(de<=0)return{x:a.x,y:a.y,r:ra};
  const b=ppt(206,261),d=Math.hypot(b.x-a.x,b.y-a.y),arc=Math.sin(Math.PI*de)*Math.min(d*.14,40);
  return{x:lerp(a.x,b.x,de),y:lerp(a.y,b.y,de)-arc,r:lerp(ra,66*G.sp*Ph.k,de)*(1-.1*Math.sin(Math.PI*de))};
}
function slotSeat(i){
  const h=(G.hs[nTask]||G.hs[3])[i]||G.hs[3][1],f=smoother(seg(q1,.12+i*.03,.86+i*.03)),m=wpt(WD.W-WD.C+34,96+64*i);
  let x=lerp(h.x,m.x,f),y=lerp(h.y,m.y,f),r=lerp(G.hsR,8.5*G.s1*Wt.k,f);
  const d=smoother(seg(q2,.02+i*.035,.62+i*.05));
  if(d>0){const p=ppt(43,513+64*i),dist=Math.hypot(p.x-x,p.y-y);x=lerp(x,p.x,d);y=lerp(y,p.y,d)-Math.sin(Math.PI*d)*clamp(dist*.1,10,40);r=lerp(r,8.5*G.sp,d)}
  return{x,y,r};
}
function ideaSeat(){
  const m=wpt(WD.S+66,WD.H-96);let x=lerp(G.idea.x,m.x,e1),y=lerp(G.idea.y,m.y,e1);
  if(q2>0){x=Cm.l+22*Cm.u;y=Cm.b-lerp(72,67,Cm.m)*Cm.u}
  return{x,y};
}

/* ---------- sound: the app's xylophone set, cut from its bank (11 kHz mono; places are [start, length] in samples) ----------
   Only the water makes a sound. A browser stays silent until a first press or key, so that is when it begins.
   It stops by itself when nobody has touched the page for a while: the loop runs on, the sound does not. */
const SND={bloom:[0,4278],join:[4498,3126,7844,3084,11148,2991],think:[14359,3679,18258,3474,21952,3599],pinch:[25771,6167,32158,6167,38545,6167],land:[44932,3606,48758,3484,52462,3328],poke:[56010,2786]};
const SND_G=2.6,SND_V={bloom:1,join:.8,think:.55,pinch:.8,land:.5,poke:.7},SND_IDLE=45;
let sndWant=true,actx=null,abank=null,aload=false,acache={},ajit=0,lastAct=-1e9;
try{sndWant=localStorage.getItem("plop.hero.sound")!=="0"}catch(_){}
const sndLive=()=>sndWant&&!!actx&&actx.state==="running";
function sndLabel(){const on=sndLive();sndB.setAttribute("aria-pressed",String(on));sndB.setAttribute("aria-label",TX.snd[on?1:0]);sndB.title=TX.snd[on?1:0]}
function sndOpen(){ // call from a press or a key
  if(!sndWant||!SRC)return;
  try{if(!actx){const AC=window.AudioContext||window.webkitAudioContext;if(!AC)return;actx=new AC();actx.onstatechange=sndLabel}
    if(actx.state!=="running"){const p=actx.resume();p&&p.then&&p.then(sndLabel,()=>{})}
    if(!abank&&!aload){aload=true;fetch(new URL("wood.wav",SRC)).then(r=>r.ok?r.arrayBuffer():Promise.reject()).then(b=>new Promise((ok,no)=>{const p=actx.decodeAudioData(b,ok,no);p&&p.then&&p.then(ok,no)})).then(b=>{abank=b},()=>{aload=false})}
  }catch(_){}
  sndLabel();
}
function sfx(name,i){
  if(!abank||!sndLive()||document.hidden||!vis||manual||clock-lastAct>SND_IDLE)return;
  const sp=SND[name],k=(i||0)%(sp.length/2),key=name+k;let buf=acache[key];
  if(!buf){const r=abank.sampleRate/11025,st=Math.floor(sp[k*2]*r),n=Math.min(Math.floor(sp[k*2+1]*r),abank.length-st);if(n<2)return;
    const src=abank.getChannelData(0),fi=abank.sampleRate*.0003,fo=Math.min(abank.sampleRate*.025,n*.4);
    buf=acache[key]=actx.createBuffer(1,n,abank.sampleRate);const d=buf.getChannelData(0);for(let j=0;j<n;j++)d[j]=src[st+j]*Math.min(1,j/fi,(n-1-j)/fo)}
  let j;do{j=(Math.random()*2-1)*.0075}while(Math.abs(j-ajit)<.0025);ajit=j; // never twice the same: pitch within 0.75%, level within 1 dB (as the app does)
  const s=actx.createBufferSource(),g=actx.createGain();s.buffer=buf;s.playbackRate.value=1+j;g.gain.value=SND_G*SND_V[name]*Math.pow(10,(Math.random()*2-1)/20);
  s.connect(g);g.connect(actx.destination);s.start();
}

/* ---------- motion (values from the app) ---------- */
const bz=(a,b,c,d,u)=>{const v=1-u;return v*v*v*a+3*v*v*u*b+3*v*u*u*c+u*u*u*d};
const CTL={
  fall:(a,b)=>[{x:a.x,y:a.y+(b.y-a.y)*.3},{x:b.x,y:b.y-(b.y-a.y)*.3}],
  rise:(a,b)=>[{x:a.x-8,y:a.y-(a.y-b.y)*.45},{x:b.x,y:b.y+Math.min(70,(a.y-b.y)*.4)}],
  arc:(a,b)=>{const d=Math.hypot(b.x-a.x,b.y-a.y)||1,dx=(b.x-a.x)/d,dy=(b.y-a.y)/d,s=clamp(d/260,.5,1.6);return[{x:a.x+dx*60*s+26*s*dy,y:a.y+dy*60*s+40*s},{x:b.x+(dy>.5?-dx*40:52)*s,y:dy>.5?b.y-64*s:Math.max(a.y+50*s,b.y-48*s)}]},
  home:(a,b)=>{const mxx=(a.x+b.x)/2,myy=(a.y+b.y)/2,d=Math.hypot(b.x-a.x,b.y-a.y)||1,nx=-(b.y-a.y)/d,ny=(b.x-a.x)/d,h=d*.16*(nx*1+ny*0>0?1:-1);return[{x:lerp(a.x,mxx,.6)+nx*h,y:lerp(a.y,myy,.6)+ny*h},{x:lerp(b.x,mxx,.5)+nx*h*.6,y:lerp(b.y,myy,.5)+ny*h*.6}]},
  line:(a,b)=>[{x:a.x+(b.x-a.x)/3,y:a.y+(b.y-a.y)/3},{x:a.x+(b.x-a.x)*2/3,y:a.y+(b.y-a.y)*2/3}]
};
function fly(b,to,o){b.anchor=null;b.pa=null;b.path={e:0,dur:o.dur,p0:{x:b.x,y:b.y},to,ctl:CTL[o.ctl||"line"],ease:o.ease||easeIO,r0:o.r0??b.r,r1:o.r1,done:o.done}}
function stepBall(b,dt){
  const ox=b.x,oy=b.y;
  if(b.path){const p=b.path;p.e=Math.min(1,p.e+dt/p.dur);const u=p.ease(p.e),e=p.to(),c=p.ctl(p.p0,e);
    b.x=b.tx=bz(p.p0.x,c[0].x,c[1].x,e.x,u);b.y=b.ty=bz(p.p0.y,c[0].y,c[1].y,e.y,u);
    const r1=typeof p.r1==="function"?p.r1():p.r1??p.r0;b.r=b.tr=p.r0+(r1-p.r0)*sstep(p.e);b.vr=0;
    if(p.e>=1){b.vx=(b.x-ox)/dt*.15;b.vy=(b.y-oy)/dt*.15;b.path=null;p.done&&p.done()}
  }else{
    if(b.anchor){const a=b.anchor();if(b.pa){b.x+=(a.x-b.pa.x)*b.ff;b.y+=(a.y-b.pa.y)*b.ff}b.pa=a;b.tx=a.x+(b===main?leanX:0);b.ty=a.y+(b===main?leanY:0);if(a.r!=null&&!(b===main&&pnd))b.tr=a.r}
    b.vx+=(-b.k*(b.x-b.tx)-b.c*b.vx)*dt;b.vy+=(-b.k*(b.y-b.ty)-b.c*b.vy)*dt;b.x+=b.vx*dt;b.y+=b.vy*dt;
    b.vr+=(-b.kr*(b.r-b.tr)-b.cr*b.vr)*dt;b.r=Math.max(0,b.r+b.vr*dt);
  }
  b.vz+=(-b.k*(b.z-b.tz)-b.c*b.vz)*dt;b.z+=b.vz*dt;
  b.vw+=(-60*(b.w-b.tw)-9*b.vw)*dt;b.w=clamp(b.w+b.vw*dt,0,.3);
  // a moving drop leans into its travel; smoothed so a rough wheel never shows
  const ux=(b.x-ox)/dt,uy=(b.y-oy)/dt,sp=Math.hypot(ux,uy),st=Math.min(b.cap,sp/3200),f=Math.min(1,dt*22);
  b.sx+=((sp>1?ux/sp*st:0)-b.sx)*f;b.sy+=((sp>1?uy/sp*st:0)-b.sy)*f;
}
const scale=()=>clamp(main.r/66,.5,1.7);
function gulp(v,ux,uy){const s=scale();main.vr+=v*s;main.vx+=ux*v*.6*s;main.vy+=uy*v*.6*s;main.vw+=.1}

/* thinking: the drop opens into a ring of seven and gathers again (the app's ponder) */
const SS=[.33,.25,.3,.21,.31,.23,.27];
function ponder(hold,cb){
  const pool=["front","lean","top","wheel","gyro"].filter(v=>v!==rgLast);
  const p={t:0,e:0,min:.9,rg:pool[Math.floor(Math.random()*pool.length)],a0:Math.random()*6.283,sats:[],stop:false,done:false,decided:false,cb};rgLast=p.rg;
  for(let i=0;i<7;i++){const b=new Ball(main.x,main.y,0);b.w=.05;b.tw=.045;b.tr=0;b.ff=1;p.sats.push(add(b))}
  pnd=p;main.vw+=.08;main.vr+=14*scale();at(hold,()=>{p.decided=true});at(260,()=>sfx("think",nIdea));
}
function stepPonder(dt,R,fx,fy){const p=pnd;if(!p)return;p.t+=dt;
  if(!p.stop&&p.t>=p.min&&p.decided)p.stop=true;
  p.e=p.stop?Math.max(0,p.e-dt/.42):Math.min(1,p.e+dt/.55);
  const e=sstep(p.e),cx=main.x,cy=main.y,t=p.t,s=p.sats,grow=.3+.7*e,span=6.283*.84,og=p.rg;
  let tau=0,phi=0,spd=.85,kr=1,ks=1;
  if(og==="lean"){tau=.66;phi=-.4}
  else if(og==="top"){tau=1.04+.07*Math.sin(t*1.3);phi=-.16+.15*Math.sin(t*.9);spd=1.55;kr=1.12;ks=.86}
  else if(og==="wheel"){tau=1.1;phi=1.571+.22;spd=1.35;kr=1.06;ks=.86}
  else if(og==="gyro"){tau=.78+.42*Math.sin(t*.8);phi=p.a0+t*.5;spd=1.15;ks=.92}
  const th=p.a0+t*spd,ct=Math.cos(tau)*(og==="front"?.94:1),st=Math.sin(tau),cf=Math.cos(phi),sf=Math.sin(phi),dep=440*R/66;
  for(let i=0;i<s.length;i++){const b=s[i];b.x+=fx;b.y+=fy; // scroll carries the ring with the drop
    const a=th+i*span/(s.length-1)+.14*Math.sin(t*1.6+i*2.1)*e;
    const rho=R*kr*(.8+.07*Math.sin(t*1.1+i*1.3))*e,u=Math.cos(a)*rho,v=Math.sin(a)*rho,y1=v*ct;
    const x=u*cf-y1*sf,y=u*sf+y1*cf,z=v*st,f=1+z/dep;
    b.tx=cx+x*f;b.ty=cy+y*f;b.tr=R*SS[i]*ks*grow*f;b.tz=z}
  main.tr=R*Math.max(0,1-1.05*e);
  if(p.stop&&p.e<=0&&!p.done){p.done=true;for(const b of s){b.tx=cx;b.ty=cy;b.tr=0;b.tz=0}
    main.tr=R;const ep=epoch;at(240,()=>{if(ep===epoch)s.forEach(drop)});pnd=null;main.vw+=.12;main.vr+=20*scale();p.cb&&p.cb()}
}

/* ---------- the loop: a line arrives, falls in, is thought over, split, done, and comes home ---------- */
let tasks=[];
function setPhase(n){phase=n;pts.forEach((e,i)=>e.classList.toggle("on",i===n-1))}
function typeIdea(t){
  ideaEl.className="plh-idea";ideaIn.textContent="";let i=0;
  for(const w of t.split(" ")){const g=el("i");for(const ch of w){const s=el("span");s.textContent=ch;s.style.setProperty("--i",i++);g.appendChild(s)}ideaIn.appendChild(g);ideaIn.appendChild(document.createTextNode(" "));i++}
  void ideaEl.offsetWidth;ideaEl.classList.add("in");
  const n=t.length,step=Math.min(34,820/n);
  cmpP.forEach(p=>{p.className="has";p.textContent=""});
  for(let k=1;k<=n;k++)at(k*step,()=>cmpP.forEach(p=>{p.textContent=t.slice(0,k)}));
  return n*step;
}
function cycle(){
  const idea=TX.ideas[nIdea++%TX.ideas.length];
  setPhase(1);
  const typed=typeIdea(idea.t);
  at(typed+620,()=>send(idea));
}
function send(idea){
  ideaEl.classList.add("go");cmpP.forEach(p=>p.classList.add("out"));
  at(200,()=>cmpP.forEach(p=>{p.className="";p.textContent=TX.ph}));
  const fromTop=q1<.5,s=ideaSeat(),b=add(new Ball(s.x,s.y,1));b.crisp=.5;b.ff=1;b.anchor=ideaSeat;b.tr=(fromTop?9.5:6)*clamp(scale(),.6,1.2);b.kr=220;b.cr=20;
  at(fromTop?230:200,()=>{
    const hit=()=>fromTop?{x:main.x,y:main.y-main.r*.5}:{x:main.x,y:main.y+main.r*.55},e=hit(),d=Math.hypot(e.x-b.x,e.y-b.y);
    b.cap=.3;fly(b,hit,{dur:fromTop?.2+d/900:.42+d/1500,r0:b.r,r1:b.tr*.9,ctl:fromTop?"fall":"rise",ease:fromTop?u=>u*u:easeIO,done:()=>{
      drop(b);gulp(fromTop?64:50,0,fromTop?1:-1);sfx("join",nIdea);ponder(1250,()=>decide(idea))}});
  });
}
function decide(idea){
  setPhase(2);nTask=idea.p.length;placeTk();
  tasks=idea.p.map((p,i)=>({i,name:p[0],ai:p[1],ball:null,els:[tks[i],wRows[i],pRows[i]]}));
  [tks,wRows,pRows].forEach(set=>set.forEach((e,i)=>{e.classList.remove("on","done");const t=tasks[i];if(!t)return;
    e.querySelector("b").textContent=t.name;e.querySelector("small span").textContent=TX.ai[t.ai];e.querySelector("small i").style.background=AIC[t.ai]}));
  tasks.forEach((t,i)=>at(140+i*420,()=>detach(t)));
}
function detach(t){
  const seat=()=>slotSeat(t.i),d=seat(),ang=Math.atan2(d.y-main.y,d.x-main.x),dx=Math.cos(ang),dy=Math.sin(ang),s=scale();
  const r0=clamp(main.r*.36,6,40),c=add(new Ball(main.x+dx*main.r*.45,main.y+dy*main.r*.45,r0*.7));c.crisp=.4;c.ff=1;
  const dist=Math.hypot(d.x-c.x,d.y-c.y);t.ball=c;
  fly(c,seat,{dur:Math.min(1.25,.72+dist/900),ease:easeOut,ctl:"arc",r0,r1:()=>seat().r,done:()=>land(t,seat)});
  main.vx-=dx*40*s;main.vy-=dy*50*s;main.vw+=.12;main.vr-=18*s;sfx("pinch",t.i);
}
function land(t,seat){
  const c=t.ball;c.vr+=60*clamp(scale(),.5,1.2);c.vw+=.25;c.anchor=seat;c.k=260;c.c=22;c.tw=.05;
  t.els.forEach(e=>e.classList.add("on"));sfx("land",t.i);
  if(t.i===tasks.length-1)tasks.forEach((k,j)=>at(1900+j*780,()=>finish(k)));
}
function finish(t){
  const c=t.ball;if(!c)return;t.ball=null;setPhase(3);
  t.els.forEach(e=>e.classList.add("done"));
  const hit=()=>{const a=Math.atan2(c.y-main.y,c.x-main.x);return{x:main.x+Math.cos(a)*main.r*.5,y:main.y+Math.sin(a)*main.r*.5}},e=hit(),d=Math.hypot(e.x-c.x,e.y-c.y);
  fly(c,hit,{dur:.46+d/1300,ctl:"home",ease:easeSuck,r0:c.r,r1:c.r*.8,done:()=>{
    const a=Math.atan2(main.y-c.y,main.x-c.x);drop(c);gulp(30,Math.cos(a),Math.sin(a));sfx("join",t.i+1);
    if(t.i===tasks.length-1){at(1500,()=>{tasks.forEach(k=>k.els.forEach(el2=>el2.classList.remove("on")));ideaEl.className="plh-idea"});at(2100,cycle)}}});
}
function restart(){ // new language: drop what is in flight and begin again
  epoch++;timers=[];pnd=null;balls.length=1;tasks=[];setPhase(0);
  [tks,wRows,pRows].forEach(s=>s.forEach(e=>e.classList.remove("on","done")));ideaEl.className="plh-idea";ideaIn.textContent="";
  cmpP.forEach(p=>{p.className=""});words();layout();
  if(!started){started=true;seed=null;rise=null;root.classList.remove("pre");main.anchor=mainSeat;main.pa=null;main.k=170;main.c=19;main.kr=150;main.cr=17} // the language changed during the opening
  main.tr=mainSeat().r;at(500,cycle);
}

/* ---------- drawing: the app's drop shader (one body of water, one shadow) ---------- */
const FS=`precision highp float;
uniform vec2 uRes;uniform float uDpr,uT,uK,uDark;uniform vec3 uPaper;uniform int uN;
uniform vec4 uB[16];uniform vec4 uV[16];uniform float uS[16];uniform float uC[16];
float ss(float a,float b,float x){float t=clamp((x-a)/(b-a),0.,1.);return t*t*(3.-2.*t);}
float smin(float a,float b,float k){float h=clamp(.5+.5*(b-a)/k,0.,1.);return mix(b,a,h)-k*h*(1.-h);}
float map(vec3 q){
  float d=1e4;
  for(int i=0;i<16;i++){
    if(i>=uN)break;
    vec4 b=uB[i];if(b.w<=0.)continue;
    vec4 vv=uV[i];
    vec3 c=q-vec3(b.xy,vv.w);
    float reach=b.w*2.+uK*1.5+2.;
    if(abs(c.x)>reach||abs(c.y)>reach)continue;
    float rad=b.w,ib=1./b.w,sp=length(vv.xy);
    if(sp>.001){vec2 dir=vv.xy/sp;float s=1.+min(sp,.7);float al=dot(c.xy,dir);vec2 pe=c.xy-dir*al;float qs=sqrt(s);c.xy=dir*(al/s)+pe*qs;c.z*=qs;}
    float fi=uS[i];
    float w=sin(c.x*2.4*ib+uT*2.3+fi*1.7)*sin(c.y*2.7*ib-uT*1.7+fi)*cos(c.z*2.1*ib+uT*1.3);
    w+=.3*sin(c.y*4.6*ib+uT*3.3+fi*2.)*sin(c.x*4.1*ib-uT*2.6);
    d=smin(d,length(c)-rad*(1.+vv.z*w),uK*uC[i]);
  }
  return d;
}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uRes.y-gl_FragCoord.y)/uDpr;
  float dark=uDark;vec3 paper=uPaper;
  float near=0.,sh=0.,ca=0.,d2=1e4,zr=0.,U1=1e4,U2=1e4,wS=0.,wR=0.,wA=0.,wB=0.;
  for(int i=0;i<16;i++){
    if(i>=uN)break;
    vec4 b=uB[i];if(b.w<=0.)continue;
    vec4 vv=uV[i];float sp=length(vv.xy);vec2 c0=p-b.xy;
    float far=b.w*(2.05+1.5*min(sp,.7))+14.;
    if(abs(c0.x)>far||abs(c0.y)>far)continue;
    vec2 dir=vec2(1.,0.);float s=1.;
    if(sp>.001){dir=vv.xy/sp;s=1.+min(sp,.7);}
    float qs=sqrt(s),al=dot(c0,dir);
    float l=length(dir*(al/s)+(c0-dir*al)*qs);
    if(l<b.w*(1.+1.35*vv.z+.02)+13.+7.*dark){near=1.;zr=max(zr,b.w*1.3+abs(vv.w)+24.);}
    d2=smin(d2,l-b.w,uK*uC[i]);
    float big=ss(4.,30.,b.w)*b.z;
    vec2 o=vec2(.24,.46)*b.w,co=c0-o;
    float ao=dot(co,dir),lo=length(dir*(ao/s)+(co-dir*ao)*qs);
    float kk=uK*uC[i],s1=lo-b.w,ww=exp(-.15*clamp(s1,-40.,140.));
    U1=smin(U1,s1,kk);wS+=ww;wR+=ww*b.w;wA+=ww*(.35*b.z+.65*big)*.75;wB+=ww*big;
    vec2 ct=c0-vec2(.06,.18)*b.w;float at2=dot(ct,dir);
    U2=smin(U2,length(dir*(at2/s)+(ct-dir*at2)*qs)-b.w,kk);
    vec2 cc=c0-o*1.5;float ac=dot(cc,dir);
    ca=max(ca,ss(b.w*.55,0.,length(dir*(ac/s)+(cc-dir*ac)*qs))*big);
  }
  if(wS>0.){float Re=wR/wS;sh=ss(.45*Re,-.75*Re,U1)*wA/wS+ss(.30*Re,-.05*Re,U2)*(.10/.17)*wB/wS;}
  sh=min(sh,1.);ca=min(ca,1.);
  float halo=near>.5?0.:dark*ss(7.,0.,d2)*step(0.,d2)*.13;
  float sa=mix(.17*sh-.16*ca*sh,.03*sh+.14*ca+halo,dark);
  vec4 col=vec4(vec3(dark)*sa,sa);
  if(near>.5){
    float tt=0.,dm=1e4,pd=1e4,lm=1e4,te=2.*zr;bool hit=false,up=false;
    vec3 q=vec3(p,-zr),qm=q;
    for(int i=0;i<48;i++){
      q=vec3(p,-zr+tt);float d=map(q);
      if(d<dm){dm=d;qm=q;}
      if(d<.35){hit=true;break;}
      if(d>pd&&!up)lm=min(lm,pd);
      up=d>pd;pd=d;tt+=d*.72;
      if(tt>te)break;
    }
    float a=hit?1.:clamp(1.-dm/1.3,0.,1.);
    if(dark>.5&&!hit){float h2=ss(7.,0.,dm)*.13;col=vec4(col.rgb+h2,min(1.,col.a+h2));}
    if(a>0.){
      if(!hit)q=qm;
      vec2 e=vec2(.9,-.9);
      vec3 n=normalize(e.xyy*map(q+e.xyy)+e.yyx*map(q+e.yyx)+e.yxy*map(q+e.yxy)+e.xxx*map(q+e.xxx));
      float nz=clamp(-n.z,0.,1.);float rim=pow(1.-nz,2.2);
      vec2 L=normalize(vec2(-.55,-.83));float lf=dot(n.xy,L);
      vec3 rf=paper;
      vec3 cl=rf*(1.-rim*(.20+.42*ss(-.4,1.,lf)));
      cl*=1.-.07*ss(0.,.9,lf)*(1.-rim);
      cl+=.16*rim*ss(.1,1.,-lf);
      vec3 cd=rf+rim*(.30+.55*ss(-.3,1.,lf))+.22*rim*ss(.2,1.,-lf)+.05+.12*ss(-.1,1.,n.y)*(1.-rim*.6)*nz+.06*ss(.3,1.,-lf)*nz;
      vec3 c=mix(cl,cd,dark);
      vec3 rv=reflect(vec3(0.,0.,1.),n);float upv=-rv.y;
      float env=upv>0.?mix(mix(.78,.22,dark),mix(1.,.92,dark),upv):mix(mix(.78,.22,dark),mix(.42,.05,dark),-upv);
      float F=.02+.98*pow(1.-nz,4.5);
      c=mix(c,vec3(env)*mix(paper,vec3(1.),dark),F*mix(.35,.5,dark));
      c*=exp(-vec3(.048)*nz*mix(.65,.35,dark));
      if(hit&&lm<1.4){float ed=clamp(1.-lm/1.4,0.,1.);c=mix(c,mix(c*.74,c+.34,dark),ed*.85);}
      vec2 rg=rv.xy;
      float box=ss(.21,.12,abs(rg.x+.50))*ss(.27,.16,abs(rg.y+.64));
      float dt2=ss(.10,.03,length(rg-vec2(.56,.62)));
      float gl2=ss(.5,0.,length(rg-vec2(-.5,-.64)));
      c=mix(c,mix(c*.9,c+.06,dark),gl2*.6*(1.-box));
      c=mix(c,vec3(1.),box*.95+dt2*.5);
      c=clamp(c,0.,1.);
      float dv=length(c-paper);
      float op=clamp(dv*5.+.10,0.,1.);
      col=mix(col,vec4(c*op,op),a);
    }
  }
  gl_FragColor=col;
}`;
let gl=null,U={},paper=[.953,.953,.945],dark=0;
const fB=new Float32Array(64),fV=new Float32Array(64),fS=new Float32Array(16),fC=new Float32Array(16);
function initGL(){
  try{gl=cv.getContext("webgl",{premultipliedAlpha:true,alpha:true,antialias:false,powerPreference:"high-performance"})}catch(_){gl=null}
  if(!gl)return false;
  const sh=(t,src)=>{const s=gl.createShader(t);gl.shaderSource(s,src);gl.compileShader(s);return gl.getShaderParameter(s,gl.COMPILE_STATUS)?s:(console.error(gl.getShaderInfoLog(s)),null)};
  const vs=sh(gl.VERTEX_SHADER,"attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}"),fs=sh(gl.FRAGMENT_SHADER,FS);if(!vs||!fs){gl=null;return false}
  const pr=gl.createProgram();gl.attachShader(pr,vs);gl.attachShader(pr,fs);gl.linkProgram(pr);
  if(!gl.getProgramParameter(pr,gl.LINK_STATUS)){console.error(gl.getProgramInfoLog(pr));gl=null;return false}
  gl.useProgram(pr);
  gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([-1,-1,1,-1,-1,1,1,1]),gl.STATIC_DRAW);
  const a=gl.getAttribLocation(pr,"a");gl.enableVertexAttribArray(a);gl.vertexAttribPointer(a,2,gl.FLOAT,false,0,0);
  for(const n of["uRes","uDpr","uT","uK","uDark","uPaper","uN","uB","uV","uS","uC"])U[n]=gl.getUniformLocation(pr,n);
  gl.clearColor(0,0,0,0);
  return true;
}
function readTheme(){const m=getComputedStyle(win).backgroundColor.match(/[\d.]+/g);if(m&&m.length>=3){const s=/color\(/.test(getComputedStyle(win).backgroundColor)?1:255;paper=[m[0]/s,m[1]/s,m[2]/s]}dark=(paper[0]+paper[1]+paper[2])/3<.5?1:0}
function resizeGL(){
  const W=stick.clientWidth,H=stick.clientHeight;DPR=Math.min(dprCap,window.devicePixelRatio||1);if(W*H*DPR*DPR>7e6)DPR=Math.min(DPR,1.5);
  const w=Math.round(W*DPR),h=Math.round(H*DPR);if(cv.width!==w||cv.height!==h){cv.width=w;cv.height=h;cv.style.width=W+"px";cv.style.height=H+"px"}
}
function draw(){
  if(!gl)return;
  let n=0,x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;
  for(const b of balls){if(n>=16)break;if(b.r<.3)continue;
    fB[n*4]=b.x;fB[n*4+1]=b.y;fB[n*4+2]=b.sh;fB[n*4+3]=b.r;fV[n*4]=b.sx;fV[n*4+1]=b.sy;fV[n*4+2]=b.w;fV[n*4+3]=b.z;fS[n]=b.seed;fC[n]=b.crisp;n++;
    const m=b.r*2.6+34;x0=Math.min(x0,b.x-m);y0=Math.min(y0,b.y-m);x1=Math.max(x1,b.x+m);y1=Math.max(y1,b.y+m)}
  gl.disable(gl.SCISSOR_TEST);gl.viewport(0,0,cv.width,cv.height);gl.clear(gl.COLOR_BUFFER_BIT);
  if(!n)return;
  // only the patch of screen that holds water is shaded
  const H=cv.height/DPR,sx=Math.max(0,Math.floor(x0*DPR)),sy=Math.max(0,Math.floor((H-y1)*DPR)),ex=Math.min(cv.width,Math.ceil(x1*DPR)),ey=Math.min(cv.height,Math.ceil((H-y0)*DPR));
  if(ex<=sx||ey<=sy)return;
  gl.enable(gl.SCISSOR_TEST);gl.scissor(sx,sy,ex-sx,ey-sy);
  gl.uniform2f(U.uRes,cv.width,cv.height);gl.uniform1f(U.uDpr,DPR);gl.uniform1f(U.uT,clock);gl.uniform1f(U.uK,K);gl.uniform1f(U.uDark,dark);
  gl.uniform3f(U.uPaper,paper[0],paper[1],paper[2]);gl.uniform1i(U.uN,n);gl.uniform4fv(U.uB,fB);gl.uniform4fv(U.uV,fV);gl.uniform1fv(U.uS,fS);gl.uniform1fv(U.uC,fC);
  gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
}

/* ---------- page -> styles (transform and opacity only) ---------- */
const memo=new Map();
function css(e,k,v){let m=memo.get(e);if(!m)memo.set(e,m={});if(m[k]!==v){m[k]=v;if(k[0]==="-")e.style.setProperty(k,v);else e.style[k]=v}}
function applyDOM(){
  const a2=q2>0,px=v=>v.toFixed(2)+"px";
  css(win,"transform",`translate3d(${px(Wt.x)},${px(Wt.y)},0) scale(${Wt.k.toFixed(4)})`);
  css(shell,"transform",`translate3d(${px(Sh.x)},${px(Sh.y)},0) scale(${Sh.k.toFixed(4)})`);
  css(shell,"width",px(Sh.w));css(shell,"height",px(Sh.h));css(shell,"borderRadius",px(Sh.r));css(shell,"background",Sh.b>0?"var(--bz)":"var(--pp)");
  const m=Sh.m,L=(a,b)=>px(lerp(a*G.s1,b*G.sp,m)),A=(a,b)=>lerp(a,b,m).toFixed(3);
  css(shell,"boxShadow",`inset 0 0 0 1px rgba(255,255,255,${A(0,.08)}),0 ${L(50,60)} ${L(100,120)} ${L(-40,-50)} rgba(0,0,0,${A(.3,.5)}),0 ${L(14,22)} ${L(34,44)} ${L(-14,-22)} rgba(0,0,0,${A(.14,.22)})`);
  const ri=px(Math.max(0,Sh.r-Sh.b));
  css(scr,"left",px(Sh.b));css(scr,"top",px(Sh.b));css(scr,"width",px(Sh.w-2*Sh.b));css(scr,"height",px(Sh.h-2*Sh.b));css(scr,"borderRadius",ri);
  // the window's insides are cut by the same walls, and are gone before the phone's fade in
  const wOn=q2<.86;css(win,"visibility",wOn?"visible":"hidden");css(win,"overflow",a2?"visible":"hidden");
  if(a2&&wOn){const Ww=WD.W*G.s1,Wh=WD.H*G.s1;css(win,"clipPath",`inset(${px(Sh.y+Sh.b-Wt.y)} ${px(Wt.x+Ww-Sh.x-Sh.w+Sh.b)} ${px(Wt.y+Wh-Sh.y-Sh.h+Sh.b)} ${px(Sh.x+Sh.b-Wt.x)} round ${ri})`)}
  else css(win,"clipPath","none");
  css(wSide,"transform",`translate3d(${px(-WD.S*G.s1*smoother(seg(q2,0,.3)))},0,0)`);css(wSide,"visibility",q2<.3?"visible":"hidden");
  if(a2&&wOn){const s1=G.s1,sx=G.w1.x+WD.S*s1;css(wCmp,"left",px(Cm.l-sx));css(wCmp,"right",px(sx+(WD.W-WD.S-WD.C)*s1-Cm.r));css(wCmp,"bottom",px(G.w1.y+WD.H*s1-Cm.b));css(wCmp,"--u",Cm.u.toFixed(4)+"px");css(wCmp,"borderRadius",px(lerp(28,30,Cm.m)*Cm.u))}
  else if(!a2)["left","right","bottom","--u","borderRadius"].forEach(k=>css(wCmp,k,""));
  css(pCmp,"visibility",wOn?"hidden":"visible");
  css(wCol,"opacity",(1-seg(q2,0,.2)).toFixed(3));
  const pOn=q2>.5;css(phone,"visibility",pOn?"visible":"hidden");
  if(pOn){css(phone,"transform",`translate3d(${px(Ph.x)},${px(Ph.y)},0)`);css(phone,"opacity",seg(q2,.56,.84).toFixed(3))}
  const ho=1-seg(q1,0,.24);css(head,"opacity",ho.toFixed(3));css(head,"transform",`translate3d(0,${(-seg(q1,0,.3)*46).toFixed(1)}px,0)`);css(head,"visibility",ho<=0?"hidden":"visible");
  css(heroL,"opacity",((1-seg(q1,.02,.3))*sstep(introA)).toFixed(3));
  // the words come up out of the drop's swelling: same moment, same overshoot, the buttons a breath behind
  const hc=head.children;for(let i=0;i<hc.length;i++){const v=rise?(i?rise.b:rise.a):1;
    if(rise){css(hc[i],"opacity",sstep(seg(v,.05,.82)).toFixed(3));css(hc[i],"transform",`translate3d(0,${((1-v)*(i?24:34)).toFixed(2)}px,0) scale(${(.95+.05*v).toFixed(4)})`)}
    else{css(hc[i],"opacity","");css(hc[i],"transform","")}}
  css(wIn,"opacity",seg(q1,.55,.9).toFixed(3));
  const cm=seg(q1,.74,1)*(1-seg(q2,0,.26)),cp=seg(q2,.56,.9);
  css(capM,"opacity",cm.toFixed(3));css(capM,"transform",`translate3d(0,${((1-seg(q1,.74,1))*16-seg(q2,0,.26)*12).toFixed(1)}px,0)`);
  css(capP,"opacity",cp.toFixed(3));css(capP,"transform",`translate3d(0,${((1-cp)*16).toFixed(1)}px,0)`);
  css(pRowsEl,"opacity",seg(q2,.62,.92).toFixed(3));
}

/* ---------- one frame ---------- */
let last=0,fr=0,vis=true,slow=0,raf=0;
function readScroll(){Pgoal=clamp((window.scrollY-rootTop)/scrollLen,0,1)}
let manual=!!window.__plhManual;
function frame(ts){
  raf=requestAnimationFrame(frame);
  if(manual||!vis||document.hidden){last=ts;return}
  const real=Math.min(.05,(ts-last)/1000||0);last=ts;advance(real);
}
function advance(real){
  if((fr++&63)===0){readTheme();const r=root.getBoundingClientRect();rootTop=r.top+window.scrollY}
  if(real>.024)slow++;else if(slow>0)slow-=.25; // a display that cannot keep up gets a lighter canvas, never a stutter
  if(slow>24&&dprCap>1){dprCap=dprCap>1.5?1.5:1;slow=0;resizeGL()}
  readScroll();if(started&&introA<1)introA=Math.min(1,introA+real/.9);
  const sub=Math.max(1,Math.ceil(real/.006)),dt=real/sub;
  for(let k=0;k<sub;k++){
    clock+=dt;
    if(timers.length){const due=timers.filter(t=>t.t<=clock);if(due.length){timers=timers.filter(t=>t.t>clock);due.sort((a,b)=>a.t-b.t).forEach(t=>{if(t.ep===epoch)t.fn()})}}
    Pv+=(-256*(P-Pgoal)-32*Pv)*dt;P+=Pv*dt; // the page's scroll, eased so wheel steps never show
    phNudgeV+=(-190*phNudge-15*phNudgeV)*dt;phNudge+=phNudgeV*dt;
    pose();
    const tl=mIn&&q1<.2&&!narrow?1:0;leanX+=(clamp((mx-main.x)*.035,-12,12)*tl-leanX)*Math.min(1,dt*5);leanY+=(clamp((my-main.y)*.035,-9,9)*tl-leanY)*Math.min(1,dt*5);
    const bx=main.x,by=main.y,seat=mainSeat();
    if(seed){seed.t+=dt;const k=clamp(G.R0/66,1,1.7);main.x=main.tx=seat.x;main.y=main.ty=seat.y-4*k;main.vx=main.vy=main.vr=0;main.r=main.tr=(5.5*easeOut(Math.min(1,seed.t/.1))+Math.min(seed.t,.7)*2.6)*k}
    stepBall(main,dt);
    if(rise){const g=started?main.r/seat.r:0;rise.a+=(g-rise.a)*Math.min(1,dt/.07);rise.b+=(rise.a-rise.b)*Math.min(1,dt/.13)}
    stepPonder(dt,seat.r,main.pa&&!main.path?(main.x-bx-main.vx*dt):0,main.pa&&!main.path?(main.y-by-main.vy*dt):0);
    for(let i=1;i<balls.length;i++)stepBall(balls[i],dt);
    // arriving: the phone dips a little under the drop, and the drop settles with a wobble
    if(started){if(landed<1&&de>.93){landed=1;main.vr+=34*scale();main.vw+=.14;phNudgeV+=70}else if(landed>0&&de<.6)landed=0}
  }
  const kt=clamp((pnd?mainSeat().r:main.r)*.24,6,22);K+=(kt-K)*Math.min(1,real*8);
  applyDOM();draw();
}

/* ---------- start ---------- */
function begin(){
  words();
  const ok=initGL(),still=REDUCE||!ok;
  if(still){root.classList.add("still");if(!gl)root.classList.add("nogl")}
  layout();readTheme();readScroll();P=Pgoal;pose();
  const s=mainSeat();main=add(new Ball(s.x,s.y,s.r));main.cap=.1;main.ff=.8;main.anchor=mainSeat;main.pa=mainSeat();main.w=.035;
  if(still){ // one quiet picture: the drop, the line already split
    const idea=TX.ideas[0];nTask=idea.p.length;placeTk();setPhase(2);
    idea.p.forEach((p,i)=>{const e=tks[i];e.classList.add("on");e.querySelector("b").textContent=p[0];e.querySelector("small span").textContent=TX.ai[p[1]];e.querySelector("small i").style.background=AIC[p[1]];const q=slotSeat(i);add(new Ball(q.x,q.y,q.r))});
    fb.style.cssText=`left:${s.x-s.r}px;top:${s.y-s.r}px;width:${s.r*2}px;height:${s.r*2}px`;
    win.style.display=phone.style.display="none";draw();
    addEventListener("resize",()=>{layout();pose();const m=mainSeat();main.x=m.x;main.y=m.y;main.r=m.r;balls.slice(1).forEach((b,i)=>{const q=slotSeat(i);b.x=q.x;b.y=q.y});draw()});
    return;
  }
  if(Pgoal<.03){ // the opening is the app's own: a bead forms just above the seat, gathers, then wells up to size (spec 8-3); the words rise with that swelling
    root.classList.add("pre");main.anchor=null;main.pa=null;main.r=main.tr=0;rise={a:0,b:0};
    at(100,()=>{seed={t:0}}); // the app waits 0.25 s between the two on launch; a page that has just loaded should not, so this is nearer its drawer timing
    at(290,()=>{const k=G.R0/66;seed=null;main.anchor=mainSeat;main.pa=null;main.kr=115;main.cr=13;main.vr=70*k;main.vy=46*k;main.vw+=.16;root.classList.remove("pre");started=true;sfx("bloom");
      at(900,()=>{main.kr=150;main.cr=17});at(1000,()=>{rise=null;cycle()})});
  }else{started=true;at(300,cycle)}
  let rt=0;addEventListener("resize",()=>{cancelAnimationFrame(rt);rt=requestAnimationFrame(()=>{layout();main.pa=null})});
  stick.addEventListener("pointermove",e=>{const r=stick.getBoundingClientRect();mx=e.clientX-r.left;my=e.clientY-r.top;mIn=e.pointerType==="mouse"},{passive:true});
  stick.addEventListener("pointerleave",()=>{mIn=false},{passive:true});
  stick.addEventListener("pointerdown",e=>{const r=stick.getBoundingClientRect(),x=e.clientX-r.left,y=e.clientY-r.top;if(Math.hypot(x-main.x,y-main.y)<main.r+8&&!pnd){main.vr-=46*scale();main.vw+=.22;sfx("poke")}},{passive:true});
  const touch=()=>{lastAct=clock};["scroll","pointermove","pointerdown","keydown","wheel","touchmove"].forEach(n=>addEventListener(n,touch,{passive:true}));
  ["pointerup","keydown","click"].forEach(n=>addEventListener(n,()=>{if(!sndLive())sndOpen()},{passive:true,capture:true}));
  sndB.addEventListener("click",e=>{e.stopPropagation();const on=sndLive();sndWant=!on;try{localStorage.setItem("plop.hero.sound",sndWant?"1":"0")}catch(_){}
    if(sndWant){sndOpen();lastAct=clock;setTimeout(()=>sfx("poke"),abank?0:400)}else if(actx)actx.suspend();sndLabel()});
  try{new IntersectionObserver(e=>{vis=e[e.length-1].isIntersecting}).observe(root)}catch(_){}
  new MutationObserver(()=>{const l=(document.documentElement.lang||"en").toLowerCase().startsWith("ko")?"ko":"en";if(l!==LANG){LANG=l;restart()}}).observe(document.documentElement,{attributes:true,attributeFilter:["lang"]});
  if(document.fonts&&document.fonts.ready)document.fonts.ready.then(()=>{layout();main.pa=null});
  applyDOM();raf=requestAnimationFrame(frame);
}
window.plopHero={get state(){return{P,q1,q2,de,clock,phase,balls:balls.length,r:main?main.r:0,y:main?main.y:0}},manual(v){manual=!!v},tick(ms){let t=ms/1000;while(t>1e-6){const d=Math.min(t,1/120);advance(d);t-=d}}};
begin();
})();
