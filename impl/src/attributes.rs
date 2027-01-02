use rust_embed_for_web_utils::{Config, Format};
use syn::{Attribute, Expr, ExprLit, Lit, Meta, MetaNameValue};

fn parse_str(attribute: &Attribute) -> Option<String> {
    if let Meta::NameValue(MetaNameValue {
        value: Expr::Lit(ExprLit {
            lit: Lit::Str(value),
            ..
        }),
        ..
    }) = &attribute.meta
    {
        return Some(value.value());
    }
    None
}

fn parse_bool(attribute: &Attribute) -> Option<bool> {
    if let Meta::NameValue(MetaNameValue {
        value: Expr::Lit(ExprLit {
            lit: Lit::Bool(value),
            ..
        }),
        ..
    }) = &attribute.meta
    {
        return Some(value.value());
    }
    None
}

pub(crate) fn read_attribute_config(ast: &syn::DeriveInput) -> syn::Result<Config> {
    let mut config = Config::default();
    let mut formats: Vec<Format> = Vec::new();
    let mut format_attribute: Option<&Attribute> = None;
    let mut deprecated_format_attribute: Option<&Attribute> = None;

    for attribute in &ast.attrs {
        let Some(ident) = attribute.path().get_ident() else {
            continue;
        };
        let ident = ident.to_string();
        match ident.as_str() {
            #[cfg(feature = "include-exclude")]
            "include" => {
                if let Some(pattern) = parse_str(attribute) {
                    config.add_include(pattern);
                }
            }
            #[cfg(feature = "include-exclude")]
            "exclude" => {
                if let Some(pattern) = parse_str(attribute) {
                    config.add_exclude(pattern);
                }
            }
            "format" => {
                if format_attribute.is_none() {
                    format_attribute = Some(attribute);
                }
                let value = parse_str(attribute).ok_or_else(|| {
                    syn::Error::new_spanned(
                        attribute,
                        "`format` needs a string value, like `#[format = \"gzip,br\"]`",
                    )
                })?;
                for name in value
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                {
                    let format = Format::from_name(name).ok_or_else(|| {
                        let valid = Format::ALL
                            .iter()
                            .map(|format| format.name())
                            .collect::<Vec<_>>()
                            .join(", ");
                        syn::Error::new_spanned(
                            attribute,
                            format!("unknown format `{name}`, valid formats are: {valid}"),
                        )
                    })?;
                    if !formats.contains(&format) {
                        formats.push(format);
                    }
                }
            }
            "gzip" | "br" | "zstd" | "uncompressed" => {
                if deprecated_format_attribute.is_none() {
                    deprecated_format_attribute = Some(attribute);
                }
                if let Some(status) = parse_bool(attribute) {
                    match ident.as_str() {
                        "gzip" => config.set_gzip(status),
                        "br" => config.set_br(status),
                        "zstd" => config.set_zstd(status),
                        "uncompressed" => config.set_uncompressed(status),
                        _ => {}
                    }
                }
            }
            "allow_missing" => {
                if let Some(status) = parse_bool(attribute) {
                    config.set_allow_missing(status);
                }
            }
            "mtime" => {
                if let Some(status) = parse_bool(attribute) {
                    config.set_mtime(status);
                }
            }
            _ => {}
        }
    }

    if let Some(format_attribute) = format_attribute {
        if let Some(deprecated) = deprecated_format_attribute {
            return Err(syn::Error::new_spanned(
                deprecated,
                "`format` cannot be combined with the deprecated `gzip`, `br`, `zstd`, \
                 or `uncompressed` attributes",
            ));
        }
        if formats.is_empty() {
            return Err(syn::Error::new_spanned(
                format_attribute,
                "`format` needs at least one of: gzip, br, zstd, uncompressed",
            ));
        }
        if formats.contains(&Format::Zstd) && !cfg!(feature = "compression-zstd") {
            return Err(syn::Error::new_spanned(
                format_attribute,
                "the `zstd` format needs the `compression-zstd` feature",
            ));
        }
        config.set_format(&formats);
    }

    Ok(config)
}
