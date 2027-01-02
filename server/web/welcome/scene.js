/* 처음 만나는 창의 그림. 무엇을 하는지, 지금 무엇을 누르면 되는지를 작은 창 하나의 움직임으로 보인다.
   움직임은 scene.css 에 있고, 움직임을 줄인 기기에서는 한 장면에 멈춰 있다. t 는 welcome.js 의 두 말 고르기 */
const scene=(()=>{
const bar=(x,y,w,h=7,c='l')=>`<rect class="${c}" x="${x}" y="${y}" width="${w}" height="${h}" rx="${h/2}"/>`;
const logo=(x,y,z)=>`<use href="#ap" x="${x}" y="${y}" width="${z}" height="${z}"/>`;
const hand=c=>`<path class="hand ${c}" d="M0 0V15L3.900 11.500 6.400 17.200 8.900 16.100 6.400 10.600H11.600z"/>`;
const pill=(x,y,w,say,c)=>`<g class="${c}"><rect class="ink" x="${x}" y="${y}" width="${w}" height="26" rx="13"/><text class="on" x="${x+w/2}" y="${y+17.5}" text-anchor="middle">${say}</text></g>`;
const tick=(x,y,c)=>`<path class="tick ${c}" d="m${x} ${y} 4.500 4.500 9-9.500"/>`;
const seal=(x,y,c)=>`<g class="${c}"><circle class="ink" cx="${x}" cy="${y}" r="9"/><path class="arrow" d="m${x-4} ${y+.5} 3 3 5.500-6"/></g>`;
/* plop 이 맡은 일 한 장: 제목, 하는 중이면 도는 고리에서 끝난 표시로, 세 걸음. says 는 걸음마다의 이름 */
const job=(x,y,w,title,says)=>{const one=(w-12)/3,at=i=>x+i*(one+6);
 return`<text class="bold" x="${x}" y="${y+13}">${title}</text><circle class="ring" cx="${x+w-9}" cy="${y+8}" r="7"/>${seal(x+w-9,y+8,'done')}
 ${[0,1,2].map(i=>`${bar(at(i),y+28,one,4)}${bar(at(i),y+28,one,4,`strong g${i+3}`)}<text class="dim small" x="${at(i)}" y="${y+52}">${says[i]}</text>`).join('')}`};
const edge=H=>`<rect class="edge" x=".5" y=".5" width="399" height="${H-1}" rx="13.500"/>`;
const svg=(H,inside)=>`<svg class="scene" viewBox="0 0 400 ${H}" aria-hidden="true">${inside}</svg>`;
/* 바닥 위에 놓은 그림. 아래의 고르는 줄과 섞여 보이지 않는다 */
const desk=(H,inside)=>svg(H,`<rect class="floor" width="400" height="${H}" rx="14"/>${inside}${edge(H)}`);

/* Chrome. do 하는 일 셋, add 스토어에서 누를 것 둘, drop 폴더로 까는 걸음 */
function chrome(kind,t){
 const H=kind==='drop'?150:kind==='do'?250:226,gap=51;
 const tab=(x,on,mine)=>`${on?`<path class="paper" d="M${x-6} 32q6 0 6-6v-9q0-8 8-8h88q8 0 8 8v9q0 6 6 6z"/>`:''}${mine?logo(x+10,14,12):`<circle class="l" cx="${x+16}" cy="20" r="5"/>`}${bar(x+28,17,48,6)}`;
 const tools=mine=>`${bar(16,39,mine?336:368,18,'fill')}${mine?logo(364,39,18):''}<path class="rule" d="M0 64.500H400"/>`;
 const frame=inside=>svg(H,`<defs><clipPath id="win"><rect x="1" y="1" width="398" height="${H-2}" rx="13"/></clipPath></defs><g clip-path="url(#win)"><rect class="paper" width="400" height="${H}"/><rect class="floor" width="400" height="32"/>${[16,28,40].map(x=>`<circle class="l" cx="${x}" cy="16" r="3.500"/>`).join('')}${inside}</g>${edge(H)}`);
 if(kind==='add'){
  const store=`<g class="a1">${tools()}${logo(28,88,48)}${bar(92,94,110,11)}${bar(92,116,70)}${pill(268,94,108,t('Chrome에 추가','Add to Chrome'),'p1')}<path class="rule" d="M24 156.500H376"/>${bar(24,174,300)}${bar(24,194,220)}</g>`;
  const agree=`<g class="a2"><rect class="floor" y="32" width="400" height="${H}"/><rect class="paper edge" x="100.500" y="54.500" width="199" height="146" rx="16"/>${logo(185,72,30)}${bar(140,116,120,9)}${bar(152,134,96)}${pill(...t([146,158,108],[132,158,136]),t('동의하고 연결','Agree and connect'),'p2')}</g>`;
  return frame(tab(62,1)+store+agree+hand('h2'))
 }
 if(kind==='drop')return frame(`${tab(62,1)}<text x="24" y="58">${t('확장 프로그램','Extensions')}</text><text class="dim" x="336" y="58" text-anchor="end">${t('개발자 모드','Developer mode')}</text><rect class="off" x="346" y="44" width="32" height="19" rx="9.500"/><rect class="ink sw1" x="346" y="44" width="32" height="19" rx="9.500"/><circle class="knob" cx="368.500" cy="53.500" r="7"/><path class="rule" d="M0 72.500H400"/>
  <rect class="fill" x="24" y="88" width="352" height="46" rx="10"/><g class="laid"><rect class="paper edge" x="24.500" y="88.500" width="351" height="45" rx="10"/>${logo(38,100,22)}<text x="70" y="115.500">plop</text></g>
  <g class="folder"><path class="dark" d="M186 97q0-4 4-4h7l4 4h13q4 0 4 4v13q0 4-4 4h-24q-4 0-4-4z"/>${hand('grab')}</g>${hand('h3')}`);
 // 보던 페이지를 맡긴다: 위쪽 단추를 누르고 한 줄 적는다
 const give=`<g class="s1">${tab(62,1)}${tools(1)}${bar(24,84,120,10)}${[0,1,2,3,4].map(i=>`<path class="rule" d="M24 ${112.5+i*28}H376"/>${bar(24,123+i*28,64)}${bar(150,123+i*28,90)}${bar(290,123+i*28,46)}`).join('')}
  <g class="pop"><rect class="paper edge" x="196.500" y="70.500" width="188" height="44" rx="22"/><text x="210" y="97">${t('이 표 정리해 줘','Tidy this table')}</text><rect class="paper cover" x="208" y="82" width="124" height="22"/><circle class="ink" cx="362" cy="92.500" r="12"/><path class="arrow" d="M362 98v-11m-4.500 4.500 4.500-4.500 4.500 4.500"/></g>${hand('h1')}</g>`;
 // 새 탭에서 대신 찾고 적는다
 const work=`<g class="s2">${tab(62)}${tab(172,1,1)}${tools(1)}${[0,1,2].map(i=>`${bar(24,94+i*gap,44)}<rect class="edge" x="92.500" y="${82.5+i*gap}" width="250" height="30" rx="8"/><rect class="dark f${i}" x="106" y="${94+i*gap}" width="${[128,184,96][i]}" height="7" rx="3.500"/><path class="tick k${i}" d="m356 ${98+i*gap} 4.500 4.500 9-9.500"/>`).join('')}</g>`;
 // 지켜보다가 바뀌면 알린다
 const z=H-108,at=68+z,was=t(52,70);
 const watch=`<g class="s3">${tab(62)}${tab(172,1,1)}${tools(1)}<rect class="fill" x="24" y="86" width="${z}" height="${z}" rx="12"/>${bar(z+46,at-44,140,10)}${bar(z+46,at-24,96)}<g class="was"><rect class="fill" x="${z+46}" y="${at-8}" width="${was}" height="26" rx="13"/><text class="dim" x="${z+46+was/2}" y="${at+9.5}" text-anchor="middle">${t('품절','Sold out')}</text></g>${pill(z+46,at-8,76,t('구매 가능','In stock'),'now')}
  <g class="toast"><rect class="paper edge" x="196.500" y="74.500" width="188" height="40" rx="14"/>${logo(208,85,19)}<text x="236" y="99">${t('다시 들어왔어요','It’s back in stock')}</text></g></g>`;
 const says=[t('보던 페이지를 바로 맡겨요','Hand over the page you’re on'),t('로그인한 사이트에서도 대신 찾고 적어요','plop looks things up and fills them in'),t('지켜보다가 바뀌면 알려 줘요','plop tells you when a page changes')];
 return`${frame(give+work+watch)}<div class="says">${says.map((s,i)=>`<p class="c${i+1}">${s}</p>`).join('')}</div>`
}

/* 한 줄 적어 보내면 plop 이 걸음을 나눠 끝낸다 */
const hello=t=>desk(158,`<rect class="paper edge" x="14.500" y="14.500" width="371" height="42" rx="21"/><path class="plus" d="M30 35.500h11m-5.500-5.500v11"/><text class="dim ph" x="54" y="40">${t('메시지 입력','Message')}</text><g class="said"><text x="54" y="40">${t('제주 2박 3일 계획 짜 줘','Plan 3 days in Jeju')}</text><rect class="paper cover2" x="52" y="24" width="180" height="22"/></g>
 <g class="press"><circle class="ink" cx="364.500" cy="35.500" r="13"/><path class="arrow" d="M364.500 41.500v-12m-5 5 5-5 5 5"/></g>
 <g class="b2"><rect class="paper edge" x="14.500" y="66.500" width="371" height="77" rx="16"/>${job(32,79,336,t('제주 여행 계획','Jeju trip'),[t('항공권','Flights'),t('숙소','Stays'),t('일정','Schedule')])}</g>`);

/* 두 쪽이 이어진다. 줄이 가운데(m)로 모이면 끝난 표시가 앉고, on 이 아니면 줄이 떨어져 있다. from 은 줄이 떠나는 [x, y] 들, to 는 닿는 x */
const link=(H,from,m,to,on,inside)=>{const y=H/2,gap=on?0:20,wire=d=>`<path class="wire" pathLength="1" d="${d}"/>`;
 return desk(H,`${from.map(([x,at])=>wire(`M${x} ${at}C${x+40} ${at} ${m-40} ${y} ${m-gap} ${y}`)).join('')}${wire(`M${to} ${y}H${m+gap}`)}${on?seal(m,y,'met'):''}${inside}`)};
const ai=(t,ais,on)=>{const at=i=>38+(i-(ais.length-1)/2)*16;return link(76,ais.map((_,i)=>[119,at(i)]),187,255,on,`${ais.map((c,i)=>`<circle cx="107" cy="${at(i)}" r="5" fill="${c}"/>`).join('')}${logo(263,20,36)}`)};
const phone=()=>link(132,[[130,66]],181,232,1,`<rect class="case" x="80" y="24" width="42" height="84" rx="11"/>${bar(94,30,14,4,'dark')}${logo(91,56,20)}<path class="case" d="M280 94v13m-15 0h30"/><rect class="case" x="240" y="28" width="80" height="66" rx="9"/>${logo(268,49,24)}`);
const web=(t,on)=>link(132,[[175,66]],221,267,on,`<rect class="case" x="79" y="33" width="88" height="66" rx="9"/><path class="case thin" d="M79 51H167"/>${[88,95,102].map(x=>`<circle class="dark" cx="${x}" cy="42" r="2"/>`).join('')}${bar(91,63,48,5)}${bar(91,75,64,5)}${bar(91,87,36,5)}${logo(275,43,46)}`);

/* Mac 의 권한 셋으로 하는 일: 폴더의 문서를 읽고, 앱을 누르고, 화면을 본다 */
function mac(t){
 const folder=(x,i)=>`<g transform="translate(${x} 40)"><rect class="paper edge doc d${i}" x="14.500" y="-9.500" width="39" height="50" rx="5"/><path class="l" d="M0 10q0-6 6-6h16l7 7h33q6 0 6 6v31q0 6-6 6H6q-6 0-6-6z"/></g>`;
 const win=`<rect class="paper edge" x="84.500" y="18.500" width="231" height="98" rx="11"/>${[98,108,118].map(x=>`<circle class="l" cx="${x}" cy="31" r="3"/>`).join('')}`;
 return desk(134,`<g class="s1">${[62,166,270].map(folder).join('')}</g>
 <g class="s2">${win}${bar(100,50,110,8)}<rect class="edge" x="100.500" y="70.500" width="132" height="28" rx="7"/>${bar(112,81,84,7,'dark m1')}<g class="mb"><rect class="ink" x="246" y="70" width="54" height="29" rx="14.500"/><path class="tick on m2" d="m266 84.500 4.500 4.500 9-9.500"/></g>${hand('mh')}</g>
 <g class="s3">${win}${bar(100,50,110,8)}${bar(100,72,180,7)}${bar(100,90,140,7)}<path class="look" d="M70 32v-16q0-8 8-8h16M306 8h16q8 0 8 8v16M330 102v16q0 8-8 8h-16M94 126h-16q-8 0-8-8v-16"/><g class="m3"><circle class="ink" cx="316" cy="116" r="13"/><path class="arrow" d="m310.500 116.500 4 4 7.500-8"/></g></g>`)
}

/* 시스템 설정에서 plop 을 켠다 */
const set=(t,name,program='plop')=>desk(134,`<path class="paper" d="M113 0H386q14 0 14 14V120q0 14-14 14H113z"/><path class="rule" d="M113 0V134"/>${[0,1,2,3].map(i=>`${bar(18,24+i*26,12,12)}${bar(38,26+i*26,[52,44,56,40][i],8,i===1?'dark':'l')}`).join('')}<text x="130" y="30">${name}</text>
 <rect class="edge" x="130.500" y="44.500" width="253" height="75" rx="10"/><path class="rule" d="M130 82H384"/>${bar(142,54,18,18,'fill')}${bar(170,59,60,8)}<rect class="off" x="340" y="54" width="32" height="19" rx="9.500"/><circle class="paper" cx="349.500" cy="63.500" r="7"/>
 ${logo(142,92,18)}<text x="170" y="105.500">${program}</text><rect class="off" x="340" y="91.500" width="32" height="19" rx="9.500"/><rect class="ink t1" x="340" y="91.500" width="32" height="19" rx="9.500"/><circle class="knob t2" cx="362.500" cy="101" r="7"/>${hand('th')}`);

/* macOS 가 폴더를 읽어도 되는지 묻는다 */
const allow=t=>desk(134,`<rect class="paper edge" x="90.500" y="12.500" width="219" height="109" rx="14"/>${logo(187,24,26)}${bar(130,60,140,8)}${bar(156,74,88,6)}<rect class="fill" x="104" y="88" width="92" height="24" rx="8"/><rect class="ink ap" x="204" y="88" width="92" height="24" rx="8"/><text class="dim" x="150" y="104.500" text-anchor="middle">${t('허용 안 함','Don’t Allow')}</text><text class="on" x="250" y="104.500" text-anchor="middle">${t('허용','Allow')}</text>${hand('ah')}`);

/* 고른 만큼 알아서 한다. 줄마다 [하는 일, 물어보나, 그 사이에 하는 말] */
function level(t,which){
 const ask=1,rows={
  basic:[[t('메일 읽기','Read mail'),ask],[t('메일 또 읽기','Read mail again')]],
  manual:[[t('파일 고치기','Edit files')],[t('메일 보내기','Send mail'),ask]],
  auto:[[t('파일 고치기','Edit files')],[t('앱 설치하기','Install an app'),0,t('AI가 검토','AI review')]],
  super:[[t('앱 설치하기','Install an app')],[t('파일 지우기','Delete files'),ask]]}[which];
 return desk(76,`<path class="rule" d="M0 38H400"/>${rows.map(([say,ask,then],i)=>{const y=19+i*38,b=i?4:1;
  return`<text class="b${b}" x="14" y="${y+4.500}">${say}</text>${ask?`<g class="v${i} b${b}"><rect class="ink" x="320" y="${y-13}" width="66" height="26" rx="13"/><text class="on" x="353" y="${y+4.500}" text-anchor="middle">${t('허용','Allow')}</text></g>${hand(`w${i}`)}`:then?`<text class="dim v${i} b${b}" x="386" y="${y+4.500}" text-anchor="end">${then}</text>`:''}${seal(377,y,ask||then?`b${b+2}`:`b${b+1}`)}`}).join('')}`)
}

const KIND={hello,ai,web,mac,set,allow,level,phone};
return(kind,t,...more)=>KIND[kind]?KIND[kind](t,...more):chrome(kind,t,...more)
})();
