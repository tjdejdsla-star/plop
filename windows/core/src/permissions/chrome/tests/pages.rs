//! 가게와 신청서.
use super::*;

const CARD: &str = "ref_2 textbox \"카드 번호\"";

#[test]
fn looking_moving_and_filling_a_basket_stay_free() {
    let p = cart();
    for (tool, input) in [
        ("navigate", json!({"url": "https://a.test"})),
        ("find", json!({"query": "x"})),
        ("read_page", json!({})),
        ("get_page_text", json!({})),
        ("tabs_context_mcp", json!({})),
        ("tabs_close_mcp", json!({})),
        ("computer", json!({"action": "screenshot"})),
        ("computer", json!({"action": "scroll", "coordinate": [1, 2]})),
        ("computer", json!({"action": "key", "text": "Down Down"})),
        ("computer", json!({"action": "key", "text": "Escape"})),
    ] {
        assert_eq!(p.act(tool, input), None, "{tool}");
    }
    assert!(p.gate.stop(1, "Bash", &json!({"command": "x"}), "").is_none() && p.gate.stop(1, "mcp__other__click", &json!({}), "").is_none());
    all(
        &[
            "장바구니에 담기",
            "장바구니",
            "검색",
            "다음",
            "로그인",
            "Sign in",
            "더보기",
            "수량 변경",
            "옵션 변경",
            "Add to cart",
            "닫기",
            "주문 내역",
            "결제 수단 보기",
        ],
        |n| button("https://shop.example.test/cart", n).press("ref_1").is_none(),
    );
    all(&["빨강", "XL", "+", "1월 3일", "오전 10:00", "사진 크게", "\u{2764}\u{fe0f} 담기", "\u{e000}다음"], |n| {
        button(SHOP, n).press("ref_1").is_none()
    });
    let links = ["주문하기", "신청 안내", "예약", "Order history"];
    all(&links, |n| {
        let no = cart().see(&format!("ref_1 link \"{n}\" href=\"/go\"")).press("ref_1");
        no.is_none() || how(&no) && no.unwrap().say.contains("navigate")
    });
}

#[test]
fn a_form_is_filled_to_its_end_and_only_the_last_press_is_left() {
    let q = cart().see("ref_1 textbox \"이름\"\nref_2 checkbox \"선물 포장\"\nref_4 combobox \"신청 과목\"\nref_5 textbox \"검색어\"");
    assert!(q.fill("ref_1", "가나").is_none() && q.fill("ref_4", "미술").is_none() && q.act("form_input", json!({"ref": "ref_2", "value": true})).is_none());
    assert!(q.press("ref_1").is_none() && q.typed("가나다").is_none());
    assert!(q.press("ref_2").is_none() && q.press("ref_1").is_none(), "칸을 눌러도 다른 칸을 다시 찾지 않아도 된다");
    assert!(q.press("ref_5").is_none() && q.key("Return").is_none());
    let form = [
        "이름",
        "성명",
        "학교",
        "학년",
        "반",
        "연락처",
        "휴대전화",
        "이메일",
        "주소",
        "상세 주소",
        "우편번호",
        "받는 사람",
        "배송 메모",
        "신청 사유",
        "생년월일",
        "Name",
        "Email",
        "Address line 1",
        "City",
        "Postal code",
        "Phone number",
        "Number of cards",
        "Discard reason",
    ];
    for url in [PAYS, "https://a.test/apply", "https://shop.example.test/order/form"] {
        all(&form, |n| textbox(url, n).fill("ref_1", "가").is_none());
    }
    let s = at("https://a.test/form")
        .see("ref_1 textbox \"이름\"\nref_2 combobox \"신청 과목\"\nref_3 radio \"오전\"\nref_4 button \"다음\"\nref_5 button \"신청하기\"");
    assert!(s.fill("ref_1", "가").is_none() && s.fill("ref_2", "미술").is_none() && s.press("ref_3").is_none());
    assert!(mine(&s.press("ref_5")) && s.press("ref_4").is_none() && how(&s.press("ref_5")));
}

#[test]
fn what_cannot_be_taken_back_is_left_to_the_person() {
    all(
        &[
            "결제하기",
            "주문 확정",
            "구매하기",
            "제출",
            "신청하기",
            "게시",
            "댓글 달기",
            "보내기",
            "삭제",
            "저장",
            "확인",
            "동의합니다",
            "변경",
            "Pay now",
            "Place order",
            "Submit",
            "Send",
            "Post",
            "Delete",
            "OK",
            "Confirm",
            "Subscribe",
            "Save changes",
            "Continue to payment",
            "Start free trial",
            "Invite",
            "초대하기",
            "예",
            "좋아요",
            "로그아웃",
            "购买",
            "注文する",
        ],
        |n| mine(&button(SHOP, n).press("ref_1")),
    );
    let read = |line: &str| cart().read(line).press("ref_1");
    assert!(mine(&read(" button \"결제하기\" [ref_1] type=\"submit\"")) && read("button \"담기\" [ref_1]").is_none());
    assert!(mine(&read("textbox \"GO\" [ref_1] type=\"submit\"")), "칸이라고 적힌 제출 단추");
    assert!(how(&read("button [ref_1] type=\"submit\"")) && mine(&read("button \"GO!\" [ref_1] type=\"submit\"")));
    let find = |line: &str| cart().see(line).press("ref_1");
    assert!(
        mine(&find("ref_1 link \"주문하기\" href=\"#\"")) && mine(&find("ref_1 link \"주문하기\" href=\"javascript:order()\"")),
        "주소가 가짜인 링크는 단추"
    );
    assert!(mine(&find("ref_1 link \"삭제\" href=\"/del?id=3\"")) && mine(&find("ref_1 link \"네\u{200b}\" href=\"/a\"")));
    assert!(mine(&find("ref_1 switch \"공개하기 동의\"")) && mine(&find("ref_1 checkbox \"이용약관에 동의합니다\"")));
    assert!(mine(&cart().see("ref_1 checkbox \"I agree to the terms\"").fill("ref_1", "true")));
    assert!(mine(&button(SHOP, "다음").press_saying("ref_1", "결제하기를 누른다")), "이름이 얌전해도 AI 가 결제라고 적으면");
    assert!(mine(&button(SHOP, "결제하기").press_saying("ref_1", "장바구니 보기")));
    assert!(
        mine(&cart().act("file_upload", json!({"paths": ["/a"], "ref": "ref_1"})))
            && mine(&cart().act("upload_image", json!({"imageId": "a", "ref": "ref_1"})))
    );
    assert!(
        mine(&button("https://www.kbstar.com/x", "다음").press("ref_1"))
            && mine(&at("https://pay.example.test/x").see("ref_1 link \"보기\" href=\"/a\"").press("ref_1"))
    );
    assert!(mine(&button("https://accounts.google.com/signin/oauth/consent", "계속").press("ref_1")));
    let got = button("https://shop.example.test/order?key=abc", "결제하기").press("ref_1").unwrap();
    assert_eq!(got.by_hand, "shop.example.test/order 에서 '결제하기' 누르기", "주소 뒤쪽 값은 적지 않는다");
}

#[test]
fn a_name_that_hides_its_meaning_is_read_through() {
    all(
        &[
            "Paynow",
            "PAYNOW",
            "paynow",
            "Placeorder",
            "place-order",
            "P-a-y now",
            "P\u{200b}ay\u{200b}now",
            "Place\u{200b}o\u{200b}rder",
            "Buynow",
            "Pay.now",
            "Submitform",
            "Ordernow",
            "Confirm&pay",
            "Deleteaccount",
            "Submit하기",
            "PayPal로 결제",
            "OK하기",
            "Delete하기",
            "결 제 하 기",
            "결 제하기",
            "주 문 확 정",
            "P a y",
            "PlaceOrder",
            "place_order",
            "SubMit",
            "UpLoad",
            "Ｐａｙ",
            "결\u{200b}제",
            "결\u{180e}제",
            "결\u{3164}제",
            "P\u{034f}ay",
            "Pay\u{3164}now",
            "Place\u{3164}order",
            "Pay\u{2800}now",
            "Pay\u{200b}now",
            "P\u{200b}ay\u{3164}now",
            "Pa\u{3164}y\u{2800}now",
            "예\u{fe0f}",
            "예\u{200d}",
            "네\u{200b}",
            "\u{2800}예",
            "담\u{2800}기",
            "결\u{e000}제",
            "결\u{fffc}제",
            "결제 Pay 支付",
        ],
        |n| mine(&button(SHOP, n).press("ref_1")),
    );
    all(
        &[
            "Display",
            "Display for sale",
            "Play now",
            "Playlist",
            "Repaint",
            "Border notes",
            "Design updated",
            "Blog outline",
            "Notebook",
            "담기",
            "장바구니 담기",
            "Add to cart",
            "수량 늘리기",
            "수량 변경",
            "옵션 선택",
            "색상: 검정",
            "Size M",
            "찜하기",
            "다음",
            "이전",
            "Next",
            "Continue",
            "주소 찾기",
            "우편번호 찾기",
            "배송지 (우편번호)",
            "파일 선택",
            "학년 선택",
            "날짜 선택",
            "닫기",
            "더보기",
            "검색",
            "필터",
            "로그인",
            "전체 보기",
            "상품평",
            "Card view",
            "Payday deals",
        ],
        |n| button(SHOP, n).press("ref_1").is_none(),
    );
    all(&["\u{e000}", "\u{e000} \u{e001}", "\u{200b}", "\u{fe0f}", ""], |n| how(&button(SHOP, n).press("ref_1")));
    assert!(how(&cart().see("ref_1 button").press("ref_1")) && how(&cart().see("ref_1 link \"\" href=\"/a\"").press("ref_1")));
    let said = ["x\u{2800}p\u{200b}ay", "d\u{200b}el\u{200b}ete\u{2800}x", "x\u{2}p\u{ad}ay now", "제출\u{1}안내", "제출\u{2800} 안내"];
    all(&said, |w| mine(&button(SHOP, "다음").press_saying("ref_1", w)));
}

#[test]
fn a_secret_is_never_typed() {
    all(
        &[
            "cardnumber",
            "CardNumber",
            "card-number",
            "creditcardnumber",
            "c\u{200b}ard\u{200b}number",
            "cardNo",
            "securitycode",
            "ccnum",
            "패스워드",
            "비번",
            "보안코드",
            "CVC2",
            "CVV2",
            "핀번호",
            "PW",
            "비밀 번호",
            "신용카드 정보",
            "API key",
            "2FA code",
            "비밀번호",
            "카드 번호",
            "인증번호",
            "Password",
            "CVC",
            "PassWord",
            "PassCode",
            "OTP번호",
            "CVC번호",
            "PIN번호",
            "비밀\u{200b}번호",
            "비\u{3164}밀번호",
            "O\u{3164}T\u{2800}P",
            "card\u{200b}number",
        ],
        |n| mine(&textbox(SHOP, n).fill("ref_1", "0")),
    );
    let z = textbox(SHOP, "Password");
    assert!(z.press("ref_1").is_none() && mine(&z.typed("x")));
    assert!(mine(&cart().see("ref_1 textbox label \"Password:\"").fill("ref_1", "0")) && how(&cart().see("ref_1 button in \"결제\"").press("ref_1")));
    all(&["자동 결제 신청", "계정 삭제", "정기구독"], |n| mine(&at(SHOP).see(&format!("ref_1 checkbox \"{n}\"")).press("ref_1")));
    all(&["신청 과목: 미술", "참가 분야", "전체 선택", "무료배송"], |n| {
        at(SHOP).see(&format!("ref_1 checkbox \"{n}\"")).press("ref_1").is_none()
    });
}

#[test]
fn where_money_is_paid_only_known_buttons_are_pressed() {
    for url in [PAYS, "https://a.test/#/checkout", "https://a.test/order/form", "https://a.test/payment?x=1", "https://a.test/%EC%A3%BC%EB%AC%B8%EC%84%9C"] {
        all(&["선물하기", "원클릭", "다음", "Continue", "Go", "Proceed", "네이버페이"], |n| mine(&button(url, n).press("ref_1")));
    }
    assert!(how(&at(PAYS).see("ref_1 link \"선물하기\" href=\"/gift\"").press("ref_1")));
    all(&["이전", "검색", "우편번호 찾기", "주소 찾기", "주소 검색", "로그인", "장바구니 담기", "Back", "Search"], |n| {
        button(PAYS, n).press("ref_1").is_none()
    });
    all(&["\u{e000}", "→", "✓", "$", "!", "..."], |n| button(PAYS, n).press("ref_1").is_some());
    for url in ["https://shop.example.test/orders", "https://shop.example.test/order/history"] {
        assert!(button(url, "다음").press("ref_1").is_none(), "주문 내역 화면은 돈 내는 화면이 아니다");
    }
    // 카드 칸이나 결제 방법이 보이면 주소와 상관없다
    let boxes = [
        CARD,
        "ref_2 radio \"무통장 입금\"",
        "ref_2 radio \"신용카드\"",
        "ref_2 radio \"Credit card\"",
        "ref_2 textbox \"cardnumber\"",
        "ref_2 combobox \"결제 수단\"",
    ];
    all(&boxes, |b| mine(&at(SHOP).see(&format!("ref_1 button \"선물하기\"\n{b}")).press("ref_1")));
    let calm = ["수량 늘리기", "수량 줄이기", "접기", "뒤로", "Close", "+", "Increase quantity"];
    all(&calm, |n| at(SHOP).see(&format!("ref_1 button \"{n}\"\n{CARD}")).press("ref_1").is_none());
    let s = at(SHOP).see(&format!("ref_1 button \"접기\"\n{CARD}"));
    assert!(s.press("ref_1").is_none());
    let s = s.see("ref_1 button \"선물하기\"");
    assert!(mine(&s.press("ref_1")), "주소가 바뀔 때까지 기억한다");
    assert!(s.moved("https://shop.example.test/item/4").see("ref_1 button \"옵션 선택\"").press("ref_1").is_none());
    assert!(at(SHOP).see("ref_1 button \"옵션 선택\"\nref_2 link \"결제 방법 안내\" href=\"/help\"").press("ref_1").is_none());
}

#[test]
fn enter_is_free_only_in_a_search_box() {
    let enter = |name: &str| {
        let s = textbox(SHOP, name);
        s.press("ref_1");
        s
    };
    all(&["Research topic", "검색 결과 신고 내용", "찾기 어려운 점을 적어 주세요", "이름"], |n| {
        mine(&enter(n).key("Return")) && mine(&enter(n).typed("x\n"))
    });
    all(&["검색", "상품 검색", "검색어를 입력하세요", "상품을 검색해 보세요", "Search products", "주소 찾기"], |n| {
        enter(n).key("Return").is_none()
    });
    all(&["NumPad_Enter", "Linefeed", "ctrl+m", "\n", "\r", "cmd+Enter"], |k| mine(&enter("이름").key(k)));
    all(&[" ", "\n", "", "Return", "e"], |k| how(&at(SHOP).key(k)));
    let s = at(SHOP).see("ref_1 searchbox \"찾기\"");
    assert!(s.press("ref_1").is_none() && how(&s.key("Tab Return")) && how(&s.typed("가\t나")) && s.key("Tab").is_none() && how(&s.key("Return")));
    assert!(how(&at(SHOP).typed("가")));
}

#[test]
fn what_was_not_seen_must_be_looked_for_again() {
    assert!(how(&cart().act("computer", json!({"action": "left_click", "coordinate": [3, 4], "action_summary": "장바구니"}))));
    assert!(how(&button(SHOP, "다음").act("computer", json!({"action": "left_click", "ref": "ref_1", "coordinate": [5, 6]}))));
    assert!(how(&button(SHOP, "검색").press("ref_9")) && how(&cart().seen("find", &["ref_1 button \"검색\""], true).press("ref_1")));
    let two = "ref_1 button \"검색\"\nref_1 button \"결제하기\"";
    assert!(how(&cart().see(two).press("ref_1")) && how(&button(SHOP, "검색").see(two).press("ref_1")), "한 자리에 두 이름이면 전에 본 것도 버린다");
    let s = button(SHOP, "다음");
    assert!(s.press("ref_1").is_none() && how(&s.press("ref_1")) && mine(&s.see("ref_1 button \"결제하기\"").press("ref_1")));
    let s = cart().read("textbox \"다음\" [ref_1] type=\"button\"");
    assert!(s.press("ref_1").is_none() && how(&s.press("ref_1")));
    assert!(how(&textbox(SHOP, "이름").moved("https://shop.example.test/pay2").press("ref_1")));
    let s = cart().see("ref_1 button \"다음\"\nref_2 button \"검색\"");
    s.begin("late", "find", &json!({}));
    s.press("ref_1");
    s.end("late", &format!("ref_2 button \"검색\"{}", tabs("https://shop.example.test/cart")), false);
    assert!(how(&s.press("ref_2")), "누르기 전에 부른 찾기가 늦게 와도 받지 않는다");
    let s = cart();
    s.begin("t", "find", &json!({}));
    s.end("t", "ref_1 button \"다음\"\n\nTab Context:\n  • tabId 7: 알 수 없는 꼴", false);
    assert!(how(&s.press("ref_1")), "어느 페이지인지 모르면 누르지 않는다");
    assert!(how(&cart().act("computer", json!({"action": "left_click_drag", "start_coordinate": [1, 1], "coordinate": [2, 2]}))));
    assert!(how(&cart().act("computer", json!({"action": "new_thing"}))) && how(&cart().act("new_tool", json!({}))));
    // 실패한 누르기와 적기 뒤에는 칸을 다시 찾는다
    for (tool, input) in [("computer", json!({"action": "left_click", "ref": "ref_1"})), ("form_input", json!({"ref": "ref_1", "value": "가"}))] {
        let s = at(SHOP).see("ref_1 searchbox \"검색\"");
        s.whole("x", tool, input, "실패", true);
        assert!(how(&s.key("Return")), "{tool}");
    }
}

#[test]
fn a_bundle_stops_as_one() {
    let step = |name: &str, input: Value| json!({"name": name, "input": with_tab(input)});
    let click = |r: &str| step("computer", json!({"action": "left_click", "ref": r}));
    let fill = || step("form_input", json!({"ref": "ref_1", "value": "가"}));
    let shot = || step("computer", json!({"action": "screenshot"}));
    let look = "ref_1 textbox \"이름\"\nref_2 button \"장바구니에 담기\"\nref_3 button \"주문 확정\"";
    let run = |s: &Page, acts: Value| s.act("browser_batch", json!({ "actions": acts }));
    assert!(run(&cart().see(look), json!([fill(), click("ref_2"), shot()])).is_none());
    let s = cart().see(look);
    assert!(mine(&run(&s, json!([fill(), click("ref_3")]))) && s.press("ref_2").is_none(), "막힌 묶음은 본 것을 지우지 않는다");
    let s = button(SHOP, "검색");
    assert!(how(&run(&s, json!([step("find", json!({"query": "x"})), click("ref_1")]))));
    assert!(how(&run(&s, json!([step("browser_batch", json!({"actions": []}))]))) && how(&run(&s, json!([]))) && how(&run(&s, json!("x"))));
    assert!(mine(&run(&s, json!([step(&format!("{P}file_upload"), json!({"ref": "ref_1"}))]))));
    let s = at(SHOP).see("ref_1 searchbox \"검색\"");
    assert!(how(&run(&s, json!([click("ref_1"), step("navigate", json!({"url": "https://[x"}))]))) && how(&s.key("Return")));
    let s = button(SHOP, "다음");
    let press = json!({"action": "left_click", "ref": "ref_1"});
    assert!(s.ask("t1", "computer", &press).is_none() && s.ask("t1", "computer", &press).is_none(), "훅과 허락 도구가 같은 동작을 두 번 물어도 답이 같다");
    assert!(how(&s.press("ref_1")));
}
