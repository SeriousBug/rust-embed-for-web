use super::common::EmbedableFile;
use brotli_decompressor::BrotliDecompress;
use flate2::bufread::GzDecoder;
use std::{borrow::Cow, fmt::Debug, io::Read, sync::OnceLock};

/// A file embedded into the binary without its uncompressed copy, for embeds
/// with the `#[uncompressed = false]` attribute.
///
/// Files that don't compress well are still embedded uncompressed. For all other
/// files, the first call to `data` decompresses one of the compressed versions
/// and caches the result, and later calls return the cached data.
#[derive(Clone, Copy)]
pub struct CompressedFile {
    name: &'static str,
    /// `None` if only the compressed versions are embedded.
    data: Option<&'static [u8]>,
    data_gzip: Option<&'static [u8]>,
    data_br: Option<&'static [u8]>,
    data_zstd: Option<&'static [u8]>,
    hash: &'static str,
    etag: &'static str,
    last_modified: Option<&'static str>,
    last_modified_timestamp: Option<i64>,
    mime_type: Option<&'static str>,
    cache: &'static OnceLock<Vec<u8>>,
}

impl EmbedableFile for CompressedFile {
    type Data = Cow<'static, [u8]>;
    type Meta = &'static str;

    fn name(&self) -> Self::Meta {
        self.name
    }

    fn data(&self) -> Self::Data {
        match self.data {
            Some(data) => Cow::Borrowed(data),
            None => {
                let cache: &'static OnceLock<Vec<u8>> = self.cache;
                let data: &'static [u8] = cache.get_or_init(|| self.decompress()).as_slice();
                Cow::Borrowed(data)
            }
        }
    }

    fn data_gzip(&self) -> Option<Self::Data> {
        self.data_gzip.map(Cow::Borrowed)
    }

    fn data_br(&self) -> Option<Self::Data> {
        self.data_br.map(Cow::Borrowed)
    }

    fn data_zstd(&self) -> Option<Self::Data> {
        self.data_zstd.map(Cow::Borrowed)
    }

    fn last_modified(&self) -> Option<Self::Meta> {
        self.last_modified
    }

    fn last_modified_timestamp(&self) -> Option<i64> {
        self.last_modified_timestamp
    }

    fn hash(&self) -> Self::Meta {
        self.hash
    }

    fn etag(&self) -> Self::Meta {
        self.etag
    }

    fn mime_type(&self) -> Option<Self::Meta> {
        self.mime_type
    }
}

impl CompressedFile {
    // Tries the formats from the fastest to the slowest one to decompress.
    fn decompress(&self) -> Vec<u8> {
        #[cfg(feature = "compression-zstd")]
        if let Some(data_zstd) = self.data_zstd {
            return zstd::decode_all(data_zstd).expect("Failed to decompress zstd data");
        }
        let mut data = Vec::new();
        if let Some(data_gzip) = self.data_gzip {
            GzDecoder::new(data_gzip)
                .read_to_end(&mut data)
                .expect("Failed to decompress gzip data");
        } else {
            let mut data_br = self
                .data_br
                .expect("A file without uncompressed data must have compressed data");
            BrotliDecompress(&mut data_br, &mut data).expect("Failed to decompress br data");
        }
        data
    }

    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    /// This is used internally in derived code to create embedded file objects.
    /// You don't want to manually use this function!
    pub const fn __internal_make(
        // Keep the order of these parameters the same as in `EmbeddedFile`, the
        // derived code makes the same call for both.
        name: &'static str,
        data: Option<&'static [u8]>,
        data_gzip: Option<&'static [u8]>,
        data_br: Option<&'static [u8]>,
        data_zstd: Option<&'static [u8]>,
        hash: &'static str,
        etag: &'static str,
        last_modified: Option<&'static str>,
        last_modified_timestamp: Option<i64>,
        mime_type: Option<&'static str>,
        cache: &'static OnceLock<Vec<u8>>,
    ) -> CompressedFile {
        CompressedFile {
            name,
            data,
            data_gzip,
            data_br,
            data_zstd,
            hash,
            etag,
            last_modified,
            last_modified_timestamp,
            mime_type,
            cache,
        }
    }
}

impl Debug for CompressedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompressedFile")
            .field("name", &self.name)
            .field("hash", &self.hash)
            .field("last_modified", &self.last_modified())
            .field("mime_type", &self.mime_type)
            .finish()
    }
}

impl PartialEq for CompressedFile {
    fn eq(&self, other: &Self) -> bool {
        self.hash.eq(other.hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use std::io::Write;

    fn make_file(hash: &'static str) -> CompressedFile {
        static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
        CompressedFile::__internal_make(
            "index.html",
            Some(b"data"),
            Some(b"gzip"),
            Some(b"br"),
            Some(b"zstd"),
            hash,
            "etag",
            Some("last modified"),
            Some(1),
            Some("text/html"),
            &CACHE,
        )
    }

    #[test]
    fn fields_are_in_the_right_order() {
        let file = make_file("hash");
        assert_eq!(file.name(), "index.html");
        assert_eq!(file.data().as_ref(), b"data");
        assert_eq!(file.data_gzip().unwrap().as_ref(), b"gzip");
        assert_eq!(file.data_br().unwrap().as_ref(), b"br");
        assert_eq!(file.data_zstd().unwrap().as_ref(), b"zstd");
        assert_eq!(file.hash(), "hash");
        assert_eq!(file.etag(), "etag");
        assert_eq!(file.last_modified(), Some("last modified"));
        assert_eq!(file.last_modified_timestamp(), Some(1));
        assert_eq!(file.mime_type(), Some("text/html"));
    }

    #[test]
    fn files_are_compared_by_hash() {
        assert_eq!(make_file("hash"), make_file("hash"));
        assert_ne!(make_file("hash"), make_file("other hash"));
    }

    #[test]
    fn debug_output_leaves_out_the_contents() {
        let debug = format!("{:?}", make_file("hash"));
        assert!(debug.contains("index.html"), "{}", debug);
        assert!(!debug.contains("data"), "{}", debug);
    }

    #[test]
    fn decompressed_data_is_cached() {
        static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
        let mut compressed = Vec::new();
        let mut encoder = GzEncoder::new(&mut compressed, Compression::default());
        encoder.write_all(b"the original data").unwrap();
        encoder.finish().unwrap();
        let compressed: &'static [u8] = Box::leak(compressed.into_boxed_slice());

        let file = CompressedFile::__internal_make(
            "index.html",
            None,
            Some(compressed),
            None,
            None,
            "hash",
            "etag",
            None,
            None,
            Some("text/html"),
            &CACHE,
        );

        let first = file.data();
        let second = file.data();
        assert_eq!(first.as_ref(), b"the original data");
        assert_eq!(second.as_ref(), b"the original data");
        match (&first, &second) {
            (Cow::Borrowed(a), Cow::Borrowed(b)) => assert_eq!(a.as_ptr(), b.as_ptr()),
            _ => panic!("decompressed data should be borrowed from the cache"),
        }
    }
}
