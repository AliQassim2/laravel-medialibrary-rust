# Framework integration

This private package uses the real crates.io `laravel-rust = 0.1.0`. The bundled contracts and stand-in runtime have been removed. No patches to the framework or replacement framework services are required.

| Responsibility | Real framework API |
|---|---|
| Media rows | `#[laravel::model::model] MediaRecord`, native queries and JSON columns |
| Schema | `db::migrations!`, registered by `MediaServiceProvider` |
| Transactions | `db::transaction`, nested savepoints and `db::after_commit` |
| Files | `storage::disk`, real local disks and configured framework backends |
| Jobs | `Queueable`, `#[queue::job]`, native dispatch, `queue:work` |
| Events | `MediaEvent`, `event::Event`, native listener registration |
| App integration | `ServiceProvider`, `Config` section, container singleton, native console commands |
| HTTP and mail | Native `UploadedFile`, `FileResponse`, `Streamed` and storage `Attachment` |

`ModelRef` is only the media package's polymorphic owner identifier, derived from real model metadata. It does not implement another ORM. Path/name/conversion/removal strategies remain package responsibilities.

Known framework gaps are handled explicitly, not by restoring a stand-in:

- Native soft deletes are absent. Applications opt into hard-delete cleanup through real pre-delete hooks inside a transaction.
- Native queue dispatch is held until commit, but is not an atomic SQL outbox. A commit-to-push crash window remains.
- There is no package-supported after-response deferred scheduler. Deferred definitions return an error; use queued or immediate work.
- Arbitrary per-object write headers and the old Azure/GCP adapters are not part of this integration. Configure backends actually supported by the framework.
- SMTP is absent. Attachments use native storage descriptors; delivery belongs to a supported application transport.
- Blade and localization are absent. HTML generation uses the package's existing helper and browser assets, with no fake template engine.

See [compatibility](COMPATIBILITY.md), [installation](docs/installation-setup.md) and [transaction limits](docs/storage-and-delivery.md).
