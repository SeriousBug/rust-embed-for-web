# Rust Embed for Web <!-- omit in toc -->

<!-- ALL-CONTRIBUTORS-BADGE:START - Do not remove or modify this section -->
[![All Contributors](https://img.shields.io/badge/all_contributors-4-orange.svg?style=flat-square)](#contributors-)
<!-- ALL-CONTRIBUTORS-BADGE:END -->

[![Crates.io](https://img.shields.io/crates/v/rust-embed-for-web)](https://crates.io/crates/rust-embed-for-web)
[![Test coverage report](https://img.shields.io/codecov/c/github/SeriousBug/rust-embed-for-web)](https://codecov.io/gh/SeriousBug/rust-embed-for-web)
[![lint checks](https://img.shields.io/github/actions/workflow/status/SeriousBug/rust-embed-for-web/lint.yml?label=lints&branch=master)](https://github.com/SeriousBug/rust-embed-for-web/actions/workflows/lint.yml)
[![MIT license](https://img.shields.io/github/license/SeriousBug/rust-embed-for-web)](https://github.com/SeriousBug/rust-embed-for-web/blob/master/LICENSE.txt)

Rust Macro which embeds files into your executable. A fork of `rust-embed` with a focus on usage in web servers.

## Differences from `rust-embed`

This crate opts to make some choices that may increase the size of your
executable in exchange for better performance at runtime. In particular:

- Contents of the file may be stored multiple times, both compressed and
  uncompressed. This makes it possible to serve files from a server, depending
  on whether the client accepts compression or not, without having to compress
  or decompress anything at runtime.
  - If the compression makes little difference, for example a jpeg file won't
    compress much further if at all, then the compressed version is not included.
  - You can choose which formats to include with `#[format = "..."]`, see
    [Choosing formats](#choosing-formats). When you leave out `uncompressed`,
    files that compress well are stored only in their compressed form, and
    `data()` decompresses them on first use and caches the result.
- Some metadata that is useful for web headers like `ETag` and `Last-Modified`
  are computed ahead of time and embedded into the executable. This makes it
  possible to use these in a web server without any computation at runtime.
- File hashes are encoded with `base85` instead of hex, which is slightly more
  compact. When used as `ETag` values for files in requests, this slightly
  reduces the amount of data that has to be transferred.
- The file data (in release builds) is returned as a `&'static` reference. This
  makes is easy to use the file data in a server response without creating
  copies or reference counting.
  - In debug builds, the files are read dynamically when the embed is accessed.
    This means you don't have to recompile to see changes to embedded files when
    debugging.

## Installation

```toml
[dependencies]
rust-embed-for-web="11.6.0"
```

## Usage

To use this macro, add an empty struct, then add the derive. Then, you specify the folder to use.

```rust
use rust_embed_for_web::{EmbedableFile, RustEmbed};

#[derive(RustEmbed)]
#[folder = "examples/public/"]
struct Asset;

fn main() {
  let index = Asset::get("index.html").unwrap().data();
  let contents = std::str::from_utf8(index.as_ref()).unwrap();
  println!("Index file: {}", contents);
}
```

The path for the `folder` is resolved relative to where `Cargo.toml` is.

### Choosing formats

By default every file is embedded uncompressed, plus each compression format
that is enabled (gzip, br, and zstd when the `compression-zstd` feature is
enabled). Use `#[format = "..."]` to choose the formats to embed:

```rust
#[derive(RustEmbed)]
#[folder = "examples/public/"]
#[format = "gzip,br,uncompressed"]
struct Asset;
```

Valid formats are `gzip`, `br`, `zstd`, and `uncompressed`. `zstd` needs the
`compression-zstd` feature. A single attribute takes a comma-separated list,
and the attribute can also be repeated:

```rust
#[derive(RustEmbed)]
#[folder = "examples/public/"]
#[format = "gzip"]
#[format = "br"]
struct Asset;
```

`rust-embed-for-web` only includes compressed files where the compression
actually makes files smaller, so files that won't compress well like images or
archives are already embedded uncompressed.

When `uncompressed` is left out, files that compress well are embedded only in
their compressed form, which makes your executable smaller. `data` still
returns the original contents for every file: the first call decompresses the
file and caches the result, and later calls return the cached contents. The
file data in release builds is then a `Cow<'static, [u8]>` instead of a
`&'static [u8]`. Files that don't compress well are still embedded uncompressed.

## Features

### Default Features

The following features are enabled by default.

#### `interpolate-folder-path`

Allow environment variables and `~`s to be used in the `folder` path. Example:

```rust
#[derive(RustEmbed)]
#[folder = "~/${PROJECT_NAME}/assets"]
struct Asset;
```

`~` will expand into your home folder, and `${PROJECT_NAME}` will expand into
the value of the `PROJECT_NAME` environment variable.

#### `include-exclude`

You can filter which files are embedded by adding one or more `#[include = "*.txt"]` and `#[exclude = "*.jpg"]` attributes.
Matching is done on relative file paths --the paths you use for the `.get` call-- via [`globset`](https://docs.rs/globset/latest/globset/).
Excludes are processed first, then includes are applied to grant exceptions.

> ⚠️ This is different from the original `rust-embed` crate, so double check
> your include and exclude attributes to make sure the files are correct.

For example, if you wanted to exclude all `.svg` files except for one named
`logo.svg`, you could do:

```rust
#[derive(RustEmbed)]
#[exclude = "*.svg"]
#[include = "logo.svg"]
#[folder = "assets/"]
struct Assets;
```

### Optional Features

#### `compression-zstd`

Enables zstd compression support for embedded files. When enabled, files will be compressed with zstd (in addition to gzip and brotli), allowing you to serve zstd-compressed content to clients that support it.

**Note:** This feature is **not enabled by default** because the `zstd` crate uses C bindings, which may not be compatible with all build environments.

To enable zstd compression, add this to your `Cargo.toml`:

```toml
[dependencies]
rust-embed-for-web = { version = "11.6.0", features = ["compression-zstd"] }
```

You can also leave zstd out for specific embeds with the `format` attribute as described in [Choosing formats](#choosing-formats).

### Other Configuration

#### `prefix`

You can specify a prefix, which will be added to the path of the files. For example:

```rust
#[derive(RustEmbed)]
#[folder = "public/"]
#[prefix = "static/"]
struct Asset;


fn main() {
  // Say you had a file named "image.png" in a folder named "public".
  // You'll get the asset when requesting it with the prefix.
  let correct = Asset::get("static/image.png");
  // You'll get None, because you didn't specify the prefix
  let wrong = Asset::get("image.png");
}
```

#### `allow_missing`

By default, the build fails if the embedded `folder` does not exist at compile
time. Add `#[allow_missing = true]` to instead generate an empty asset set, so
`get` returns `None` for every path. This is useful when the folder is produced
by another build step that may not have run yet when testing.

#### `mtime`

By default the last modified timestamp of each file is embedded. This can make
builds non-reproducible if you take a fresh checkout each time before building.
Add `#[mtime = false]` to omit the timestamps from the embed. This will cause
`last_modified` and `last_modified_timestamp` to always return `None`.

## Contributors

<!-- ALL-CONTRIBUTORS-LIST:START - Do not remove or modify this section -->
<!-- prettier-ignore-start -->
<!-- markdownlint-disable -->
<table>
  <tbody>
    <tr>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/hengfeiyang"><img src="https://avatars.githubusercontent.com/u/1628250?v=4&size=100" width="100px" height="100px" alt="Hengfei Yang"/><br /><sub><b>Hengfei Yang</b></sub></a><br /><a href="https://github.com/SeriousBug/rust-embed-for-web/commits?author=hengfeiyang" title="Code">💻</a></td>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/peroxid"><img src="https://avatars.githubusercontent.com/u/4387517?v=4&size=100" width="100px" height="100px" alt="peroxid"/><br /><sub><b>peroxid</b></sub></a><br /><a href="https://github.com/SeriousBug/rust-embed-for-web/issues?q=author%3Aperoxid" title="Bug reports">🐛</a></td>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/nguiard"><img src="https://avatars.githubusercontent.com/u/8525852?v=4&size=100" width="100px" height="100px" alt="Nicolas Guiard"/><br /><sub><b>Nicolas Guiard</b></sub></a><br /><a href="https://github.com/SeriousBug/rust-embed-for-web/commits?author=nguiard" title="Code">💻</a> <a href="https://github.com/SeriousBug/rust-embed-for-web/issues?q=author%3Anguiard" title="Bug reports">🐛</a></td>
      <td align="center" valign="top" width="14.28%"><a href="https://tolttechnologies.com"><img src="https://avatars.githubusercontent.com/u/69092530?v=4&size=100" width="100px" height="100px" alt="Jay Beavers"/><br /><sub><b>Jay Beavers</b></sub></a><br /><a href="https://github.com/SeriousBug/rust-embed-for-web/commits?author=JayToltTech" title="Code">💻</a> <a href="https://github.com/SeriousBug/rust-embed-for-web/issues?q=author%3AJayToltTech" title="Bug reports">🐛</a></td>
    </tr>
  </tbody>
</table>

<!-- markdownlint-restore -->
<!-- prettier-ignore-end -->

<!-- ALL-CONTRIBUTORS-LIST:END -->
