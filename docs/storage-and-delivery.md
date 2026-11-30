---
title: Storage and delivery guarantees
weight: 8
---

## Resource limits

File, stream, URL and base64 ingestion spool to private temporary files and use native disk streaming writes. Byte/string inputs, disk-to-disk ingestion, copy/move and `download` buffer at most the configured per-file limit. ZIP sources spool to temporary files before archive output; ZIP responses then use bounded producer queues rather than buffering the complete archive. Metadata and ZIP central directories scale with entry count.

Raster transforms still require decoded image memory. Decoder limits are 32,768 pixels per axis, 64 million pixels and 256 MiB allocation. Native output reads stop at 256 MiB plus one byte. These are not OS sandbox or process-wide memory limits.

<a id="paths-urls-and-html"></a>

## Paths, URLs and HTML

Keys reject traversal, absolute paths, backslashes, colons and control characters. Filename strategies cannot return directories. Persisted paths continue to work after changing strategies. Originals include a UUID below the generated directory; derivative attempts have unique keys, preventing a rolled-back ID or stale worker from overwriting another file.

URLs and temporary URLs come from the real disk. Enable the real framework's S3 feature and configure its backend for S3; no cloud backend is implemented here. Local/private disks may not support signed URLs. Cloud service behavior has not been qualified by these tests.

The HTTP downloader verifies TLS, has a 30-second timeout, accepts only HTTP(S) without credentials, and caps bytes. It does not enforce an SSRF allowlist. Supply an application downloader for untrusted URLs.

HTML output escapes values and rejects event handlers, reserved attributes and inline styles. Placeholder URIs must be base64 raster images. ZIP paths reject traversal.

<a id="transactions-and-retries"></a>

## Transactions and retries

Media rows use the framework's real transaction context, including nested savepoints. Metadata updates compare revisions and reject stale values. Concurrent conversion updates reject conflicts rather than silently overwriting another result; the real worker retries them. Apps should retry a failed concurrent operation explicitly.

The framework holds queue dispatch and ordinary event listeners until commit and discards them on rollback. **This is not an atomic SQL outbox.** A process crash between SQL commit and native queue push can lose pending work. Queue dispatch failure after commit leaves durable media that needs reconciliation or regeneration. This package does not recreate an outbox or claim exactly-once delivery.

File deletion is a native retryable job; deleting a media row does not immediately remove its files. Run `queue:work --queue=media`. Owner delete hooks must run inside the owner's transaction. No native soft deletes are available.

SQL and disks are not atomic. Rollbacks or interrupted transforms can leave unreferenced files; regeneration can leave superseded derivative keys. Rename preserves the old original until commit. Cleanup deletes exact keys, not shared directories. Stop writers and workers, back up storage, and sweep only an explicitly package-owned prefix. Never infer ownership of a shared root.

Immediate conversions run after commit. An error then does not mean the original was rolled back. Reload the existing ID before retrying. Deferred scheduling is unsupported and returns an error instead of running synchronously under a misleading name.

<a id="application-integration"></a>

## Application integration

Register `MediaServiceProvider` and use the native `Config`, disks, ORM, events and worker. Authentication, routing, tenant selection, process supervision and mail transport belong to the app. Framework mail attachments can refer to storage, but native SMTP delivery is absent. Blade and translation services are not available; this package does not emulate them.

The stand-in's database and queue schemas are incompatible. There is no automatic production-data importer. Back up and migrate existing rows/files explicitly before switching.
