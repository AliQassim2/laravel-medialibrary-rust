# Associate files with application models

[![Tests](https://img.shields.io/github/actions/workflow/status/spatie/laravel-medialibrary-rust/ci.yml?branch=main&style=flat-square)](https://github.com/spatie/laravel-medialibrary-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](LICENSE.md)

Integrates with `laravel-rust = 0.1.0`. Store originals on native named disks, persist media through the real ORM, and generate images through native queued jobs. This package is not published to crates.io.

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-medialibrary.jpg" alt="Support Spatie's open source work" width="419px" />](https://spatie.be/github-ad-click/laravel-medialibrary)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.99 or newer. This package is not published to crates.io. Use a local path dependency:

```toml
[dependencies]
spatie-laravel-medialibrary = { path = "../laravel-medialibrary-rust" }
```

See [installation and setup](docs/installation-setup.md).

## Usage

```rust
use spatie_medialibrary::{Collection, Conversion, Fit, ModelRef};

let owner = ModelRef::new("Article", 42);
let photos = Collection::new("photos")
    .accepts_mime_types(["image/jpeg", "image/png"])
    .conversion(Conversion::new("thumb").fit(Fit::Crop, 160, 100).non_queued());
assert_eq!(photos.name, "photos");
assert_eq!(owner.id, 42.into());
```

Start with [installation](docs/installation-setup.md), [associating files](docs/basic-usage/associating-files.md), and [defining conversions](docs/converting-images/defining-conversions.md).

Register `service_provider()` in your real application, configure its database and disks, and run native migrations. File operations are async within the application context. Run `queue:work --queue=media` for conversions and file cleanup. See [framework integration](FRAMEWORK-ADDITIONS.md) for native APIs and gaps.

- Select a native media model with `use_media_model::<M>()`, including its own table, columns and creating hooks.
- Select native conversion and responsive job types with `conversion_job(...)` and `responsive_job(...)`. Register the configured library in the application container so workers use the same model and strategies.
- Regenerate missing files on their actual storage disk, replace derivatives with after-commit cleanup, and remove deprecated conversions through the native maintenance commands.
- Add [temporary uploads and form components](docs/temporary-uploads.md), validate stored files, and attach or synchronize a model's collection from session-bound tokens.

Rust 2024, MSRV 1.99, MIT. Native optimization tools are optional. PDF/SVG/video generators require external programs or a custom image processor.

Still-image resizing and encoding use the published `spatie-image = 1.0.0` crate. The native processor retains advanced effects and animation support. See [conversion behavior](docs/converting-images/defining-conversions.md#image-engine) for fit mappings and encoding details.

## Testing

Run `./.agents/setup`, then `./scripts/check` for rustfmt, strict Clippy, tests, executable Markdown and warning-free API docs. Integration tests boot real applications, migrate file-backed SQLite, write real storage files, execute the native worker and reopen persisted records. PHP-derived regression tests also use the framework's test macro, refreshed SQLite database and native storage/queue/event fakes. Run `cargo test --locked --test image_operations --test native_generators -- --ignored` after installing the native programs.

For dependency advisories, install `cargo-audit` with `cargo install cargo-audit --locked` and run `cargo audit --file Cargo.lock`.

The optional `runtime` feature builds a minimal [native application executable](docs/advanced-usage/maintenance.md). The bundled framework has been removed. See [compatibility](COMPATIBILITY.md) for limitations, including the native queue's commit-to-dispatch crash window, missing soft deletes and unsupported deferred scheduling.

See [all quality checks](docs/testing.md).

## Changelog

See [CHANGELOG.md](CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

Using an AI coding agent? Load Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices) when writing or reviewing code in this package.

## Security Vulnerabilities

Report vulnerabilities privately using the instructions in [SECURITY.md](SECURITY.md).

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-medialibrary-rust/graphs/contributors)

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
