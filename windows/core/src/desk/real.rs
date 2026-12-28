//! 진짜 윈도우의 화면, 마우스, 글쇠, 클립보드로 하는 시험. 앞에 앉은 사람을 방해하므로 불러야만 돈다:
//! cargo test -p plop-core -- --ignored --test-threads 1 desk::real
use super::tests::{desk, Phone};
use super::*;
use crate::os::screen::{self, stage, Act, Eye};

const APP: [i32; 11] = [7, 16, 5, 6, 1, 0, -223, -224, -239, -25, -254];

/// 폰이 본 그림을 남긴다(PLOP_PICTURES 를 주었을 때).
fn keep(phone: &Phone, name: &str) {
    let Some(dir) = std::env::var_os("PLOP_PICTURES") else { return };
    let rgb = phone.dots.iter().flat_map(|d| d.to_be_bytes()[1..].to_vec()).collect();
    let picture = image::RgbImage::from_raw(phone.size.0 as u32, phone.size.1 as u32, rgb).unwrap();
    picture.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
}

fn press(phone: &Phone, sym: u32, mods: &[u32]) {
    let key = |sym: u32, down: bool| [&[4, down.into(), 0, 0][..], &sym.to_be_bytes()].concat();
    let down = mods.iter().map(|m| key(*m, true)).chain([key(sym, true), key(sym, false)]);
    phone.line.put(&down.chain(mods.iter().rev().map(|m| key(*m, false))).collect::<Vec<_>>().concat()).unwrap();
}

fn point(phone: &Phone, x: u16, y: u16, buttons: u8) {
    phone.line.put(&[&[5, buttons][..], &x.to_be_bytes(), &y.to_be_bytes()].concat()).unwrap();
}

/// 그 값이 될 때까지 기다린다.
fn until<T: PartialEq + std::fmt::Debug>(what: &str, want: T, now: impl Fn() -> T) {
    let end = Instant::now() + Duration::from_secs(5);
    while now() != want {
        assert!(Instant::now() < end, "{what}: {want:?} 이어야 하는데 {:?}", now());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 새 그림을 그 점이 그 색이 될 때까지 받는다. 걸린 때와 그동안 온 넓이.
fn see(phone: &mut Phone, at: (usize, usize), color: u32) -> (Duration, usize) {
    let (start, mut sum) = (Instant::now(), 0);
    loop {
        let dot = phone.dots[at.1 * phone.size.0 + at.0];
        let is_near = dot.to_be_bytes().iter().zip(color.to_be_bytes()).all(|(a, b)| a.abs_diff(b) < 12);
        if is_near {
            return (start.elapsed(), sum);
        }
        assert!(start.elapsed() < Duration::from_secs(5), "{dot:06x} 이지 {color:06x} 가 아니다");
        // 이미 그 색이면 묻지 않는다. 바뀌는 것이 없는 화면은 새 그림을 보내지 않는다
        phone.ask(true);
        sum += phone.draw();
    }
}

#[test]
#[ignore = "진짜 화면과 마우스를 쓴다"]
fn a_phone_watches_and_types_on_a_real_windows() {
    let desk = desk("desk-real");
    let eye = Eye::open(false).unwrap();
    println!("화면 {:?} 모니터 {:?} 바뀐 자리만 받는 길: {} 가림: {:?}", eye.size(), screen::displays(), eye.is_fast(), screen::cover());
    drop(eye);
    let stage = stage::open();
    stage.paint(stage::RED.0);
    let mut p = Phone::enter(&desk, &APP);
    let start = Instant::now();
    p.ask(false);
    println!("첫 그림 {} 점, {:?}", p.draw(), start.elapsed());
    keep(&p, "first");
    see(&mut p, (190, 140), stage::RED.1);
    stage.paint(stage::BLUE.0);
    let (took, sum) = see(&mut p, (190, 140), stage::BLUE.1);
    println!("색이 바뀐 것을 {took:?} 만에 봤고, 온 넓이는 화면의 {}%", sum * 100 / (p.size.0 * p.size.1));

    // 글: 한글과 그림 글자, 숫자와 빈칸, 줄바꿈
    point(&p, 300, 400, 1);
    point(&p, 300, 400, 0);
    until("마우스가 가리킨 곳에 있다", (300, 400), stage::mouse);
    for c in "한글 plop 123 똠방각하 😀!".chars() {
        let sym = if c.is_ascii() { c.into() } else { 0x0100_0000 | u32::from(c) };
        press(&p, sym, &[]);
    }
    press(&p, 0xff0d, &[]);
    until("글이 들어간다", "한글 plop 123 똠방각하 😀!\r\n".into(), || stage.text());
    p.ask(true);
    p.draw();
    keep(&p, "typed");

    // ⇧⌘↑ 로 모두 골라 ⌘C 로 베끼고, 폰의 글을 ⌘V 로 붙인다
    let copies = stage::copies();
    press(&p, 0xff52, &[0xffe1, 0xffeb]);
    press(&p, 'c'.into(), &[0xffeb]);
    until("베낀다", true, || stage::copies() != copies); // 먼저 읽으려 들면 그사이 클립보드가 잡혀 글칸이 베끼지 못한다
    until("베낀 글이 온다", Some("한글 plop 123 똠방각하 😀!\n".into()), crate::os::clipboard::read);
    assert!(crate::os::clipboard::write("폰에서\n온 글"));
    press(&p, 'v'.into(), &[0xffeb]);
    until("붙인 글이 들어간다", "폰에서\r\n온 글".into(), || stage.text());

    // 휠: 아래로 두 칸, 옆으로 한 칸
    for buttons in [16, 0, 16, 0, 64, 0] {
        point(&p, 300, 400, buttons);
    }
    until("휠이 돈다(옆, 위)", (120, -240), || stage.turned());
}

#[test]
#[ignore = "진짜 화면과 마우스를 쓴다"]
fn the_mouse_goes_to_the_very_dot() {
    let (width, height) = screen::size();
    for i in 0..60 {
        let at = (i * (width - 1) / 59, i * 7919 % height);
        screen::act(&[Act::To(at.0, at.1)]);
        until("마우스가 그 점에 간다", at, stage::mouse);
    }
}

#[test]
#[ignore = "진짜 화면과 마우스를 쓴다"]
fn both_ways_of_taking_the_picture_agree() {
    let stage = stage::open();
    stage.paint(stage::RED.0);
    for plain in [false, true] {
        let mut eye = Eye::open(plain).unwrap();
        let mut canvas = Canvas::default();
        canvas.resize(eye.size().0, eye.size().1);
        for color in [stage::RED, stage::BLUE, stage::RED] {
            stage.paint(color.0);
            let start = Instant::now();
            loop {
                if eye.wait(Duration::from_millis(50)).unwrap() {
                    canvas.draw(|put| eye.show(put));
                }
                if canvas.cut(&canvas::Area { x: 190, y: 140, width: 1, height: 1 }) == [color.1] {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(5), "plain {plain}: 색이 오지 않는다");
            }
            println!("통째로 {plain}, 빠른 길 {}: {:?}", eye.is_fast(), start.elapsed());
        }
    }
}

#[test]
#[ignore = "진짜 화면과 마우스를 쓴다"]
fn the_notice_for_a_locked_pc_can_be_read() {
    let size = (1920, 1080);
    let dots = screen::note(size, "PC 가 잠겨 있어요", "잠금은 PC 앞에서만 풀 수 있어요. 풀면 화면이 이어서 보여요.");
    assert!(dots.iter().any(|d| d & 0xff > 0xe0), "글이 적힌다");
    let (line, _) = pipe::pair();
    keep(&Phone::picture(line, size, dots), "locked");
}
