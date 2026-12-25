//! 누르지 않고 가는 길: 주소와 스크립트.
use super::*;

#[test]
fn an_address_that_acts_when_opened_is_left() {
    all(
        &[
            "https://a.test/b?c=1",
            "http://localhost:3000/x",
            "localhost:3000",
            "localhost:3000/a",
            "a.test/b",
            "back",
            "forward",
            "about:blank",
            "https://가게.test/책",
            "https://a.test/order",
            "https://a.test/post/3?q=remove+bg",
        ],
        |u| cart().go(u).is_none(),
    );
    all(
        &[
            "/cart/delete?id=3",
            "/order/confirm",
            "/list?action=del&id=2",
            "/logout",
            "/#/cart/delete?id=3",
            "/x#action=delete",
            "/delete;x=1",
            "/x?a=1;action=del",
            "/delete%20",
            "/delete%00",
            "/items/3:delete",
            "/delete,3",
            "/cart/deleteItem?id=3",
            "/cart/%64elete?id=3",
            "/cart/%2564elete",
            "/cart/x?action=%64el",
            "/cart/a\\delete",
            "/cart/de\tlete",
        ],
        |u| mine(&cart().go(&format!("https://a.test{u}"))),
    );
    all(
        &[
            "javascript:order()",
            "java\tscript:order()",
            " \u{1}javascript:order()",
            "data:text/html,x",
            "javascript:0,order()",
            "javascript:1;order()",
            "javascript:1/order()",
            "JavaScript:80",
            "\u{a0}javascript:1;order()",
            "\u{feff}javascript:order()",
            "x-y:order",
            "view-source:https://a.test",
            "blob:https://a.test/x",
            "file:///etc",
            "host:123456/x",
            "",
            "https://[x",
        ],
        |u| how(&cart().go(u)),
    );
    let bank = ["https://www.kbstar.com/a#(\"https://shop.example.test/\")", "https://www.kbstar.com/a#(https://shop.example.test/x)"];
    all(&bank, |u| button(u, "다음").press("ref_1").is_some());
}

#[test]
fn only_a_script_that_reads_is_run() {
    all(
        &[
            "document.title",
            "document.querySelector('h1').innerText",
            "[...document.querySelectorAll('a')].map(a => a.href).slice(0, 5)",
            "const a = document.querySelectorAll('p'); a.length",
            "JSON.stringify(Array.from(document.querySelectorAll('td')).map(x => x.textContent.trim()))",
            "Array.from(document.querySelectorAll('a'), a => a.textContent)",
            "JSON.stringify(Array.from(document.querySelectorAll('h1')).map(e => e.innerText), null, 2)",
            "document.querySelectorAll('li').length",
        ],
        |s| cart().js(s).is_none(),
    );
    all(
        &[
            "document.forms[0].submit()",
            "document.querySelector('button').click()",
            "location.href = 'https://a.test/pay'",
            "fetch('/order')",
            "document['for' + 'ms'][0]['sub' + 'mit']()",
            "document.querySelector('a').innerHTML = 'x'",
            "var x = '1'; order()",
            "[1].map(alert)",
            "location.replace('https://a.test')",
            "document.location.replace('https://a.test')",
            "document.defaultView.placeOrder",
            "const l = location; l.reload()",
            "[1].map(placeOrder)",
            "[1].map(x => 1); [1].map(x)",
            "'a'.replace('a', placeOrder)",
            "Array.from([1], placeOrder)",
            "placeOrder",
            "var location = 'https://a.test'",
            "[1].map(window.placeOrder)",
            "document.cookie",
            "\"\"['constructor']",
            "/\"/; document.forms[0].submit(); /\"/",
            "`${order()}`",
            "Array.from([1], document.querySelector('#pay').onclick)",
            "JSON.stringify([1], document.querySelector('#pay').onclick)",
            "[1].map(placeOrder => 1); Array.from([1], placeOrder)",
            "JSON.stringify([1], [1].map(x => x))",
            "document.querySelector('input').value >>= 1",
            "document.querySelector('input').value <<= 1",
            "document.querySelector('input[type=password]').value",
            "document.querySelector('#pwd').value",
            "document.querySelector('#a').defaultValue",
            "document.querySelector('#a').getAttribute('value')",
            "document.querySelector('[name=cardnumber]').textContent",
        ],
        |s| how(&cart().js(s)),
    );
}
