//! 문서 안의 오래된 미리보기 대신 지금 본문 첫 쪽을 그린다.
use resvg::{tiny_skia, usvg};
use rhwp::document_core::DocumentCore;

pub fn first(doc: &DocumentCore) -> Result<Vec<u8>, String> {
    let svg = doc.render_page_svg_native(0).map_err(|_| "첫 쪽을 읽지 못했어요")?;
    let mut opt = usvg::Options::default();
    // 문서가 가리키는 외부 파일을 읽지 않는다. 문서 안에 든 그림만 쓴다.
    opt.image_href_resolver.resolve_string = Box::new(|_, _| None);
    opt.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(&svg, &opt).map_err(|_| "첫 쪽 그림을 읽지 못했어요")?;
    let size = tree.size();
    let scale = 1800.0 / size.width().max(size.height());
    let w = (size.width() * scale).round() as u32;
    let h = (size.height() * scale).round() as u32;
    let mut image = tiny_skia::Pixmap::new(w, h).ok_or("용지 크기를 확인해 주세요")?;
    image.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut image.as_mut());
    image.encode_png().map_err(|_| "그림으로 저장하지 못했어요".into())
}
