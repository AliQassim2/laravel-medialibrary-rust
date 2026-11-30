---
title: Installation and setup
weight: 4
---

This package requires Rust 1.99+ and `laravel-rust = 0.1.0`. It is not published to crates.io. Add a path dependency next to your application:

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "=0.1.0", features = ["database-sqlite"] }
spatie-laravel-medialibrary = { path = "../laravel-medialibrary-rust" }
```

Register `service_provider()` in `Application::configure().with_providers(...)`. It uses `spatie-laravel-package-tools` to add the real ORM migration, the library singleton, defaults and maintenance commands. Configure the database and named disks through the application's normal configuration:

```rust
use laravel::{Application, config::{database::ConnectionConfig, filesystems::LocalDisk}};
use spatie_medialibrary::service_provider;

let app = Application::configure()
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        config.database.default = "primary".into();
        config.database.add_connection("primary", ConnectionConfig::new("sqlite://storage/app.sqlite?mode=rwc"));
        config.filesystems.add_disk("public", LocalDisk::new("storage/media").mount("/media").public());
    })
    .create();
```

Run your application's `migrate --force` command before ingestion. The package owns the `media` table only. The application must also install the framework's `jobs` and `failed_jobs` migrations when using its database queue. The tested schema is in `tests/support/migrations`.

All I/O methods are async and need the real application context, supplied by HTTP handlers, console commands, jobs or `app.scope(async || { ... }).await`.

```rust
let media = library.add_media_from_string(&your_model, "hello")
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"hello");
```

Resolve `MediaLibrary` through the application's container for shared configuration. Set its `Config` section in `with_config`, or register a configured library with `services.instance(library)` for custom strategies and definitions. Workers must resolve the same strategies as HTTP handlers. Never keep credentials in the package.

Defaults are the `public` disk, a 10 MiB input limit, queued conversions on `media`, and tiny responsive placeholders. Separate derivative disks are supported through `Config::conversions_disk`.

The provider reads these environment variables through the native `Env` parser. Invalid typed values fail application startup rather than silently using a default:

- `MEDIA_DISK` and optional `MEDIA_CONVERSIONS_DISK` select configured native disks.
- `MEDIA_MAX_FILE_SIZE` sets the input limit in bytes.
- `MEDIA_QUEUE_CONNECTION` selects a native queue connection, or uses the application's default when absent.
- `MEDIA_QUEUE` sets the queue name, defaulting to `media`.
- `QUEUE_CONVERSIONS_BY_DEFAULT` defaults to `true`. Explicit `queued()` and `non_queued()` definitions take precedence.
- `MEDIA_VERSION_URLS` defaults to `false`; `MEDIA_TINY_PLACEHOLDERS` defaults to `true`.

Application configuration overrides environment defaults. For example:

```rust
use laravel::Application;

let app = Application::configure()
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        let mut media = config.section::<Config>().clone();
        media.queue_name = "images".into();
        media.queue_connection = Some("database".into());
        config.set(media);
    })
    .create();
```

For custom model/job types, use the library's typed registration methods and register that configured library through `with_services`. See [custom models](advanced-usage/using-your-own-model.md) and [custom jobs](advanced-usage/maintenance.md#custom-jobs).

## Setting up a queue

Use the real `queue:work --queue=media` command. The package no longer implements a queue transport or worker. Queued definitions are serialized into framework jobs; immediate definitions run after the current transaction commits. Deferred scheduling is rejected. See [maintenance](advanced-usage/maintenance.md) and [delivery guarantees](storage-and-delivery.md).

<a id="setting-up-optimization-tools"></a>

## Optimization tools

Install native optimizers separately when required, or use `non_optimized()` on a conversion. Advanced filters and animated images require ImageMagick 7, PDFs need Poppler, and video needs FFmpeg. See [requirements](requirements.md).
