---
title: Base installation
weight: 4
---

Add the package to your application's `Cargo.toml`:

```toml
[dependencies]
spatie-medialibrary = { git = "https://github.com/spatie/laravel-medialibrary-rust", branch = "main" }
```

The repository includes its framework adapters under `framework/` and fetches the image optimizer from its pinned Git revision. See [requirements](requirements.md) for Rust and native tools.

## Preparing the database

Run `database.migrate(&[&MediaMigration])` during application setup to create the `media` table.

This example uses an in-memory database and disk:

```rust
use spatie_laravel_contracts::database::Database;
use spatie_laravel_standin::{adapters::{LocalEvents, MemoryDisk}, database::SqliteDatabase, filesystem::SystemClock};
use spatie_medialibrary::{MediaLibrary, MediaMigration, ModelRef, Storage};

let mut database = SqliteDatabase::memory()?;
database.migrate(&[&MediaMigration])?;
let events = LocalEvents::default();
let mut disk = MemoryDisk::default();
let mut storage = Storage::new();
storage.add("public", &mut disk);
let mut library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
let owner = ModelRef::new("Article", 42);
let media = library.add_media_from_string(&owner, "hello")
    .to_media_collection("documents", None)?;
assert_eq!(library.download(&media, "")?.bytes, b"hello");
# Ok::<(), spatie_medialibrary::Error>(())
```

## Publishing the config file

Configuration is optional. Use `Config::default()`, or deserialize your application's `media-library` configuration into `Config` and assign it to `library.config`. Register `MediaServiceProvider` if you use a service container for configuration defaults.

The default disk is `public`, the maximum file size is 10 MiB, conversions are queued, and tiny responsive placeholders are enabled. See `Config` in `cargo doc --open` for all fields.

## Adding a media disk

Register a disk in `Storage` before constructing the library. To use it for all media, set `library.config.disk` to its name. Add its local storage directory to `.gitignore` so uploaded files don't end up in your repository.

Set `library.config.conversions_disk = Some("public".into())` to store generated images on a different disk. With `None`, they stay on the original's disk. See [working with multiple filesystems](advanced-usage/working-with-multiple-filesystems.md).

## Setting up a queue

Conversions are queued by default. Run the [media worker](advanced-usage/maintenance.md#run-the-durable-worker) to process them. Set `library.config.queue_name` to choose a queue name.

### Setting up optimization tools

Install the tools for the formats you want to [optimize](converting-images/optimizing-converted-images.md): `jpegoptim`, `optipng`, `pngquant`, `svgo`, `gifsicle`, `cwebp` and `avifenc`.

On Ubuntu, the native packages are:

```sh
sudo apt install jpegoptim optipng pngquant gifsicle webp libavif-bin
```

Install SVGO separately with `npm install -g svgo` if you use SVG optimization.

## Installing Media Library Pro

[Media Library Pro](https://medialibrary.pro) is a separate PHP add-on. Its upload components aren't included in this crate. See [compatibility](../COMPATIBILITY.md#integration-differences-and-verification-limits).
