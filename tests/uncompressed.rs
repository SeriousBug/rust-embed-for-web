use rust_embed_for_web::{EmbedableFile, RustEmbed};

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[uncompressed = false]
struct CompressedOnly;

#[derive(RustEmbed)]
#[folder = "examples/public"]
struct DefaultEmbed;

const COMPRESSIBLE: [&str; 2] = ["index.html", "main.css"];
const NOT_COMPRESSIBLE: [&str; 3] = ["images/doc.txt", "images/flower.jpg", "images/llama.png"];

fn read_fixture(path: &str) -> Vec<u8> {
    std::fs::read(format!("examples/public/{path}")).unwrap()
}

// These run on both the dynamic and embedded code paths.

#[test]
fn contents_and_metadata_match_the_original_file() {
    for path in COMPRESSIBLE.iter().chain(&NOT_COMPRESSIBLE) {
        let file = CompressedOnly::get(path).unwrap();
        let default = DefaultEmbed::get(path).unwrap();
        let data = file.data();
        let data: &[u8] = data.as_ref();
        assert!(
            data == read_fixture(path),
            "{} has different contents",
            path
        );
        assert_eq!(file.name(), default.name());
        assert_eq!(file.hash(), default.hash());
        assert_eq!(file.etag(), default.etag());
        assert_eq!(file.mime_type(), default.mime_type());
        assert_eq!(file.last_modified(), default.last_modified());
        assert_eq!(
            file.last_modified_timestamp(),
            default.last_modified_timestamp()
        );
    }
}

#[test]
fn missing_files_are_not_found() {
    assert!(CompressedOnly::get("missing.html").is_none());
}

#[cfg(any(feature = "always-embed", not(debug_assertions)))]
mod embedded {
    use super::*;
    use flate2::read::GzDecoder;
    use rust_embed_for_web::{CompressedFile, EmbeddedFile};
    use std::{borrow::Cow, io::Read};

    #[test]
    fn uncompressed_copy_is_dropped_for_compressible_files() {
        for path in COMPRESSIBLE {
            let file: CompressedFile = CompressedOnly::get(path).unwrap();
            assert!(matches!(file.data(), Cow::Owned(_)), "{}", path);

            let data_gzip = file.data_gzip().unwrap();
            assert!(matches!(data_gzip, Cow::Borrowed(_)), "{}", path);
            let mut decompressed = Vec::new();
            GzDecoder::new(data_gzip.as_ref())
                .read_to_end(&mut decompressed)
                .unwrap();
            assert_eq!(decompressed, read_fixture(path));
        }
    }

    #[test]
    fn poorly_compressible_files_are_embedded_as_is() {
        for path in NOT_COMPRESSIBLE {
            let file: CompressedFile = CompressedOnly::get(path).unwrap();
            assert!(file.data_gzip().is_none(), "{}", path);
            assert!(matches!(file.data(), Cow::Borrowed(_)), "{}", path);
        }
    }

    #[test]
    fn compressed_versions_match_the_default_embed() {
        for path in COMPRESSIBLE.iter().chain(&NOT_COMPRESSIBLE) {
            let file = CompressedOnly::get(path).unwrap();
            let default = DefaultEmbed::get(path).unwrap();
            assert_eq!(file.data_gzip().as_deref(), default.data_gzip());
            assert_eq!(file.data_br().as_deref(), default.data_br());
            assert_eq!(file.data_zstd().as_deref(), default.data_zstd());
        }
    }

    #[test]
    fn default_embed_keeps_static_uncompressed_data() {
        let file: EmbeddedFile = DefaultEmbed::get("index.html").unwrap();
        let data: &'static [u8] = file.data();
        assert_eq!(data, read_fixture("index.html"));
    }
}
