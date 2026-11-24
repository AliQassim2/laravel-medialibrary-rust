---
title: Storage and delivery guarantees
weight: 8
---

## Resource limits

File, stream, URL, base64 and disk ingestion spool to private temporary files. Local and cloud adapters stream file bytes. Cloud multipart uploads buffer 8 MiB parts with concurrency one; HTTP ZIP delivery uses an eight-chunk queue with chunks no larger than 64 KiB. Metadata, directory listings and ZIP central directories scale with entry count. Byte/string inputs, `download` and custom buffered adapters hold their bytes in memory.

Raster transforms require decoded image memory. The default decoder limits axes to 32,768 pixels, total pixels to 64 million and decoder allocation to 256 MiB. Native output reads stop at 256 MiB plus one byte. Native tools receive limits and deadlines, but these are not process-wide memory limits or an OS sandbox. Isolate native tools when processing hostile content.

<a id="paths-urls-and-html"></a>

## Paths, URLs and HTML

Storage keys reject absolute paths, traversal, backslashes, colons and control characters, including keys returned by custom strategies. File names cannot contain directories. Safe spaces and `#` are preserved and encoded in URLs. Custom path strategies must give different media distinct output keys.

The default downloader accepts HTTP(S) without embedded credentials, verifies TLS, times out after 30 seconds and stops at the configured size limit plus one byte. It is not SSRF protection: it does not block private addresses or redirects to them. Implement a custom `Downloader` for authentication and network allowlists.

Generated HTML escapes values and rejects event handlers, invalid attribute names, inline `style` and overrides of `src`, `srcset`, `alt` and `sizes`. Use `class`, `loading` and `data-*` for customization, or render a trusted template explicitly. ZIP prefixes reject traversal and absolute paths. Response headers reject control characters and encode attachment filenames.

<a id="transactions-and-retries"></a>

## Transactions and retries

SQLite immediate transactions serialize collection retention and ordering. Metadata writes reject stale revisions. Conversion commits merge current metadata and reject work if storage identity or media-specific manipulations changed. Replacement database adapters must provide the same isolation.

Media rows, retention decisions, events and serialized jobs share one SQL transaction. Workers cannot consume jobs inside an application transaction. Call `dispatch_outbox` after an outer commit or run the worker. Delivery is at least once: a crash between an external side effect and acknowledgement can replay it. Make consumers idempotent. There is no heartbeat; set leases longer than complete processing, including native programs and uploads.

SQL and external disks do not share a distributed transaction. A rollback after a file write can leave an unreferenced file. A disk failure during multi-file deletion can leave partial cleanup. Direct deletion preserves the record on cleanup failure; transactional deletion and retention keep a durable cleanup job. Removal uses exact persisted keys, never recursive removal of a shared directory. Empty directories can remain.

Reconcile only explicit package-owned prefixes with writers stopped. Never infer ownership of a shared disk root. Conversion or event failure after ingestion does not roll back the original. Retry by existing media ID rather than repeating ingestion.

<a id="application-integration"></a>

## Application integration

Owner references accept integer and string/UUID keys. The supplied repository uses integer internal row IDs and JSON extension fields. Migrating an existing media table requires an explicit schema and data migration.

Register `MediaObserver` once for automatic hard-delete cleanup. Register current model snapshots in ingestion and maintenance processes. Queued jobs contain their conversion definitions. Credentials, routing, authentication, TLS termination and process supervision belong to the application. Commercial upload components and temporary uploads are not included.
