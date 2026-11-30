---
title: Maintenance and workers
weight: 20
---

`MediaServiceProvider` registers native framework console commands. Run them in your application's binary with its real database/disks and configured `MediaLibrary`. The optional `runtime` feature builds a minimal framework application, not the old JSON-configured stand-in.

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

Call `generate_responsive_images(id, conversion).await` explicitly to regenerate responsive variants. There is no owner-orphan inference, stale-definition cleaner or rate-limit adapter. Removing obsolete unreferenced files uses the prefix sweep below.

## Clean safely

```sh
your-app media-library:clean public --exclusive-prefix=media --dry-run --force
```

The disk and explicit prefix are required. Stop all writers and workers before scanning. All persisted references on that disk protect files, irrespective of model/collection. Review dry-run output before removing `--dry-run`. Only sweep a prefix owned exclusively by this package.

Production maintenance requires `--force`. Commands fail on errors; there is no interactive confirmation.

<a id="run-the-durable-worker"></a>

## Run the native worker

```sh
your-app queue:work --queue=media
your-app queue:work --queue=media --stop-when-empty
```

Framework serialization, reservations, retries and failed-job handling own job execution. Conversion jobs have three attempts and a five-second backoff; cleanup jobs have five attempts. Configure supervision in the application. There is no package-specific `media-library:work`, external queue contract, JSON runtime config or deferred work drain.

See [transaction and retry limits](../storage-and-delivery.md#transactions-and-retries), especially the commit-to-dispatch crash window.
