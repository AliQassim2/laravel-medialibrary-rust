---
title: Upgrading
weight: 5
---

## From 0.1.0 to 0.1.1

- Version 0.1.1 includes API changes under this project's patch-only release policy. Review the following changes before updating.
- Set `spatie-laravel-medialibrary = "0.1.1"` and select a database driver on your application's Laravel dependency. The package no longer enables SQLite for every consumer. Existing applications already enabling a driver need no database configuration changes.
- Replace the unit value `HttpDownloader` with `HttpDownloader::default()`. It now owns a reusable Laravel HTTP client for async downloads.
- Existing custom `Downloader::download` and `stream` implementations still work. The trait now requires owned (`'static`) implementations and has a default async `fetch` method. Use `fetch` to implement async network policies without blocking a worker thread.
- `add_media_from_url` now honors `laravel::http::client::fake()`. Direct synchronous downloader calls still use their synchronous transport. See [custom downloaders](advanced-usage/using-a-custom-media-downloader.md).
- No database, stored-file or serialized-job migration is required. Model, naming and job replacement hooks are unchanged.

## Earlier development versions

- Back up records and files before upgrading. Schema and serialized-job changes need an explicit migration; verify representative rows and files before importing production data.
- Replace path or Git dependencies with `spatie-laravel-medialibrary = "0.1.0"`, remove the Image Optimizer workspace-root patch, then regenerate `Cargo.lock`. Direct dependencies on `spatie-image` and `spatie-image-optimizer` should also use `0.1.0`.
- Library configuration and registration methods return `&mut Self`. `use_media_model` and `register_model` return `Result<&mut Self>`. Existing calls ending in `;` or `?;` still work. Update wrappers or function-pointer types that require `()`; wrappers can call the method and then return `Ok(())`.
- Use returned `Collection`, `Conversion`, `GeneratingProcessor` and `FileAdder` values. Ignoring a consuming builder now warns; adding a file still requires awaiting `to_media_collection`.
- Match domain error variants directly across native transaction boundaries. Missing-media deletion returns `Error::NotFound`; invalid metadata saves return `Error::Invalid`. Framework failures expose their cause through `std::error::Error::source()`.
- No database, stored-file or serialized-job changes are needed for these API updates. See [application integration](storage-and-delivery.md#application-integration) for runtime responsibilities.
