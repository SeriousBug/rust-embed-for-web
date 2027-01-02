use rust_embed_for_web::{EmbedableFile, RustEmbed};

#[derive(RustEmbed)]
#[folder = "examples/public"]
struct DefaultEmbed;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[uncompressed = false]
struct AllFormats;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[uncompressed = false]
#[br = false]
#[zstd = false]
struct OnlyGzip;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[uncompressed = false]
#[gzip = false]
#[zstd = false]
struct OnlyBr;

#[cfg(feature = "compression-zstd")]
#[derive(RustEmbed)]
#[folder = "examples/public"]
#[uncompressed = false]
#[gzip = false]
#[br = false]
struct OnlyZstd;

const COMPRESSIBLE: [&str; 2] = ["index.html", "main.css"];
const NOT_COMPRESSIBLE: [&str; 3] = ["images/doc.txt", "images/flower.jpg", "images/llama.png"];

fn metadata<T: EmbedableFile>(file: T) -> [Option<String>; 5] {
    let text = |v: T::Meta| v.as_ref().to_string();
    [
        Some(text(file.name())),
        Some(text(file.hash())),
        Some(text(file.etag())),
        file.last_modified().map(text),
        file.mime_type().map(text),
    ]
}

fn assert_matches_the_original<T: RustEmbed>() {
    for path in COMPRESSIBLE.iter().chain(&NOT_COMPRESSIBLE) {
        let data = T::get(path).unwrap().data();
        let expected = std::fs::read(format!("examples/public/{path}")).unwrap();
        assert!(data.as_ref() == expected, "{} is different", path);
        assert_eq!(
            metadata(T::get(path).unwrap()),
            metadata(DefaultEmbed::get(path).unwrap())
        );
    }
}

// This runs on both the dynamic and embedded code paths.
#[test]
fn contents_and_metadata_match_the_original_file() {
    assert_matches_the_original::<AllFormats>();
    assert_matches_the_original::<OnlyGzip>();
    assert_matches_the_original::<OnlyBr>();
    #[cfg(feature = "compression-zstd")]
    assert_matches_the_original::<OnlyZstd>();
}

#[cfg(any(feature = "always-embed", not(debug_assertions)))]
mod embedded {
    use super::*;
    use rust_embed_for_web::{CompressedFile, EmbeddedFile};
    use std::borrow::Cow;

    fn assert_uncompressed_copy_is_dropped<T: RustEmbed<File = CompressedFile>>() {
        for path in COMPRESSIBLE {
            let first = T::get(path).unwrap().data();
            let second = T::get(path).unwrap().data();
            match (&first, &second) {
                (Cow::Borrowed(first), Cow::Borrowed(second)) => {
                    assert_eq!(first.as_ptr(), second.as_ptr(), "{} is not cached", path);
                }
                _ => panic!("{} should be decompressed from the cache", path),
            }
        }
        // These have no compressed version, so they are embedded as is.
        for path in NOT_COMPRESSIBLE {
            let data = T::get(path).unwrap().data();
            assert!(matches!(data, Cow::Borrowed(_)), "{}", path);
        }
    }

    #[test]
    fn uncompressed_copy_is_dropped_with_any_format() {
        assert_uncompressed_copy_is_dropped::<AllFormats>();
        assert_uncompressed_copy_is_dropped::<OnlyGzip>();
        assert_uncompressed_copy_is_dropped::<OnlyBr>();
        #[cfg(feature = "compression-zstd")]
        assert_uncompressed_copy_is_dropped::<OnlyZstd>();
    }

    #[test]
    fn compressed_versions_match_the_default_embed() {
        for path in COMPRESSIBLE.iter().chain(&NOT_COMPRESSIBLE) {
            let file = AllFormats::get(path).unwrap();
            let default = DefaultEmbed::get(path).unwrap();
            assert_eq!(file.data_gzip().as_deref(), default.data_gzip());
            assert_eq!(file.data_br().as_deref(), default.data_br());
            assert_eq!(file.data_zstd().as_deref(), default.data_zstd());
        }
    }

    #[test]
    fn disabled_formats_are_not_embedded() {
        let gzip = OnlyGzip::get("index.html").unwrap();
        assert!(gzip.data_gzip().is_some() && gzip.data_br().is_none());
        let br = OnlyBr::get("index.html").unwrap();
        assert!(br.data_br().is_some() && br.data_gzip().is_none());
    }

    #[test]
    fn default_embed_keeps_static_uncompressed_data() {
        let file: EmbeddedFile = DefaultEmbed::get("index.html").unwrap();
        let data: &'static [u8] = file.data();
        assert!(data.starts_with(b"<!DOCTYPE html>"));
    }
}
