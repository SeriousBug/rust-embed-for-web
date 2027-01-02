#[cfg(feature = "include-exclude")]
use globset::{Glob, GlobMatcher};

/// A format that a file can be embedded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gzip,
    Br,
    Zstd,
    Uncompressed,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Gzip, Format::Br, Format::Zstd, Format::Uncompressed];

    /// Parse a format name as used in the `format` attribute.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "gzip" => Some(Format::Gzip),
            "br" => Some(Format::Br),
            "zstd" => Some(Format::Zstd),
            "uncompressed" => Some(Format::Uncompressed),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::Gzip => "gzip",
            Format::Br => "br",
            Format::Zstd => "zstd",
            Format::Uncompressed => "uncompressed",
        }
    }
}

#[derive(Debug)]
pub struct Config {
    #[cfg(feature = "include-exclude")]
    include: Vec<GlobMatcher>,
    #[cfg(feature = "include-exclude")]
    exclude: Vec<GlobMatcher>,
    gzip: bool,
    br: bool,
    zstd: bool,
    allow_missing: bool,
    mtime: bool,
    uncompressed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            #[cfg(feature = "include-exclude")]
            include: vec![],
            #[cfg(feature = "include-exclude")]
            exclude: vec![],
            gzip: true,
            br: true,
            #[cfg(feature = "compression-zstd")]
            zstd: true,
            #[cfg(not(feature = "compression-zstd"))]
            zstd: false,
            allow_missing: false,
            mtime: true,
            uncompressed: true,
        }
    }
}

impl Config {
    pub fn new() -> Self {
        Self::default()
    }

    // Builder functions
    #[cfg(feature = "include-exclude")]
    pub fn add_include(&mut self, pattern: String) {
        self.include.push(
            Glob::new(&pattern)
                .expect("Failed to parse glob pattern for include")
                .compile_matcher(),
        );
    }

    #[cfg(feature = "include-exclude")]
    pub fn add_exclude(&mut self, pattern: String) {
        self.exclude.push(
            Glob::new(&pattern)
                .expect("Failed to parse glob pattern for exclude")
                .compile_matcher(),
        );
    }

    /// Replace the formats embedded for each file.
    ///
    /// Formats that are not listed are dropped.
    pub fn set_format(&mut self, formats: &[Format]) {
        self.gzip = formats.contains(&Format::Gzip);
        self.br = formats.contains(&Format::Br);
        self.zstd = formats.contains(&Format::Zstd);
        self.uncompressed = formats.contains(&Format::Uncompressed);
    }

    /// Deprecated: use `set_format` instead.
    pub fn set_gzip(&mut self, status: bool) {
        self.gzip = status;
    }

    /// Deprecated: use `set_format` instead.
    pub fn set_br(&mut self, status: bool) {
        self.br = status;
    }

    /// Enable or disable zstd compression for embedded files.
    ///
    /// Deprecated: use `set_format` instead.
    pub fn set_zstd(&mut self, status: bool) {
        self.zstd = status;
    }

    /// Allow the embedded folder to be missing at compile time.
    ///
    /// When enabled, a folder that does not exist produces an empty asset set
    /// instead of a build error.
    pub fn set_allow_missing(&mut self, status: bool) {
        self.allow_missing = status;
    }

    pub fn set_mtime(&mut self, status: bool) {
        self.mtime = status;
    }

    /// Deprecated: use `set_format` instead.
    pub fn set_uncompressed(&mut self, status: bool) {
        self.uncompressed = status;
    }

    #[cfg(feature = "include-exclude")]
    pub fn get_includes(&self) -> &Vec<GlobMatcher> {
        &self.include
    }

    #[cfg(feature = "include-exclude")]
    pub fn get_excludes(&self) -> &Vec<GlobMatcher> {
        &self.exclude
    }

    /// Check if a file at some path should be included based on this config.
    ///
    /// When deciding, includes always have priority over excludes. That means
    /// you typically will list paths you want excluded, then add includes to
    /// make an exception for some subset of files.
    #[allow(unused_variables)]
    pub fn should_include(&self, path: &str) -> bool {
        #[cfg(feature = "include-exclude")]
        {
            // Includes have priority.
            self.include
            .iter()
            .any(|include| include.is_match(path))
            // If not, then we check if the file has been excluded. Any file
            // that is not explicitly excluded will be 
            || !self
                .exclude
                .iter()
                .any(|exclude| exclude.is_match(path))
        }
        #[cfg(not(feature = "include-exclude"))]
        {
            true
        }
    }

    pub fn should_gzip(&self) -> bool {
        self.gzip
    }

    pub fn should_br(&self) -> bool {
        self.br
    }

    /// Check if zstd compression should be used for embedded files.
    ///
    /// Returns `false` when the compression-zstd feature is not enabled,
    /// even if the config value is set to `true`.
    pub fn should_zstd(&self) -> bool {
        #[cfg(feature = "compression-zstd")]
        {
            self.zstd
        }
        #[cfg(not(feature = "compression-zstd"))]
        {
            false
        }
    }

    /// Whether a missing embedded folder is allowed.
    pub fn allow_missing(&self) -> bool {
        self.allow_missing
    }

    pub fn should_mtime(&self) -> bool {
        self.mtime
    }

    pub fn should_uncompressed(&self) -> bool {
        self.uncompressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_roundtrip_through_their_names() {
        for format in Format::ALL {
            assert_eq!(Format::from_name(format.name()), Some(format));
        }
        assert_eq!(Format::from_name("brotli"), None);
    }

    #[test]
    fn default_formats_are_unchanged() {
        let config = Config::default();
        assert!(config.should_gzip());
        assert!(config.should_br());
        assert_eq!(config.should_zstd(), cfg!(feature = "compression-zstd"));
        assert!(config.should_uncompressed());
    }

    #[test]
    fn set_format_replaces_every_format() {
        let mut config = Config::default();
        config.set_format(&[Format::Gzip]);
        assert!(config.should_gzip());
        assert!(!config.should_br());
        assert!(!config.should_zstd());
        assert!(!config.should_uncompressed());

        config.set_format(&Format::ALL);
        assert!(config.should_gzip());
        assert!(config.should_br());
        assert!(config.should_uncompressed());
        assert_eq!(config.should_zstd(), cfg!(feature = "compression-zstd"));
    }
}
