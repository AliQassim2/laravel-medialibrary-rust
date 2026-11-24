---
title: Base installation
weight: 4
---

Media Library can be installed via Cargo. Add the package to your application's `Cargo.toml`:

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
```

## Publishing the config file

Configuration is optional. Use `Config::default()`, or deserialize your application's `media-library` configuration into `Config` and assign it to `library.config`. Register `MediaServiceProvider` if you use a service container for configuration defaults.

The default disk is `public`, the maximum file size is 10 MiB, conversions are queued, and tiny responsive placeholders are enabled. See `Config` in `cargo doc --open` for all fields.

## Adding a media disk

By default, the media library will store its files on the `public` disk. If you want a dedicated disk you should register it in `Storage` before constructing the library.

Don't forget to `.gitignore` the directory of your configured disk, so the files won't end up in your git repo.

To store all media on that disk by default, you should set `library.config.disk` to the name of the disk you added.

Set `library.config.conversions_disk = Some("public".into())` to store generated images on a different disk. With `None`, they stay on the original's disk. See [working with multiple filesystems](advanced-usage/working-with-multiple-filesystems.md).

## Setting up a queue

If you are planning on working with image manipulations it's recommended to configure a queue on your server and specify it in the configuration. Conversions are queued by default. Run the [media worker](advanced-usage/maintenance.md#run-the-durable-worker) to process them. Set `library.config.queue_name` to choose a queue name.

<a id="setting-up-optimization-tools"></a>

### Setting up optimization tools

Media library will use these tools to [optimize converted images](converting-images/optimizing-converted-images.md) if they are present on your system: `jpegoptim`, `optipng`, `pngquant`, `svgo`, `gifsicle`, `cwebp` and `avifenc`.

Here's how to install the native optimizers on Ubuntu:

```sh
sudo apt install jpegoptim optipng pngquant gifsicle webp libavif-bin
```

Install SVGO separately with `npm install -g svgo` if you use SVG optimization.

## Installing Media Library Pro

[Media Library Pro](https://medialibrary.pro) is a separate PHP add-on. Its upload components aren't included in this crate. See [compatibility](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#integration-differences-and-verification-limits).
