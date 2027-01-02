use proc_macro2::TokenStream as TokenStream2;
use rust_embed_for_web_utils::{get_files, Config, DynamicFile, EmbedableFile, FileEntry};

use crate::compress::{compress_br, compress_gzip, compress_zstd};

/// Anything that can be embedded into the program.
///
/// We're using our own trait instead of the actual `ToTokens` trait because the
/// types we implement it for are not defined in this crate, so we'd have to
/// wrap all of them.
pub(crate) trait MakeEmbed {
    fn make_embed(&self) -> TokenStream2;
}

impl MakeEmbed for Vec<u8> {
    fn make_embed(&self) -> TokenStream2 {
        // One byte-string literal instead of one token per byte, which costs
        // rustc ~200 bytes of memory per embedded byte.
        let lit = proc_macro2::Literal::byte_string(self);
        quote! { #lit as &[u8] }
    }
}

impl MakeEmbed for String {
    fn make_embed(&self) -> TokenStream2 {
        quote! { #self }
    }
}

impl MakeEmbed for i64 {
    fn make_embed(&self) -> TokenStream2 {
        quote! { #self }
    }
}

impl<T: MakeEmbed> MakeEmbed for Option<T> {
    fn make_embed(&self) -> TokenStream2 {
        match self {
            Some(v) => {
                let embed = v.make_embed();
                quote! { Some(#embed) }
            }
            None => quote! { None },
        }
    }
}

struct EmbedDynamicFile<'t> {
    file: &'t DynamicFile,
    config: &'t Config,
    cache: Option<syn::Ident>,
}

impl<'t> EmbedDynamicFile<'t> {
    fn new(
        file: &'t DynamicFile,
        config: &'t Config,
        cache: Option<syn::Ident>,
    ) -> EmbedDynamicFile<'t> {
        EmbedDynamicFile {
            file,
            config,
            cache,
        }
    }
}

impl<'t> MakeEmbed for EmbedDynamicFile<'t> {
    fn make_embed(&self) -> TokenStream2 {
        let file = self.file;
        let name = file.name().make_embed();
        let data = file.data();
        let data_gzip = if self.config.should_gzip() {
            compress_gzip(&data)
        } else {
            None
        };
        let data_br = if self.config.should_br() {
            compress_br(&data)
        } else {
            None
        };
        let data_zstd = if self.config.should_zstd() {
            compress_zstd(&data)
        } else {
            None
        };
        let is_compressed = data_gzip.is_some() || data_br.is_some() || data_zstd.is_some();
        let data = if self.config.should_uncompressed() {
            data.make_embed()
        } else if is_compressed {
            None::<Vec<u8>>.make_embed()
        } else {
            Some(data).make_embed()
        };
        let data_gzip = data_gzip.make_embed();
        let data_br = data_br.make_embed();
        let data_zstd = data_zstd.make_embed();
        let hash = file.hash().make_embed();
        let etag = file.etag().make_embed();
        let (last_modified, last_modified_timestamp) = if self.config.should_mtime() {
            (
                file.last_modified().make_embed(),
                file.last_modified_timestamp().make_embed(),
            )
        } else {
            (None::<String>.make_embed(), None::<i64>.make_embed())
        };
        let mime_type = file.mime_type().make_embed();
        let file_type = file_type(self.config);
        let cache = if self.config.should_uncompressed() {
            quote! {}
        } else {
            let cache = self
                .cache
                .as_ref()
                .expect("a compressed embed needs a cache for each file");
            quote! {, &#cache }
        };
        // Make sure that the order of these parameters is correct!
        quote! {
            #file_type::__internal_make(
                #name,
                #data,
                #data_gzip,
                #data_br,
                #data_zstd,
                #hash,
                #etag,
                #last_modified,
                #last_modified_timestamp,
                #mime_type
                #cache
            )
        }
    }
}

fn file_type(config: &Config) -> TokenStream2 {
    if config.should_uncompressed() {
        quote! { rust_embed_for_web::EmbeddedFile }
    } else {
        quote! { rust_embed_for_web::CompressedFile }
    }
}

pub(crate) fn generate_embed_impl(
    ident: &syn::Ident,
    config: &Config,
    folder_path: &str,
    prefix: &str,
) -> TokenStream2 {
    // Collect files and sort them by path so the generated table can be
    // searched at runtime with a binary search.
    let mut files: Vec<(String, DynamicFile)> = get_files(folder_path, config, prefix)
        .filter_map(
            |FileEntry {
                 rel_path,
                 full_canonical_path,
             }| {
                DynamicFile::read_from_fs(full_canonical_path)
                    .ok()
                    .map(|file| (rel_path, file))
            },
        )
        .collect();
    files.sort_by(|(a, _), (b, _)| a.cmp(b));

    let cached = !config.should_uncompressed();
    let mut caches: Vec<TokenStream2> = Vec::new();
    let embeds: Vec<TokenStream2> = files
        .into_iter()
        .enumerate()
        .map(|(index, (rel_path, file))| {
            let cache = if cached {
                let cache = quote::format_ident!("__RUST_EMBED_CACHE_{}", index);
                caches.push(quote! {
                    static #cache: ::std::sync::OnceLock<::std::vec::Vec<u8>> =
                        ::std::sync::OnceLock::new();
                });
                Some(cache)
            } else {
                None
            };
            let file_embed = EmbedDynamicFile::new(&file, config, cache).make_embed();
            quote! {
                (#rel_path, #file_embed),
            }
        })
        .collect();

    let file_type = file_type(config);

    quote! {
      impl #ident {
          fn get(path: &str) -> Option<#file_type> {
              #(#caches)*
              // Sorted by path at macro-expansion time, so a binary search is valid.
              const ENTRIES: &[(&str, #file_type)] = &[
                  #(#embeds)*
              ];
              ENTRIES
                  .binary_search_by_key(&path, |__rust_embed_entry| __rust_embed_entry.0)
                  .ok()
                  .map(|__rust_embed_idx| ENTRIES[__rust_embed_idx].1)
          }
      }

      impl rust_embed_for_web::RustEmbed for #ident {
        type File = #file_type;

        fn get(file_path: &str) -> Option<Self::File> {
          #ident::get(file_path)
        }
      }
    }
}
