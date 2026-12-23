//! 보기 결과로 놓을 파일들: 엑셀, 워드, PDF, 묶음, 소리, 영상. 꼭 필요한 것만 담은 가장 작은 꼴이다.
use crate::paint;
use plop_core::result::page::escape;
use std::io::{Cursor, Write};
use zip::write::{SimpleFileOptions, ZipWriter};

/// 이름과 내용을 한 묶음으로.
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    for (name, data) in files {
        let put = z.start_file(*name, SimpleFileOptions::default()).map(|_| z.write_all(data));
        assert!(matches!(put, Ok(Ok(()))), "메모리에 묶기");
    }
    z.finish().map(Cursor::into_inner).unwrap_or_default()
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn office(kind: &str, main: &str, body: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let types = format!(
        "{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/{main}\" ContentType=\"application/vnd.openxmlformats-officedocument.{kind}.main+xml\"/>{}</Types>",
        if more.is_empty() { "" } else { "<Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>" }
    );
    let rels = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"{main}\"/></Relationships>");
    let mut files = vec![("[Content_Types].xml", types.as_bytes()), ("_rels/.rels", rels.as_bytes()), (main, body.as_bytes())];
    files.extend(more.iter().map(|(n, d)| (*n, d.as_bytes())));
    zip(&files)
}

/// 표 하나짜리 엑셀. 숫자로 읽히는 칸은 숫자로 넣는다.
pub fn xlsx(sheet: &str, rows: &[Vec<String>]) -> Vec<u8> {
    let cell = |v: &String| match v.replace(',', "").parse::<f64>() {
        Ok(n) => format!("<c><v>{n}</v></c>"),
        Err(_) => format!("<c t=\"inlineStr\"><is><t>{}</t></is></c>", escape(v)),
    };
    let rows: String = rows.iter().map(|r| format!("<row>{}</row>", r.iter().map(cell).collect::<String>())).collect();
    let ns = "xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"";
    let book = format!("{HEAD}<workbook {ns} xmlns:r=\"{REL}\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>", escape(sheet));
    let link = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>");
    let page = format!("{HEAD}<worksheet {ns}><sheetData>{rows}</sheetData></worksheet>");
    office("spreadsheetml.sheet", "xl/workbook.xml", &book, &[("xl/_rels/workbook.xml.rels", &link), ("xl/worksheets/sheet1.xml", &page)])
}

/// 문단만 있는 워드 글. 첫 줄은 큰 글씨다.
pub fn docx(lines: &[&str]) -> Vec<u8> {
    let para = |(i, l): (usize, &&str)| {
        let big = if i == 0 { "<w:rPr><w:b/><w:sz w:val=\"36\"/></w:rPr>" } else { "" };
        format!("<w:p><w:r>{big}<w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", escape(l))
    };
    let body: String = lines.iter().enumerate().map(para).collect();
    let doc = format!("{HEAD}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}</w:body></w:document>");
    office("wordprocessingml.document", "word/document.xml", &doc, &[])
}

/// 한 쪽짜리 PDF. 글꼴은 싣지 않고 보는 쪽의 한글 글꼴을 쓴다.
pub fn pdf(lines: &[&str]) -> Vec<u8> {
    let latin = lines.iter().all(|l| l.is_ascii());
    let hex = |s: &str| s.encode_utf16().map(|u| if latin { format!("{u:02X}") } else { format!("{u:04X}") }).collect::<String>();
    let mut text = String::from("BT /F1 20 Tf 64 760 Td 30 TL ");
    for (i, l) in lines.iter().enumerate() {
        text += &format!("{}<{}> Tj T* ", if i == 1 { "/F1 12 Tf 22 TL " } else { "" }, hex(l));
    }
    text += "ET";
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 5 0 R>>>>/Contents 4 0 R>>".into(),
        format!("<</Length {}>>stream\n{text}\nendstream", text.len()),
        if latin { "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>" } else { "<</Type/Font/Subtype/Type0/BaseFont/HYGothic-Medium/Encoding/UniKS-UCS2-H/DescendantFonts[6 0 R]>>" }.into(),
        "<</Type/Font/Subtype/CIDFontType0/BaseFont/HYGothic-Medium/CIDSystemInfo<</Registry(Adobe)/Ordering(Korea1)/Supplement 1>>/DW 1000/W[1[500]]/FontDescriptor 7 0 R>>".into(),
        "<</Type/FontDescriptor/FontName/HYGothic-Medium/Flags 6/FontBBox[0 -200 1000 900]/ItalicAngle 0/Ascent 880/Descent -120/CapHeight 700/StemV 80>>".into(),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut at = vec![];
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let end = out.len();
    out += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    at.iter().for_each(|a| out += &format!("{a:010} 00000 n \n"));
    out += &format!("trailer<</Size {}/Root 1 0 R>>\nstartxref\n{end}\n%%EOF\n", objects.len() + 1);
    out.into_bytes()
}

/// 종소리 두 번(16비트, 22050Hz).
pub fn chime() -> Vec<u8> {
    const RATE: u32 = 22_050;
    let tone = |t: f32, at: f32, hz: f32| if t < at { 0.0 } else { (-(t - at) * 5.0).exp() * ((t - at) * hz * std::f32::consts::TAU).sin() };
    let data: Vec<u8> = (0..RATE * 2)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32;
            let v = tone(t, 0.0, 880.0) + 0.4 * tone(t, 0.0, 1760.0) + tone(t, 0.28, 1174.7) + 0.4 * tone(t, 0.28, 2349.3);
            ((v * 9000.0) as i16).to_le_bytes()
        })
        .collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    for v in [16, 1 | 1 << 16, RATE, RATE * 2, 2 | 16 << 16] {
        out.extend(v.to_le_bytes());
    }
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// 바다에 해가 지는 짧은 영상. 화면 한 장씩을 JPEG 로 넣은 QuickTime 이라 만드는 도구가 필요 없다.
pub fn movie() -> Vec<u8> {
    const W: u16 = 480;
    const H: u16 = 270;
    const FPS: u32 = 12;
    const N: u32 = 48;
    let frame = |i: u32| paint::sea(W.into(), H.into(), i as f32 / N as f32).jpeg(78);
    let frames: Vec<Vec<u8>> = std::thread::scope(|s| {
        // 코어마다 이어진 몇 장씩 그린다
        let hands: Vec<_> = (0..4).map(|h| s.spawn(move || (h * N / 4..(h + 1) * N / 4).map(frame).collect::<Vec<_>>())).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut data = vec![];
    frames.iter().for_each(|f| data.extend(f));
    let be = |vs: &[u32]| vs.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    let size = u32::from(W) << 16;
    let whole = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];
    let mvhd = atom("mvhd", &[be(&[0, 0, 0, FPS, N, 0x10000, 0x0100_0000, 0, 0]), be(&whole), be(&[0, 0, 0, 0, 0, 0, 2])]);
    let tkhd = atom("tkhd", &[be(&[7, 0, 0, 1, 0, N, 0, 0, 0, 0]), be(&whole), be(&[size, u32::from(H) << 16])]);
    let mdhd = atom("mdhd", &[be(&[0, 0, 0, FPS, N, 0])]);
    let named = |of: &[u8; 4], kind: &[u8; 4]| atom("hdlr", &[be(&[0]), of.to_vec(), kind.to_vec(), be(&[0, 0, 0]), vec![0]]);
    let dinf = atom("dinf", &[atom("dref", &[be(&[0, 1]), atom("alis", &[be(&[1])])])]);
    let mut look = vec![0; 6];
    look.extend([0, 1]);
    look.extend(be(&[0, 0, 0, 512]));
    look.extend([W.to_be_bytes(), H.to_be_bytes()].concat());
    look.extend(be(&[0x48_0000, 0x48_0000, 0]));
    look.extend([0, 1]);
    look.extend([0; 32]);
    look.extend([0, 24, 0xff, 0xff]);
    let stsd = atom("stsd", &[be(&[0, 1]), atom("jpeg", &[look])]);
    let sizes: Vec<u32> = frames.iter().map(|f| f.len() as u32).collect();
    let table = |first: u32| {
        let stbl = atom(
            "stbl",
            &[
                stsd.clone(),
                atom("stts", &[be(&[0, 1, N, 1])]),
                atom("stsc", &[be(&[0, 1, 1, N, 1])]),
                atom("stsz", &[be(&[0, 0, N]), be(&sizes)]),
                atom("stco", &[be(&[0, 1, first])]),
            ],
        );
        let minf = atom("minf", &[atom("vmhd", &[be(&[1, 0, 0])]), named(b"dhlr", b"alis"), dinf.clone(), stbl]);
        atom("moov", &[mvhd.clone(), atom("trak", &[tkhd.clone(), atom("mdia", &[mdhd.clone(), named(b"mhlr", b"vide"), minf])])])
    };
    let ftyp = atom("ftyp", &[b"qt  ".to_vec(), be(&[0x2005_0300]), b"qt  ".to_vec()]);
    // 표가 앞에 와야 받는 동안에도 틀 수 있다. 표의 길이는 자리 값과 상관없이 같다
    let first = (ftyp.len() + table(0).len() + 8) as u32;
    [ftyp, table(first), atom("mdat", &[data])].concat()
}

fn atom(kind: &str, parts: &[Vec<u8>]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = (body.len() as u32 + 8).to_be_bytes().to_vec();
    out.extend(kind.as_bytes());
    out.extend(body);
    out
}
