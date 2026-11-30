# Compatibility status

This integration targets `laravel-rust = 0.1.0`, Rust 1.99+, and SQLite. It is not a claim of complete PHP Media Library parity. The crate is not published to crates.io.

## What is exercised

- Native application startup, real model creation, package and application migrations, file-backed SQLite persistence and reopening.
- Native local disks with separate originals/derivatives, immediate and persisted queued conversions, real worker execution after application restart, and queued exact-file cleanup.
- Transaction rollback for media, jobs, native events and source deletion; real owner lifecycle hooks; revision conflicts and rollback-safe rename.
- Collection retention, ordering, metadata, stream/base64 ingestion, copy/move, real ZIP contents, size/path validation, responsive variants and placeholders.
- Native maintenance commands, keyset deletion across page boundaries and an explicit-prefix unreferenced-file sweep.
- Disk-aware missing-file regeneration, rollback-safe replacement cleanup, obsolete conversion cleanup and PHP fallback URL/path behavior.
- Native custom media tables and creating hooks, configurable conversion/responsive job types through real database workers, environment defaults, explicit scheduling, naming hooks and typed events.
- Executable Markdown examples run inside real applications. Pure image-processing tests remain independent of persistence; optional native tests use actual external programs.

## Breaking integration changes

The entire `framework/` workspace and its contracts/runtime are gone. `MediaLibrary::new()` no longer accepts stand-in services. Persistence and storage methods are async and run within a real application scope. Register `service_provider()`, configure native disks/database/queue, then run native migrations. The application owns queue tables.

Use the native ORM's `Hooks::deleting` inside a transaction for owner cleanup. Query-level bulk deletion bypasses hooks. There is no soft-delete emulation. Media rows disappear when deleted; their files are removed by the native worker, not synchronously.

Use `queue:work --queue=media`, not the old package worker, outbox drain or custom transport. Deferred scheduling is rejected. Native queue after-commit dispatch has a process-crash window before push and does not guarantee durable delivery from an SQL commit. Keep regeneration/reconciliation available.

Per-object arbitrary write headers are no longer accepted. Disk behavior, credentials, public/signed URLs and cloud capabilities belong to the real framework. Native SMTP is unavailable; attachments are real framework storage descriptors, not standalone MIME writers.

The old JSON runtime configuration, automatic orphan-owner inference, rate limiter and custom queue transport were removed with the fake runtime. Maintenance supports clear/regenerate selection, deprecated-conversion cleanup and an explicit-prefix file sweep. Current definitions must be registered in the command's library. Rename changes the original filename only; regenerate derivatives to adopt a new generated basename.

Custom models implement the native ORM's `Model` plus the package's typed `MediaModel` column mapping. They use the default connection and an `i64` media key; polymorphic owners may still use string/UUID keys. Inserts run native creating hooks. Revision-checked updates and deletes are native bulk queries, so they do not run per-row updating/deleting hooks. Use package events for those operations. Extra model columns need defaults or a creating hook; serializable projections are separate from ORM model replacement.

The old schema and serialized jobs are incompatible. No importer is included; migrate any existing data explicitly. Nothing has been released.

## Safety and limits

Paths reject traversal and control characters. Cleanup removes exact persisted keys, never an inferred shared directory. Unique UUID keys prevent rollback ID reuse and stale worker writes from overwriting live objects. Metadata and conversion updates compare revisions; conflicts fail for an explicit retry instead of silently clobbering metadata.

Filesystems cannot roll back with SQL. Cancelled ingestion, interrupted/contended transforms and regeneration can leave unreferenced files. Stop writers/workers before sweeping an exclusive prefix. The sweep checks all media references on the disk, not just a selected owner.

File/stream/URL/base64 ingestion uses temporary spools; disk copy/move and buffered downloads enforce the per-file input cap. ZIP sources spool before output, so exports use temporary disk capacity. Raster transforms need decoded memory; native programs are not sandboxed by this crate. The default HTTP downloader is not SSRF protection. See [storage and delivery](docs/storage-and-delivery.md).

Cloud services, non-SQLite databases, SMTP, the complete PHP test suite and byte-identical native codecs are not covered. CI runs Linux/macOS/Windows jobs, but local Linux checks do not establish their remote results.
