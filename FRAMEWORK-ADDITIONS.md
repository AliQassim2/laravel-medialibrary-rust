# Framework integration

This package uses the crates.io `laravel-rust = 0.1.0`. The bundled contracts and stand-in runtime have been removed. No patches to the framework or replacement framework services are required.

- Media rows use `#[laravel::model::model] MediaRecord`, native queries and JSON columns.
- Schema uses `db::migrations!`, registered by `service_provider()`.
- Transactions use `db::transaction`, nested savepoints and `db::after_commit`.
- Files use `storage::disk`, local disks and configured framework backends.
- Jobs use `Queueable`, `#[queue::job]`, native dispatch and `queue:work`.
- Events use `MediaEvent`, `event::Event` and native listener registration.
- App integration uses a `ServiceProvider`, `Config` section, container singleton and native console commands.
- HTTP and mail use native `UploadedFile`, `FileResponse`, `Streamed` and storage `Attachment`.

`ModelRef` is only the media package's polymorphic owner identifier, derived from real model metadata. It does not implement another ORM. Path/name/conversion/removal strategies remain package responsibilities.

- `MediaModel` maps typed native model columns to the media snapshot, allowing a custom table, creating hooks and additional columns. Revision-checked updates and deletes use native bulk queries rather than per-row hooks.
- `conversion_job(...)` and `responsive_job(...)` select real native `Job` types. Their queue, retries, timeout and middleware remain framework-owned; package configuration selects the queue connection.
- Provider environment defaults populate a native configuration section before application overrides. The library singleton reads the final section, not a separate set of defaults.
- Conversion-started/completed events carry the resolved conversion; collection-cleared events carry the owner, collection and excluded IDs. Normal native delivery waits for commit.

Known framework gaps are handled explicitly, not by restoring a stand-in:

- Native soft deletes are absent. Applications opt into hard-delete cleanup through real pre-delete hooks inside a transaction.
- Native queue dispatch is held until commit, but is not an atomic SQL outbox. A commit-to-push crash window remains.
- There is no package-supported after-response deferred scheduler. Deferred definitions return an error; use queued or immediate work.
- Arbitrary per-object write headers and the old Azure/GCP adapters are not part of this integration. Configure backends actually supported by the framework.
- SMTP is absent. Attachments use native storage descriptors; delivery belongs to a supported application transport.
- Blade and localization are absent. HTML generation uses the package's existing helper and browser assets, with no fake template engine.

See [compatibility](COMPATIBILITY.md), [installation](docs/installation-setup.md) and [transaction limits](docs/storage-and-delivery.md).
