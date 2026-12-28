// 스토어 그림에 나오는 지어낸 웹페이지들. 진짜 있는 곳의 이름이나 로고를 쓰지 않는다.
import http from 'node:http';

const LOOK = `<style>
  *{box-sizing:border-box} body{margin:0;background:#fff;color:#1b1b1b;font:400 17px/1.75 Pretendard,system-ui,sans-serif;letter-spacing:-.01em;word-break:keep-all}
  header{display:flex;gap:28px;align-items:center;height:64px;padding:0 48px;border-bottom:1px solid #e9e9e9;font-size:15px;color:#666} header b{color:#1b1b1b;font-size:18px;font-weight:640}
  main{max-width:1152px;margin:0;padding:44px 48px} h1{margin:0 0 8px;font-size:34px;line-height:1.3;letter-spacing:-.03em;font-weight:640} p{margin:0 0 16px;max-width:560px} .by{color:#888;font-size:14px;margin-bottom:28px}
  h2{margin:28px 0 8px;font-size:21px;font-weight:640} li{margin:4px 0} ul{padding-left:20px;margin:0}
  label{display:block;margin:0 0 16px;font-size:14px;color:#666} input,select{display:block;width:100%;height:46px;margin-top:4px;padding:0 14px;border:1px solid #d6d6d6;border-radius:8px;background:#fff;font:inherit;font-size:16px;color:#1b1b1b}
  button{height:48px;padding:0 22px;border:0;border-radius:8px;background:#355e4b;color:#fff;font:inherit;font-weight:600} .sum{display:flex;justify-content:space-between;padding:14px 0;border-top:1px solid #e9e9e9;margin-top:4px}
  .two{display:flex;gap:56px;max-width:1056px} .two form{flex:1;max-width:560px} .two aside{width:360px;align-self:flex-start;padding:24px;border:1px solid #e2e2e2;border-radius:12px} aside p{margin:0 0 20px} aside button{width:100%;margin-top:10px}
  .soon{display:inline-block;padding:4px 12px;border-radius:99px;background:#f1ede2;color:#7a6530;font-size:14px;margin-bottom:14px}
</style>`;
const doc = (title, bar, body) => `<!doctype html><meta charset="utf-8"><title>${title}</title>${LOOK}<header><b>${bar[0]}</b>${bar.slice(1).map((t) => `<span>${t}</span>`).join('')}</header><main>${body}</main>`;

const KO = {
  '/news': doc('봄 책 축제 안내', ['솔숲 도서관', '소식', '자료 찾기', '이용 안내'], `<h1>봄 책 축제 안내</h1><p class="by">4월 3일부터 5일까지</p>
    <p>사흘 동안 도서관 곳곳에서 책과 만나는 자리를 엽니다. 자리가 정해진 프로그램은 미리 신청해 주세요.</p>
    <h2>4월 3일 금요일</h2><ul><li>오전 10시, 그림책 함께 읽기, 1층 책마당, 20명</li><li>오후 2시, 헌책 바꾸기, 앞뜰, 누구나</li></ul>
    <h2>4월 4일 토요일</h2><ul><li>오전 11시, 작은 책 만들기, 2층 배움방, 12명</li><li>오후 4시, 동네 작가와 이야기, 1층 책마당, 40명</li></ul>
    <h2>4월 5일 일요일</h2><ul><li>오후 1시, 가족 낭독회, 앞뜰, 누구나</li></ul>`),
  '/club': doc('도자기 교실 신청', ['솔숲 문화센터', '강좌', '대관', '오시는 길'], `<span class="soon">접수 준비 중</span><h1>도자기 교실 신청</h1><p class="by">매주 토요일 오전 10시, 8주</p>
    <p>물레로 그릇 세 점을 만듭니다. 처음 해 보는 분도 괜찮습니다. 모집 인원은 10명이고 먼저 신청한 차례로 받습니다.</p>
    <h2>준비물</h2><ul><li>앞치마</li><li>손을 닦을 수건</li></ul><h2>신청</h2><p>곧 이 페이지에서 접수를 시작합니다.</p>`),
  '/order': doc('주문서', ['들꽃 캠핑', '의자', '텐트', '장바구니 1'], `<div class="two"><form id="f" action="/pay" method="post"><h1>주문서</h1><p class="by">받으실 곳을 적어 주세요</p><label>받는 사람<input name="who"></label><label>주소<input name="where"></label><label>배송 메모<select name="note"><option>선택해 주세요</option><option>문 앞에 놓아 주세요</option><option>경비실에 맡겨 주세요</option></select></label></form>
    <aside><p>접이식 캠핑 의자<br>모래색, 1개</p><div class="sum"><span>합계</span><b>42,000원</b></div><button form="f">결제하기</button></aside></div>`),
};
const EN = {
  '/news': doc('Spring Book Festival', ['Pinewood Library', 'News', 'Catalogue', 'Visit'], `<h1>Spring Book Festival</h1><p class="by">April 3 to 5</p>
    <p>Three days of books in every corner of the library. Please sign up ahead for events with limited seats.</p>
    <h2>Friday, April 3</h2><ul><li>10 am, Picture book reading, Main hall, 20 seats</li><li>2 pm, Book swap, Garden, open to all</li></ul>
    <h2>Saturday, April 4</h2><ul><li>11 am, Make a tiny book, Room 2, 12 seats</li><li>4 pm, Meet a local author, Main hall, 40 seats</li></ul>
    <h2>Sunday, April 5</h2><ul><li>1 pm, Family read-aloud, Garden, open to all</li></ul>`),
  '/club': doc('Pottery class sign-up', ['Pinewood Arts', 'Classes', 'Rooms', 'Find us'], `<span class="soon">Opening soon</span><h1>Pottery class sign-up</h1><p class="by">Saturdays at 10 am, 8 weeks</p>
    <p>Make three bowls on the wheel. Beginners are welcome. There are 10 places, first come, first served.</p>
    <h2>Bring</h2><ul><li>An apron</li><li>A hand towel</li></ul><h2>Sign-up</h2><p>Sign-up will open on this page soon.</p>`),
  '/order': doc('Checkout', ['Wildflower Camping', 'Chairs', 'Tents', 'Cart 1'], `<div class="two"><form id="f" action="/pay" method="post"><h1>Checkout</h1><p class="by">Where should we send it?</p><label>Recipient<input name="who"></label><label>Address<input name="where"></label><label>Delivery note<select name="note"><option>Choose one</option><option>Leave at the door</option><option>Leave at the front desk</option></select></label></form>
    <aside><p>Folding camp chair<br>Sand, 1</p><div class="sum"><span>Total</span><b>$32.00</b></div><button form="f">Pay now</button></aside></div>`),
};

export function scenes() {
  const paid = [];
  const server = http.createServer((rq, rs) => {
    if (rq.method === 'POST') paid.push(rq.url);
    const [, lang, page] = rq.url.split('/');
    rs.setHeader('content-type', 'text/html; charset=utf-8');
    rs.end((lang === 'en' ? EN : KO)[`/${page}`] || '');
  });
  return new Promise((ok) => server.listen(0, '127.0.0.1', () => ok({ paid, url: `http://shop.test:${server.address().port}`, close: () => server.close() })));
}
