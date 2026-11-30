---
title: Testing
weight: 99
---

Run `./scripts/check` for formatting, strict Clippy, all-target/all-feature tests, executable guide examples, doctests and warning-free API docs. Rust 1.99+ is required.

Integration tests create real applications with `service_provider()`, a file-backed SQLite connection, real migrations, local disks and the database queue. They execute native `migrate`, `queue:work` and maintenance commands without replacing those services.

PHP-derived regression tests additionally use the framework's own testing tools:

- `#[laravel::test]` boots application-scoped tests; `for_testing(...).refresh_database()` runs real SQLite migrations.
- `storage::fake(name)` checks file contents and existence on separate originals/derivatives disks.
- `queue::fake()` checks native job types, queues and connections; separate worker tests execute the serialized jobs for real.
- `event::fake()` checks typed conversion and collection event payloads, including rollback suppression.
- Native database assertions check persisted rows and jobs. Custom model/job regressions use a real custom table, native creating hooks, a database worker and maintenance commands.

The refreshed in-memory fixtures use `for_testing("./")`. Framework 0.1.0 resolves SQLx's relative memory filename against the app root before inspecting its URL; a Windows drive prefix causes SQLx's URL round-trip to panic. The relative root keeps these native refreshed-database tests portable without patching the framework. File-backed integration tests still use absolute temporary paths and real database workers.

Coverage includes real owners and delete hooks, restart persistence, conversion output, cleanup, transaction rollback, events, revision conflicts, rename rollback, collections, ordering, ZIP contents, responsive variants and scoped cleanup. Markdown examples also run in the real framework.

Raster tests exercise the published image engine with upscaling/downscaling fit mappings, transparent canvases, ordered crop/rotate/resize operations, JPEG transparency flattening and quality boundaries. Existing queued conversion and responsive-image tests use the same engine against real database records and storage files. Native tests also check animation frame content, timing and loop counts.

Native conversion tests require ImageMagick 7, Poppler and FFmpeg:

```sh
cargo test --locked --all-features --test image_operations --test native_generators -- --ignored
```

CI runs stable on Linux/macOS/Windows, minimum Rust 1.99 on Linux, native conversion checks on macOS, and a RustSec audit. It does not publish crates or documentation. Live cloud storage and non-SQLite database behavior need separate qualification.
