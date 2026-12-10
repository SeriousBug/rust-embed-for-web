use flate2::read::GzDecoder;
use rust_embed_for_web::{EmbedableFile, RustEmbed};
use std::io::Read;

#[derive(RustEmbed)]
#[folder = "examples/public/"]
struct Embed;

fn assert_roundtrip(path: &str) {
    let expected = std::fs::read(format!("examples/public/{path}")).unwrap();
    let file = Embed::get(path).unwrap();
    assert_eq!(file.data(), expected.as_slice());
    if let Some(gz) = file.data_gzip() {
        let mut out = Vec::new();
        GzDecoder::new(gz).read_to_end(&mut out).unwrap();
        assert_eq!(out, expected);
    }
}

#[test]
fn binary_files_roundtrip_exactly() {
    assert_roundtrip("images/flower.jpg");
    assert_roundtrip("images/llama.png");
}

#[test]
fn text_files_roundtrip_exactly() {
    assert_roundtrip("index.html");
    assert_roundtrip("images/doc.txt");
}
