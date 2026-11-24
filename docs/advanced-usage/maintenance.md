---
title: Maintenance and workers
weight: 20
---

The `runtime` feature builds the `medialibrary` executable. Every command requires `--config <path>` before the command name. The configuration describes the same database, disks, collections and conversion definitions used by the application.

```json
{
  "database": "storage/application.sqlite",
  "disks": {
    "public": {"root": "storage/media", "public_url": "https://example.com/media"},
    "archive": {"s3_bucket": "application-archive", "public_url": null}
  },
  "owner_tables": {"Article": "articles"},
  "owner_key_columns": {"Article": "uuid"},
  "production": true
}
```

Use `azure_container` or `gcp_bucket` instead of `s3_bucket` for those backends. Provider SDK builders read their credential/environment configuration; do not store credentials in this file. Integer owner references use the table's internal `id`; string references require an `owner_key_columns` entry for orphan checks. Missing owner mappings fail rather than classifying every owner as orphaned.

Optional `media`, `conversions` and `collections` entries deserialize the corresponding public types. Their maps are keyed by model kind. For custom filters or model-aware conversions, register commands with your application's library factory instead.

## Clear and regenerate

`media-library:clear` and `media-library:regenerate` accept optional positional model kind and collection name. `--ids 2,5,9`, `--starting-from-id 5` and `--exclude-starting-id` narrow the selection. Pages use keyset iteration, so deleting a page does not skip the next one.

Regeneration supports `--only thumb,preview`, `--only-missing`, `--with-responsive-images` and `--queue-all`. Missing-only checks persisted generated-conversion status. Without queue-all, selected conversions execute in the command; queue-all persists jobs for the worker. Regeneration reports per-record errors and the executable exits unsuccessfully if any occurred.

```sh
cargo run --locked --features runtime --bin medialibrary -- --config app.json media-library:regenerate Article photos --ids 2,5 --only thumb --only-missing --queue-all --force
```

## Clean safely

`media-library:clean` accepts the same selection, followed by an optional disk. `--dry-run` lists affected files without changing records or storage. `--delete-orphaned` uses the configured owner lookup; `--skip-conversions` disables obsolete-derivative cleanup. `--rate-limit <positive-number>` limits records processed per second.

Files without media records are considered only with `--exclusive-prefix <prefix>`. Stop all writers before that sweep, and choose a directory used exclusively by this package. It does not infer ownership of a shared disk root. A model/collection filter does not narrow the prefix sweep: it checks all persisted references on the selected disk before deleting unreferenced files under that prefix. Run dry-run first.

```sh
cargo run --locked --features runtime --bin medialibrary -- --config app.json media-library:clean Article photos public --dry-run --exclusive-prefix media --force
```

All production maintenance requires `--force`. There is no interactive confirmation. Keep a storage/database backup and review the dry-run output before deletion.

<a id="run-the-durable-worker"></a>

## Run the durable worker

`media-library:work` processes committed immediate, queued and deferred outbox jobs. It finishes current work on an interrupt. Use a deployment supervisor to restart it; the executable is not a supervisor itself.

```sh
cargo run --locked --features runtime --bin medialibrary -- --config app.json media-library:work --lease-seconds 3600 --tries 3 --retry-delay 30
```

`--once` attempts one available job; `--stop-when-empty` drains available work. `--max-jobs`, `--max-time` in seconds and `--sleep-ms` bound process lifetime and idle waits. Failed attempts are delayed and eventually remain in the database for inspection with `DatabaseQueue::failed`. Completed jobs are acknowledged by their reservation attempt.

Set the lease longer than complete processing, including native programs and uploads. See [delivery and failure guarantees](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#memory-concurrency-and-failure-guarantees) before deploying a worker.
