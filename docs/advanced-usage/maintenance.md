---
title: Maintenance and workers
weight: 20
---

`service_provider()` registers native framework console commands. Run them in your application's binary with its real database/disks and configured `MediaLibrary`. The optional `runtime` feature builds a minimal framework application, not the old JSON-configured stand-in.

## Clear and regenerate

```sh
your-app media-library:clear Article photos --ids=2,5 --force
your-app media-library:regenerate Article photos --only=thumb --only-missing --queue-all --force
```

Optional model kind and collection positionals, `--ids`, `--starting-from-id` and `--exclude-starting-id` select records. Iteration uses keyset pages. Regeneration executes inline unless `--queue-all` is present. Register current definitions in the library the command resolves. Model-specific registrations are per persisted owner instance, not inferred from a morph string.

```rust
let regenerated = library.regenerate(id, &["thumb"], true).await?;
assert!(regenerated.has_generated_conversion("thumb"));
```

- `--only-missing` checks files on the persisted conversions disk, not just metadata. Existing conversion files are preserved; missing responsive variants are repaired when enabled on the definition.
- `--with-responsive-images` also regenerates responsive variants of the original, respecting `--only-missing` and `--queue-all`.
- Successful replacements remove the previous files after commit. Rollback keeps the previous files and metadata. Turning responsive output off removes that conversion's previous responsive files and placeholder.
- There is no owner-orphan inference or rate-limit adapter. Register the current model-specific definitions before running maintenance.

## Remove deprecated conversions

```sh
your-app media-library:clean --deprecated-conversions --dry-run --force
```

This compares persisted conversion names with the library's currently registered definitions. It removes obsolete conversion metadata, responsive variants and placeholders, then deletes their exact files after commit. Original files and original responsive variants remain. Review the dry-run output before removing `--dry-run`. Register all current definitions first; an unregistered definition is treated as deprecated.

## Clean safely

```sh
your-app media-library:clean public --exclusive-prefix=media --dry-run --force
```

For a file sweep, the disk and explicit prefix are required instead of `--deprecated-conversions`. Stop all writers and workers before scanning. All persisted references on that disk protect files, irrespective of model/collection. Review dry-run output before removing `--dry-run`. Only sweep a prefix owned exclusively by this package. Interrupted or contended writes can leave unreferenced files even though successful replacements clean up immediately after commit.

Production maintenance requires `--force`. Commands fail on errors; there is no interactive confirmation.

<a id="run-the-durable-worker"></a>

## Run the native worker

```sh
your-app queue:work --queue=media
your-app queue:work --queue=media --stop-when-empty
```

Framework serialization, reservations, retries and failed-job handling own job execution. Conversion jobs have three attempts and a five-second backoff; cleanup jobs have five attempts. Configure supervision in the application. There is no package-specific `media-library:work`, external queue contract, JSON runtime config or deferred work drain.

See [transaction and retry limits](../storage-and-delivery.md#transactions-and-retries), especially the commit-to-dispatch crash window.

## Custom jobs

Register a native job factory instead of a package-specific queue adapter:

```rust
use laravel::container::Inject;

#[derive(laravel::queue::Queueable)]
pub struct GenerateConversion {
    pub media_id: i64,
    pub conversion: Conversion,
}

#[laravel::queue::job(name = "app.media.convert", queue = "images", tries = 7)]
impl GenerateConversion {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        library.perform_conversion(self.media_id, &self.conversion).await?;
        Ok(())
    }
}

library.conversion_job(|media_id, conversion| GenerateConversion { media_id, conversion });
```

- `responsive_job(|media_id| YourJob { media_id })` selects the native job for original responsive images. Its handler calls `generate_responsive_images(media_id, "")`. Conversion-responsive variants run inside the conversion job.
- Register the configured library in the container with `with_services(|services| { services.instance(library); })`. Ingestion, console commands and workers must resolve the same configuration.
- A custom job's queue, retry, timeout and middleware options remain native. A job without its own queue uses `Config::queue_name`; `Config::queue_connection` selects the connection. Inline execution uses native `dispatch_sync`.
- Custom handlers own their missing/deleted-media policy. The built-in job skips media that was deleted before execution.
