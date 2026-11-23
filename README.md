# Media Library for Rust

Associate files with application models. Store originals on named disks, generate image conversions, and retrieve ordered media through an explicit repository.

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

Rust 2024, MSRV 1.89, MIT. No PHP runtime is required. Native optimization tools are optional. PDF/SVG/video generators require external programs or a custom image processor.

## Development

Run `./.agents/setup`, then `./scripts/check` for rustfmt, strict Clippy, tests, executable Markdown and warning-free API docs. Run `cargo test --locked --test image_operations --test native_generators -- --ignored` after installing the native programs. Check the bundled runtime with `./framework/scripts/check`.

For dependency advisories, install `cargo-audit` with `cargo install cargo-audit --locked` and run `cargo audit --file Cargo.lock`.

The optional `runtime` feature builds the [maintenance and worker executable](docs/advanced-usage/maintenance.md). See [runtime contracts](FRAMEWORK-ADDITIONS.md) for HTTP, cloud disks, model hooks and queue adapters, and [compatibility](COMPATIBILITY.md) for integration and safety differences.
