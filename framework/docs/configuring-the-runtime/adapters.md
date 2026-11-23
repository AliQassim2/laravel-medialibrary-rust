---
title: Infrastructure adapters
weight: 1
---

Choose and inject these implementations at application startup. There is no silent fallback to an in-memory service.

| Contract | Included adapter | Local behavior |
|---|---|---|
| `Cache` | `MemoryCache` | JSON values, TTL expiry at the deadline, explicit forget, injected monotonic clock |
| `Events` | `LocalEvents` | Named listeners run in registration order; the first error stops dispatch |
| `Gate` | `LocalGate` | Named policy closures receive principal id, guard, tenant, and resource; unknown abilities deny |
| `Disk` | `MemoryDisk` | Byte-preserving relative keys; rejects absolute paths, traversal segments, empty segments, backslashes, drive prefixes, and NUL |
| `Queue` | `MemoryQueue` | FIFO within each named queue; pop removes a job; no retries or acknowledgements |
| `Reporter` | `MemoryReporter` | Captures reports locally; no network requests |
| `ExceptionRenderer` | `JsonExceptionRenderer` | Status 500 with a generic production message; includes the supplied error text only when debug is explicitly true |

The gate does not implement roles or permissions. Policy authors must compare guards and tenants where required; the generic gate does not infer authorization semantics. The default-deny behavior is not a replacement for reviewing policies.

`MemoryDisk` and `MemoryQueue` remain test fixtures. For file storage use `filesystem::LocalDisk`, which streams, atomically replaces files, checks symlinks and can generate public URLs. `cloud::CloudDisk` wraps S3-compatible, Azure Blob and Google Cloud SDK backends with multipart streaming, metadata, listing and signing. Protect the local root from hostile concurrent changes and configure cloud credentials through provider chains. MIME detection and conversion binaries belong to the package.

For durable jobs use `queue::SqliteQueue` or `queue::DatabaseQueue`. The latter uses the caller's `Database` and participates in its transaction, so packages can persist records and outbox jobs together. Both implement leased reservation, attempt-aware acknowledgement, retry and failure inspection. Handlers and their worker loop belong to the consuming package. Configure leases longer than complete jobs; neither queue renews them automatically. Delivery is at least once.

`http::Server` is a blocking socket adapter for the framework's streaming request/response contracts. `http::upload` spools bounded multipart requests, and `http::Attachment` streams MIME/base64. Routing, authorization, TLS termination and mail transport remain application-owned.

The memory cache, event registry, memory disk, memory queue, and memory reporter have no size limits. Expired cache entries are removed when read or overwritten; there is no background eviction. Use these fixtures only in bounded local tests. Reports and debug messages are not redacted automatically. The error renderer emits JSON data, not an HTML error page.
