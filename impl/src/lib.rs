//! This crate contains the implementation of the `RustEmbed` macro for
//! `rust-embed-for-web`.
//!
//! You generally don't want to use this crate directly, `rust-embed-for-web`
//! re-exports any necessary parts from this crate.
#![recursion_limit = "1024"]
#![forbid(unsafe_code)]
#[macro_use]
extern crate quote;
extern crate proc_macro;

mod attributes;
mod compress;
mod dynamic;
mod embed;

use attributes::read_attribute_config;
use dynamic::generate_dynamic_impl;
use embed::generate_embed_impl;
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use std::{env, path::Path};
use syn::{Data, DeriveInput, Expr, ExprLit, Fields, Lit, Meta, MetaNameValue};

/// Find all pairs of the `name = "value"` attribute from the derive input
fn find_attribute_values(ast: &syn::DeriveInput, attr_name: &str) -> Vec<String> {
    ast.attrs
        .iter()
        .filter(|value| value.path().is_ident(attr_name))
        .map(|attr| &attr.meta)
        .filter_map(|meta| match meta {
            Meta::NameValue(MetaNameValue {
                value:
                    Expr::Lit(ExprLit {
                        lit: Lit::Str(val), ..
                    }),
                ..
            }) => Some(val.value()),
            _ => None,
        })
        .collect()
}

fn impl_rust_embed_for_web(ast: &syn::DeriveInput) -> syn::Result<TokenStream2> {
    match ast.data {
        Data::Struct(ref data) => match data.fields {
            Fields::Unit => {}
            _ => {
                return Err(syn::Error::new_spanned(
                    ast,
                    "RustEmbed can only be derived for unit structs",
                ))
            }
        },
        _ => {
            return Err(syn::Error::new_spanned(
                ast,
                "RustEmbed can only be derived for unit structs",
            ))
        }
    };

    let mut folder_paths = find_attribute_values(ast, "folder");
    if folder_paths.len() != 1 {
        return Err(syn::Error::new_spanned(
            ast,
            "#[derive(RustEmbed)] must contain one and only one folder attribute",
        ));
    }
    let folder_path = folder_paths.remove(0);
    #[cfg(feature = "interpolate-folder-path")]
    let folder_path = shellexpand::full(&folder_path)
        .map_err(|e| {
            syn::Error::new_spanned(ast, format!("Could not interpolate folder path: {e}"))
        })?
        .to_string();

    // Base relative paths on the Cargo.toml location
    let folder_path = if Path::new(&folder_path).is_relative() {
        let manifest_dir = env::var("CARGO_MANIFEST_DIR").map_err(|e| {
            syn::Error::new_spanned(
                ast,
                format!("Could not read the CARGO_MANIFEST_DIR environment variable: {e}"),
            )
        })?;
        Path::new(&manifest_dir)
            .join(folder_path)
            .to_str()
            .ok_or_else(|| {
                syn::Error::new_spanned(
                    ast,
                    "The folder path does not have a valid string representation",
                )
            })?
            .to_owned()
    } else {
        folder_path
    };

    let config = read_attribute_config(ast)?;

    let has_compression = config.should_gzip() || config.should_br() || config.should_zstd();
    if !config.should_uncompressed() && !has_compression {
        return Err(syn::Error::new_spanned(
            ast,
            "`#[uncompressed = false]` needs at least one of gzip, br or zstd enabled. \
             zstd also needs the `compression-zstd` feature",
        ));
    }

    // If the folder does not exist, either fail the build or, when the
    // `allow_missing` attribute is set, generate an empty asset set.
    if !Path::new(&folder_path).exists() && !config.allow_missing() {
        return Err(syn::Error::new_spanned(
            ast,
            format!(
                "#[derive(RustEmbed)] folder '{folder_path}' does not exist. \
                 Set `#[allow_missing = true]` to allow a missing folder and \
                 generate an empty asset set instead."
            ),
        ));
    }

    let prefixes = find_attribute_values(ast, "prefix");
    let prefix = if prefixes.is_empty() {
        "".to_string()
    } else if prefixes.len() == 1 {
        prefixes[0].clone()
    } else {
        return Err(syn::Error::new_spanned(
            ast,
            "#[derive(RustEmbed)] must have at most one prefix, you supplied several",
        ));
    };

    if cfg!(debug_assertions) && !cfg!(feature = "always-embed") {
        Ok(generate_dynamic_impl(
            &ast.ident,
            &config,
            &folder_path,
            &prefix,
        ))
    } else {
        Ok(generate_embed_impl(
            &ast.ident,
            &config,
            &folder_path,
            &prefix,
        ))
    }
}

#[proc_macro_derive(
    RustEmbed,
    attributes(
        folder,
        prefix,
        include,
        exclude,
        format,
        gzip,
        br,
        zstd,
        allow_missing,
        mtime,
        uncompressed
    )
)]
/// A folder that is embedded into your program.
///
/// For example:
///
/// ```ignore
/// #[derive(RustEmbed)]
/// #[folder = "examples/public"]
/// struct MyEmbeddedFiles;
/// ```
///
/// The `folder` is relative to where your `Cargo.toml` file is located. This
/// example will embed the files under `<your-workspace>/examples/public` into
/// your program.
///
/// # Formats
///
/// By default every file is embedded uncompressed, plus each enabled
/// compression format. Use `format` to choose the formats to embed:
///
/// ```ignore
/// #[derive(RustEmbed)]
/// #[folder = "examples/public"]
/// #[format = "gzip,br,zstd"]
/// struct MyEmbeddedFiles;
/// ```
///
/// Valid formats are `gzip`, `br`, `zstd`, and `uncompressed`. `zstd` needs the
/// `compression-zstd` feature. A single `format` attribute takes a
/// comma-separated list, and the attribute can also be repeated:
///
/// ```ignore
/// #[derive(RustEmbed)]
/// #[folder = "examples/public"]
/// #[format = "gzip"]
/// #[format = "uncompressed"]
/// struct MyEmbeddedFiles;
/// ```
///
/// When `uncompressed` is left out, files that compress well are embedded only
/// in their compressed form. `data` decompresses such a file on its first call
/// and caches the result for later calls. Files that don't compress well are
/// still embedded uncompressed.
///
/// # Deprecated attributes
///
/// The `gzip`, `br`, `zstd`, and `uncompressed` boolean attributes are
/// deprecated in favor of `format`. They still work for existing code, but
/// cannot be combined with `format`.
///
/// Please check the package readme for more details.
pub fn derive_input_object(input: TokenStream) -> TokenStream {
    let ast: DeriveInput = match syn::parse(input) {
        Ok(ast) => ast,
        Err(e) => return e.to_compile_error().into(),
    };
    match impl_rust_embed_for_web(&ast) {
        Ok(gen) => gen.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::impl_rust_embed_for_web;

    fn err_message(input: &str) -> String {
        let ast: syn::DeriveInput = syn::parse_str(input).unwrap();
        impl_rust_embed_for_web(&ast)
            .expect_err("expected the derive input to fail")
            .to_string()
    }

    #[test]
    fn rejects_enums() {
        assert!(err_message("#[folder = \"src\"] enum Bad { A }")
            .contains("can only be derived for unit structs"));
    }

    #[test]
    fn rejects_structs_with_fields() {
        assert!(err_message("#[folder = \"src\"] struct Bad { field: u32 }")
            .contains("can only be derived for unit structs"));
    }

    #[test]
    fn requires_a_folder_attribute() {
        assert!(err_message("struct Bad;").contains("one and only one folder attribute"));
    }

    #[test]
    fn rejects_multiple_folder_attributes() {
        assert!(
            err_message("#[folder = \"src\"] #[folder = \"src\"] struct Bad;")
                .contains("one and only one folder attribute")
        );
    }

    #[test]
    fn rejects_multiple_prefix_attributes() {
        assert!(err_message(
            "#[folder = \"src\"] #[prefix = \"a/\"] #[prefix = \"b/\"] struct Bad;"
        )
        .contains("at most one prefix"));
    }

    #[test]
    fn rejects_a_missing_folder() {
        assert!(
            err_message("#[folder = \"does-not-exist\"] struct Bad;").contains("does not exist")
        );
    }

    #[test]
    fn allows_a_missing_folder_when_opted_in() {
        let ast: syn::DeriveInput =
            syn::parse_str("#[folder = \"does-not-exist\"] #[allow_missing = true] struct Good;")
                .unwrap();
        assert!(impl_rust_embed_for_web(&ast).is_ok());
    }

    #[test]
    fn rejects_dropping_uncompressed_without_any_compression() {
        assert!(err_message(
            "#[folder = \"src\"] #[uncompressed = false] \
             #[gzip = false] #[br = false] #[zstd = false] struct Bad;"
        )
        .contains("at least one of gzip, br or zstd"));
    }

    #[test]
    fn allows_dropping_uncompressed_with_any_compression() {
        for disabled in [
            "#[br = false] #[zstd = false]",
            "#[gzip = false] #[zstd = false]",
            #[cfg(feature = "compression-zstd")]
            "#[gzip = false] #[br = false]",
        ] {
            let ast: syn::DeriveInput = syn::parse_str(&format!(
                "#[folder = \"src\"] #[uncompressed = false] {disabled} struct Good;"
            ))
            .unwrap();
            assert!(impl_rust_embed_for_web(&ast).is_ok(), "{}", disabled);
        }
    }

    #[test]
    fn rejects_unknown_formats() {
        assert!(
            err_message("#[folder = \"src\"] #[format = \"brotli\"] struct Bad;")
                .contains("unknown format `brotli`")
        );
    }

    #[test]
    fn rejects_an_empty_format_list() {
        assert!(
            err_message("#[folder = \"src\"] #[format = \"\"] struct Bad;")
                .contains("at least one of")
        );
    }

    #[test]
    fn rejects_combining_format_with_deprecated_attributes() {
        assert!(err_message(
            "#[folder = \"src\"] #[format = \"gzip\"] #[gzip = false] struct Bad;"
        )
        .contains("cannot be combined with the deprecated"));
    }

    #[cfg(not(feature = "compression-zstd"))]
    #[test]
    fn rejects_zstd_format_without_the_feature() {
        assert!(
            err_message("#[folder = \"src\"] #[format = \"zstd\"] struct Bad;")
                .contains("compression-zstd")
        );
    }

    #[test]
    fn accepts_format_lists_and_repeated_attributes() {
        for format in [
            "#[format = \"gzip, br\"]",
            "#[format = \"gzip\"] #[format = \"br\"]",
            "#[format = \"uncompressed\"]",
            #[cfg(feature = "compression-zstd")]
            "#[format = \"gzip,br,zstd,uncompressed\"]",
        ] {
            let ast: syn::DeriveInput =
                syn::parse_str(&format!("#[folder = \"src\"] {format} struct Good;")).unwrap();
            assert!(impl_rust_embed_for_web(&ast).is_ok(), "{}", format);
        }
    }

    #[test]
    fn accepts_a_valid_unit_struct() {
        // `src` exists relative to this crate's Cargo.toml, so the derive
        // resolves the folder and emits an implementation.
        let ast: syn::DeriveInput = syn::parse_str("#[folder = \"src\"] struct Good;").unwrap();
        assert!(impl_rust_embed_for_web(&ast).is_ok());
    }
}
