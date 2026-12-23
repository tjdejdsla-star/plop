/* 터미널에 나온 글(VT)을 칸에 놓는다. 그리는 일은 terminal.js 가 한다.
   줄은 {text:[칸의 글], look:[칸의 꾸밈], wrap:다음 줄로 이어짐, html:그려 둔 것(바뀌면 null)}. 두 칸짜리 글자의 뒤 칸은 빈 글이다.
   프로그램이 묻는 말(커서 자리 등)에는 답하지 않는다. 지난 글을 다시 그릴 때 그 답이 껍데기에 쳐지기 때문이다. */
const VT=/\x1b(?:\[([<-?]?)([\d;:]*)([ -\/]*)([@-~])|\][^\x07\x1b]*(?:\x07|\x1b\\)|[PX^_][^\x1b]*\x1b\\|([()])(.)|[ #%*+\-.\/].|([0-OQ-WYZ\\`-~]))|[\x00-\x1a\x1c-\x1f\x7f]|[^\x00-\x1f\x7f]+/ys;
const HELD=65536;   // 끝이 오지 않는 명령을 기다려 주는 최대
const WIDE=/[\u1100-\u115f\u2e80-\u303e\u3041-\ua4cf\ua960-\ua97f\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{20000}-\u{3fffd}\p{Emoji_Presentation}]/u;
const JOINS=/[\p{M}\p{Cf}\u1160-\u11ff]/u;   // 앞 글자에 붙는 것. 맥의 파일 이름은 한글을 자모로 나눠 적는다
const LINES=Object.fromEntries([...'`jklmnopqrstuvwxaf~'].map((k,i)=>[k,[...'◆┘┐┌└┼⎺⎻─⎼⎽├┤┴┬│▒°·'][i]]));
const ANSI=['#1f1f1f','#f0716f','#6cc38a','#dcb862','#6ea3f0','#c58ae0','#5fbcc8','#d4d4d4','#8a8a8a','#ff8f8c','#8fdca8','#f0d080','#94bdff','#dcaaf5','#85d8e2','#fff'];
const LOOKS={1:'b',2:'d',3:'i',4:'u',7:'r',9:'s'}, PLAIN={21:'b',22:'bd',23:'i',24:'u',27:'r',29:'s'};
function shade(n){
 if(n<16)return ANSI[n];
 if(n>231)return `rgb(${[0,0,0].fill(8+(n-232)*10)})`;
 return `rgb(${[36,6,1].map(d=>{const v=Math.floor((n-16)/d)%6;return v&&55+v*40})})`
}
class Screen{
 constructor(cols,rows){this.cols=cols;this.rows=rows;this.held='';this.gone=[];this.reset()}
 reset(){
  Object.assign(this,{x:0,y:0,top:0,bottom:this.rows-1,fg:'',bg:'',flags:'',look:'',bare:'',kept:null,main:null,last:' ',sets:['B','B'],set:0,
   cursor:true,wraps:true,inserting:false,arrows:false,pastes:false,mouse:false,busy:false,cleared:true});
  this.gone.length=0;this.lines=Array.from({length:this.rows},()=>this.blank())
 }
 blank(){return {text:Array(this.cols).fill(' '),look:Array(this.cols).fill(this.bare),wrap:false,html:null}}
 get col(){return Math.min(this.x,this.cols-1)}   // 줄 끝까지 찼으면 x 는 한 칸 밖에 있고, 다음 글자에서 줄이 바뀐다
 edit(y=this.y){const l=this.lines[y];l.html=null;return l}
 write(s){
  s=this.held+s;this.held='';VT.lastIndex=0;
  for(let at=0;at<s.length;){
   const m=VT.exec(s);
   if(!m){   // 명령의 가운데서 끊겼다
    if(s.length-at<HELD){this.held=s.slice(at);return}
    VT.lastIndex=++at;continue
   }
   at=VT.lastIndex;const [all,mark,args,inner,end,where,name,one]=m;
   if(end)this.command(mark,args,inner,end);
   else if(where)this.sets[where===')'?1:0]=name;
   else if(one)this.escape(one);
   else if(all[0]>=' '&&all[0]!=='\x7f')this.put(all);
   else if(all[0]!=='\x1b')this.control(all)
  }
 }
 // ---------------------------------------------------------------- 글자
 put(text){
  for(let c of text){
   if(this.sets[this.set]==='0')c=LINES[c]||c;
   const joins=c>='\u0300'&&JOINS.test(c),w=c>='\u1100'&&WIDE.test(c)?2:1;
   if(joins){this.join(c);continue}
   if(this.x+w>this.cols){
    if(this.wraps){this.lines[this.y].wrap=true;this.x=0;this.down()}else this.x=this.cols-w
   }
   const l=this.edit(),x=this.x;
   if(this.inserting)this.shift(l,x,w);
   this.half(l,x);this.half(l,x+w);
   l.text[x]=this.last=c;l.look[x]=this.look;
   if(w>1){l.text[x+1]='';l.look[x+1]=this.look}
   this.x+=w
  }
 }
 half(l,x){if(l.text[x]==='')l.text[x-1]=l.text[x]=' '}   // 두 칸 글자의 반쪽만 덮이면 남은 반쪽은 빈칸이 된다
 join(c){
  const l=this.edit();let x=Math.min(this.x,this.cols)-1;if(l.text[x]==='')x--;
  if(x>=0&&l.text[x].length<40)l.text[x]+=c
 }
 control(c){
  if(c==='\r')this.x=0;
  else if(c==='\b')this.x=Math.max(0,this.col-1);
  else if(c==='\t')this.tab(1);
  else if(c>='\n'&&c<='\f')this.down();
  else if(c==='\x0e'||c==='\x0f')this.set=c==='\x0e'?1:0
 }
 escape(c){
  if(c==='7')this.keep();else if(c==='8')this.recall();else if(c==='c')this.reset();
  else if(c==='D')this.down();else if(c==='E'){this.x=0;this.down()}
  else if(c==='M'){if(this.y===this.top)this.roll(-1);else this.y=Math.max(0,this.y-1)}
 }
 // ---------------------------------------------------------------- 자리와 줄
 down(){if(this.y===this.bottom)this.roll(1);else this.y=Math.min(this.rows-1,this.y+1)}
 go(x,y){this.x=clamp(0,x,this.cols-1);this.y=clamp(0,y,this.rows-1)}
 tab(n){this.x=clamp(0,(Math.floor(this.col/8)+n+(n<0&&this.col%8?1:0))*8,this.cols-1)}
 keep(){this.kept={x:this.x,y:this.y,fg:this.fg,bg:this.bg,flags:this.flags}}
 recall(){const k=this.kept||{x:0,y:0,fg:'',bg:'',flags:''};this.go(k.x,k.y);Object.assign(this,{fg:k.fg,bg:k.bg,flags:k.flags});this.mix()}
 roll(n,top=this.top){   // 구역 안의 줄을 위로(n>0), 아래로(n<0). 맨 위로 나간 줄은 지난 글이 된다
  const {lines,bottom}=this;
  for(let i=Math.min(Math.abs(n),bottom-top+1);i>0;i--){
   if(n<0){lines.splice(bottom,1);lines.splice(top,0,this.blank())}
   else{const [l]=lines.splice(top,1);lines.splice(bottom,0,this.blank());if(!top&&!this.main)this.gone.push(l)}
  }
 }
 shift(l,x,n){   // 줄 안에서 글을 오른쪽(n>0), 왼쪽(n<0)으로 민다
  const more=Math.min(Math.abs(n),this.cols-x);
  for(const [list,fill] of [[l.text,' '],[l.look,this.bare]]){
   if(n>0){list.splice(x,0,...Array(more).fill(fill));list.length=this.cols}
   else{list.splice(x,more);while(list.length<this.cols)list.push(fill)}
  }
  this.half(l,x)
 }
 erase(y,from,to=Infinity){
  const l=this.edit(y);to=Math.min(to,l.text.length);
  this.half(l,from);this.half(l,to);l.text.fill(' ',from,to);l.look.fill(this.bare,from,to);
  if(to>=l.text.length)l.wrap=false
 }
 clear(how){
  if(how===3){this.cleared=true;this.gone.length=0;return}
  const [from,to]=how===1?[0,this.y]:how===2?[0,this.rows]:[this.y+1,this.rows];
  for(let y=from;y<to;y++)this.erase(y,0);
  if(how===1)this.erase(this.y,0,this.col+1);else if(!how)this.erase(this.y,this.col)
 }
 // ---------------------------------------------------------------- 명령(CSI)
 command(mark,args,inner,end){
  if(end==='m'&&!mark&&!inner){this.paint(args);return}
  const [a=0,b=0,...more]=args.split(/[;:]/).map(Number),n=a||1,{y,col,rows,cols}=this;
  if(mark==='?'&&(end==='h'||end==='l')){for(const k of [a,b,...more])this.mode(k,end==='h');return}
  if(mark||inner)return;   // 글쇠 방식, 커서 모양처럼 화면이 달라지지 않는 것
  switch(end){
   case 'A':case 'F':this.go(end==='F'?0:col,Math.max(y<this.top?0:this.top,y-n));break;
   case 'B':case 'e':case 'E':this.go(end==='E'?0:col,Math.min(y>this.bottom?rows-1:this.bottom,y+n));break;
   case 'C':case 'a':this.go(col+n,y);break;
   case 'D':this.go(col-n,y);break;
   case 'G':case '`':this.go(n-1,y);break;
   case 'd':this.go(col,n-1);break;
   case 'H':case 'f':this.go((b||1)-1,n-1);break;
   case 'I':this.tab(n);break;
   case 'Z':this.tab(-n);break;
   case 'J':this.clear(a);break;
   case 'K':this.erase(y,a?0:col,a===1?col+1:undefined);break;
   case 'L':case 'M':if(y>=this.top&&y<=this.bottom){this.x=0;this.insert(end==='L'?-n:n)}break;
   case '@':this.shift(this.edit(),col,n);break;
   case 'P':this.shift(this.edit(),col,-n);break;
   case 'X':this.erase(y,col,col+n);break;
   case 'S':this.roll(n);break;
   case 'T':this.roll(-n);break;
   case 'b':this.put(this.last.repeat(Math.min(n,cols*rows)));break;
   case 'r':this.top=clamp(0,n-1,rows-1);this.bottom=clamp(this.top,(b||rows)-1,rows-1);this.go(0,0);break;
   case 's':this.keep();break;
   case 'u':this.recall();break;
   case 'h':case 'l':if(a===4)this.inserting=end==='h'
  }
 }
 insert(n){   // 커서부터 구역 끝까지만 민다. 지운 줄은 지난 글로 가지 않는다
  const gone=this.gone.length;this.roll(n,this.y);this.gone.length=gone
 }
 mode(k,on){
  if(k===1)this.arrows=on;else if(k===7)this.wraps=on;else if(k===25)this.cursor=on;
  else if(k===2004)this.pastes=on;else if(k===2026)this.busy=on;
  else if(k===1000||k===1002||k===1003)this.mouse=on;
  else if(k===1048){if(on)this.keep();else this.recall()}
  else if(k===47||k===1047||k===1049)this.whole(on)
 }
 whole(on){   // top, vim 처럼 화면 전체를 쓰는 프로그램. 끝나면 쓰기 전 화면으로 돌아온다
  if(on===!!this.main)return;
  if(on){const {lines,x,y,kept}=this;this.main={lines,x,y,kept};this.lines=Array.from({length:this.rows},()=>this.blank())}
  else{Object.assign(this,this.main);this.main=null}
  this.top=0;this.bottom=this.rows-1
 }
 paint(args){
  const list=args.split(';');
  for(let i=0;i<list.length;i++){
   const [k,...sub]=list[i].split(':').map(Number);
   if(!k)this.fg=this.bg=this.flags='';
   else if(k===4&&sub[0]===0)this.flags=this.flags.replace('u','');
   else if(LOOKS[k]){if(!this.flags.includes(LOOKS[k]))this.flags+=LOOKS[k]}
   else if(PLAIN[k])this.flags=this.flags.replace(RegExp(`[${PLAIN[k]}]`,'g'),'');
   else if(k===38||k===48||k===58){
    const far=sub.length?sub:list.slice(i+1,i+5).map(Number),rgb=far[0]===2,c=rgb?`rgb(${far.slice(sub.length>4?2:1).slice(0,3).map(v=>v&255)})`:shade(far[1]&255);
    if(!sub.length)i+=rgb?4:2;
    if(k===38)this.fg=c;else if(k===48)this.bg=c
   }
   else if(k===39)this.fg='';else if(k===49)this.bg='';
   else if(k>29&&k<38)this.fg=ANSI[k-30];else if(k>39&&k<48)this.bg=ANSI[k-40];
   else if(k>89&&k<98)this.fg=ANSI[k-82];else if(k>99&&k<108)this.bg=ANSI[k-92]
  }
  this.mix()
 }
 mix(){this.look=this.fg||this.bg||this.flags?[this.fg,this.bg,this.flags].join('|'):'';this.bare=this.bg?'|'+this.bg+'|':''}
 // ---------------------------------------------------------------- 크기
 resize(cols,rows){
  if(cols===this.cols&&rows===this.rows)return false;
  Object.assign(this,{cols,rows,bare:''});
  if(this.main)this.main.y=this.fit(this.main.lines,this.main.y,true);
  this.y=this.fit(this.lines,this.y,!this.main);this.mix();
  this.x=Math.min(this.x,cols);this.top=0;this.bottom=rows-1;
  return true
 }
 fit(lines,y,past){   // 줄을 새 높이에 맞춘다. 넓어질 때를 위해 넘치는 칸은 지우지 않는다
  while(lines.length>this.rows){if(y<lines.length-1)lines.pop();else{const l=lines.shift();if(past)this.gone.push(l);y--}}
  for(const l of lines){while(l.text.length<this.cols){l.text.push(' ');l.look.push('')}l.html=null}
  while(lines.length<this.rows)lines.push(this.blank());
  return y
 }
}
