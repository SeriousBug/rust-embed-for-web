use rust_embed_for_web::{EmbedableFile, RustEmbed};

#[derive(RustEmbed)]
#[folder = "examples/public"]
struct DefaultEmbed;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "gzip,br,uncompressed"]
struct GzipBrUncompressed;

#[cfg(feature = "compression-zstd")]
#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "gzip,br,zstd,uncompressed"]
struct AllFormats;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "gzip,br"]
struct GzipAndBr;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "gzip"]
struct OnlyGzip;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "br"]
struct OnlyBr;

#[cfg(feature = "compression-zstd")]
#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "zstd"]
struct OnlyZstd;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "gzip"]
#[format = "br"]
struct RepeatedAttributes;

#[derive(RustEmbed)]
#[folder = "examples/public"]
#[format = "uncompressed"]
struct OnlyUncompressed;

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

#[test]
fn contents_and_metadata_match_the_original_file() {
    assert_matches_the_original::<GzipBrUncompressed>();
    #[cfg(feature = "compression-zstd")]
    assert_matches_the_original::<AllFormats>();
    assert_matches_the_original::<GzipAndBr>();
    assert_matches_the_original::<OnlyGzip>();
    assert_matches_the_original::<OnlyBr>();
    #[cfg(feature = "compression-zstd")]
    assert_matches_the_original::<OnlyZstd>();
    assert_matches_the_original::<RepeatedAttributes>();
    assert_matches_the_original::<OnlyUncompressed>();
}

#[cfg(any(feature = "always-embed", not(debug_assertions)))]
mod embedded {
    use super::*;
    use rust_embed_for_web::{CompressedFile, EmbeddedFile};
    use std::borrow::Cow;

    fn assert_compressed_data_is_cached<T: RustEmbed<File = CompressedFile>>() {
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
    fn leaving_out_uncompressed_uses_the_cache() {
        assert_compressed_data_is_cached::<GzipAndBr>();
        assert_compressed_data_is_cached::<OnlyGzip>();
        assert_compressed_data_is_cached::<OnlyBr>();
        #[cfg(feature = "compression-zstd")]
        assert_compressed_data_is_cached::<OnlyZstd>();
        assert_compressed_data_is_cached::<RepeatedAttributes>();
    }

    #[test]
    fn disabled_formats_are_not_embedded() {
        let gzip = OnlyGzip::get("index.html").unwrap();
        assert!(gzip.data_gzip().is_some());
        assert!(gzip.data_br().is_none());
        assert!(gzip.data_zstd().is_none());

        let br = OnlyBr::get("index.html").unwrap();
        assert!(br.data_gzip().is_none());
        assert!(br.data_br().is_some());
        assert!(br.data_zstd().is_none());

        let gzip_and_br = GzipAndBr::get("index.html").unwrap();
        assert!(gzip_and_br.data_gzip().is_some());
        assert!(gzip_and_br.data_br().is_some());
        assert!(gzip_and_br.data_zstd().is_none());

        #[cfg(feature = "compression-zstd")]
        {
            let zstd = OnlyZstd::get("index.html").unwrap();
            assert!(zstd.data_gzip().is_none());
            assert!(zstd.data_br().is_none());
            assert!(zstd.data_zstd().is_some());
        }
    }

    #[test]
    fn repeated_attributes_union_their_formats() {
        let repeated = RepeatedAttributes::get("index.html").unwrap();
        let gzip_and_br = GzipAndBr::get("index.html").unwrap();
        assert_eq!(repeated.data_gzip(), gzip_and_br.data_gzip());
        assert_eq!(repeated.data_br(), gzip_and_br.data_br());
        assert!(repeated.data_zstd().is_none());
    }

    #[test]
    fn compressed_versions_match_the_default_embed() {
        for path in COMPRESSIBLE.iter().chain(&NOT_COMPRESSIBLE) {
            let file = GzipAndBr::get(path).unwrap();
            let default = DefaultEmbed::get(path).unwrap();
            assert_eq!(file.data_gzip().as_deref(), default.data_gzip());
            assert_eq!(file.data_br().as_deref(), default.data_br());
            #[cfg(feature = "compression-zstd")]
            {
                let file = AllFormats::get(path).unwrap();
                assert_eq!(file.data_zstd(), default.data_zstd());
            }
        }
    }

    #[test]
    fn uncompressed_only_embeds_static_data() {
        let file: EmbeddedFile = OnlyUncompressed::get("index.html").unwrap();
        let data: &'static [u8] = file.data();
        assert!(data.starts_with(b"<!DOCTYPE html>"));
        assert!(file.data_gzip().is_none());
        assert!(file.data_br().is_none());
        assert!(file.data_zstd().is_none());
    }
}
