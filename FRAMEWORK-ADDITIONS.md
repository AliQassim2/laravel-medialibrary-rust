# Runtime contracts

Media Library depends on the contracts crate included under `framework/`. Applications can replace the concrete adapters without changing media storage or conversion logic.

## Filesystems

`Disk::read`, `write`, `write_with_headers`, `files`, `url` and `temporary_url` provide streaming I/O, object headers, listing and public or signed URLs. Buffered defaults are available for small custom adapters.

`LocalDisk` stores logical keys with atomic replacement and streaming I/O. `CloudDisk` supports S3-compatible services, Azure Blob and Google Cloud Storage through provider SDK builders. It streams reads and multipart writes and supports metadata, listing and signed URLs. Credentials use the provider's credential chain.

## HTTP and mail

`http::{Request, Response, Upload, Attachment}` provide owned streaming bodies, response headers and MIME/base64 attachments. `http::Server` is a blocking socket server. `http::upload` enforces a whole-request limit and spools a named multipart field to a private temporary file.

## Models and persistence

`ModelKey` distinguishes integer and string owner keys. `Model::reference` can supply UUID keys and morph aliases. `ModelObserver`, `Model::observers`, `Deletion`, `Models::soft_delete` and `delete_with` provide transactional lifecycle hooks. Register `MediaObserver` once for automatic hard-delete cleanup.

`Database::compare_and_swap`, `in_transaction` and keyset pagination support revision checks and durable jobs. The SQLite adapter uses immediate write transactions, a busy timeout and nested savepoints. Other adapters must preserve the same isolation and rollback semantics.

## Queues and time

`ReservedJob` and `DurableQueue` support leased reservations, attempt-aware acknowledgement, delayed retries and failure recording. `SqliteQueue` is a standalone durable transport. `DatabaseQueue` shares the caller's transaction for the outbox.

`SystemClock` supplies Unix-epoch time for persisted timestamps and job availability. A test clock is also available.

## Image processing

Image processing and media job handlers belong to the package. `RasterProcessor` handles basic still-image operations in process and uses `NativeProcessor` for advanced operations and GIF/WebP animation. Explicit generators handle PDF, SVG, video and AVIF rasterization. Install native tools separately.

See [compatibility](COMPATIBILITY.md) for resource limits, transaction boundaries and delivery guarantees.
