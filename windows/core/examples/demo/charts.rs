//! 글이 들어가는 그림(SVG): 막대그래프와 흐름 설명.
use plop_core::result::page::escape;

const FONT: &str = "font-family=\"-apple-system,'Apple SD Gothic Neo','Malgun Gothic','Noto Sans KR',sans-serif\"";

/// 가로 막대그래프. (이름, 값, 옆에 적을 말)
pub fn bars(title: &str, rows: &[(&str, f64, &str)]) -> String {
    let most = rows.iter().map(|r| r.1).fold(1.0, f64::max);
    let high = 84 + rows.len() * 46;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 760 {high}\" width=\"760\" height=\"{high}\" {FONT}><rect width=\"760\" height=\"{high}\" fill=\"#fff\"/><text x=\"28\" y=\"44\" font-size=\"21\" font-weight=\"600\" fill=\"#22262b\">{}</text>", escape(title));
    for (i, (name, value, say)) in rows.iter().enumerate() {
        let (y, wide) = (72 + i * 46, value / most * 430.0);
        s += &format!("<text x=\"140\" y=\"{}\" font-size=\"15\" text-anchor=\"end\" fill=\"#4b5158\">{}</text><rect x=\"154\" y=\"{y}\" width=\"{wide:.0}\" height=\"26\" rx=\"4\" fill=\"#3b7a78\"/><text x=\"{:.0}\" y=\"{}\" font-size=\"14\" fill=\"#22262b\">{}</text>", y + 18, escape(name), wide + 166.0, y + 18, escape(say));
    }
    s + "</svg>"
}

/// 왼쪽에서 오른쪽으로 가는 네모들과 그 밑의 한 줄.
pub fn steps(title: &str, rows: &[(&str, &str)]) -> String {
    let wide = 40 + rows.len() * 196;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {wide} 230\" width=\"{wide}\" height=\"230\" {FONT}><rect width=\"{wide}\" height=\"230\" fill=\"#fff\"/><text x=\"28\" y=\"44\" font-size=\"20\" font-weight=\"600\" fill=\"#22262b\">{}</text>", escape(title));
    for (i, (name, say)) in rows.iter().enumerate() {
        let x = 28 + i * 196;
        if i > 0 {
            s += &format!("<path d=\"M{} 116h26m-7 -6l7 6l-7 6\" fill=\"none\" stroke=\"#8a9199\" stroke-width=\"2\"/>", x - 29);
        }
        s += &format!("<rect x=\"{x}\" y=\"78\" width=\"160\" height=\"76\" rx=\"12\" fill=\"#eef4f3\" stroke=\"#3b7a78\"/><text x=\"{}\" y=\"122\" font-size=\"16\" font-weight=\"600\" text-anchor=\"middle\" fill=\"#1f3f3e\">{}</text><text x=\"{}\" y=\"184\" font-size=\"13\" text-anchor=\"middle\" fill=\"#5b626a\">{}</text>", x + 80, escape(name), x + 80, escape(say));
    }
    s + "</svg>"
}
