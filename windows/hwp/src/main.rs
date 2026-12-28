//! 한글 문서의 양식을 유지하며 문구를 바꾼다. rhwp(MIT)로 본문을 읽고 쪽마다 그린다.
//!
//!   plop-hwp text <원본>   쪽마다 본문을 읽는다
//!   plop-hwp fill <원본> <새 파일>   표준 입력으로 [["원문","새 문구"], …]를 받는다
//!   plop-hwp cover <문서> <폴더> 1   첫 쪽을 first.png로 적는다
//!   plop-hwp svg <문서> <폴더> <쪽 수>   폴더에 r000.svg, r001.svg … 를 적고 "pages <모두 몇 쪽>" 을 말한다
//!   plop-hwp pdf <문서> <폴더> <쪽 수>   폴더에 preview.pdf 를 적고 똑같이 말한다
//!
//! plop 과 따로 도는 까닭: 문서는 남이 만든 것이라 읽다가 멈추거나 꺼질 수 있다. 그래도 plop 은 멀쩡해야 한다.
mod cover;
mod form;

use rhwp::document_core::DocumentCore;
use std::path::Path;
use std::process::ExitCode;

/// 표 안의 표가 깊은 문서도 읽게 넉넉히.
const STACK: usize = 256 * 1024 * 1024;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let work = std::thread::Builder::new().stack_size(STACK).spawn(move || run(&args));
    match work.map(|w| w.join()) {
        Ok(Ok(Ok(all))) => {
            if all > 0 {
                println!("pages {all}");
            }
            ExitCode::SUCCESS
        }
        Ok(Ok(Err(why))) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
        _ => ExitCode::FAILURE,
    }
}

/// 그리고 나서 모두 몇 쪽인지.
fn run(args: &[String]) -> Result<u32, String> {
    match args {
        [how, src] if how == "text" => {
            form::show(src).map_err(|e| e.to_string())?;
            return Ok(0);
        }
        [how, src, dest] if how == "fill" => {
            return form::fill(src, dest, std::io::stdin().lock()).map_err(|e| e.to_string());
        }
        _ => {}
    }
    let [how, doc, to, most] = args else { return Err("plop-hwp svg|pdf|cover <문서> <폴더> <쪽 수>".into()) };
    let most: u32 = most.parse().map_err(|_| "쪽 수가 숫자가 아니에요")?;
    let bytes = std::fs::read(doc).map_err(|e| format!("문서를 열지 못했어요: {e}"))?;
    let doc = DocumentCore::from_bytes(&bytes).map_err(|e| format!("문서를 읽지 못했어요: {e}"))?;
    let all = doc.page_count();
    let pages = 0..all.min(most);
    match how.as_str() {
        "cover" => write(&Path::new(to).join("first.png"), &cover::first(&doc)?)?,
        "svg" => pictures(&doc, pages, Path::new(to))?,
        "pdf" => {
            let pdf = doc.render_pages_pdf_native(&pages.collect::<Vec<_>>()).map_err(|e| e.to_string())?;
            write(&Path::new(to).join("preview.pdf"), &pdf)?;
        }
        _ => return Err("svg, pdf 또는 cover를 선택해 주세요".into()),
    }
    Ok(all)
}

/// 그리지 못한 쪽은 건너뛴다. 한 쪽도 그리지 못했을 때만 안 된 것이다.
fn pictures(doc: &DocumentCore, pages: std::ops::Range<u32>, to: &Path) -> Result<(), String> {
    let (mut drawn, mut why) = (0, String::from("쪽이 없어요"));
    for n in pages {
        match doc.render_page_svg_native(n) {
            Ok(svg) => {
                write(&to.join(format!("r{n:03}.svg")), svg.as_bytes())?;
                drawn += 1;
            }
            Err(e) => why = e.to_string(),
        }
    }
    if drawn == 0 {
        Err(why)
    } else {
        Ok(())
    }
}

fn write(at: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(at, bytes).map_err(|e| format!("그림을 적지 못했어요: {e}"))
}

#[cfg(test)]
mod tests;
