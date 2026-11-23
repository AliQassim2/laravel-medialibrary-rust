---
title: Scope and limits
weight: 2
---

This is a local preparation tool. It does not claim Laravel feature parity or binary/source compatibility. There is no access to a target Rust framework API and no evidence that these chosen interfaces match it.

The five proposed packages informed the original shared surface. The table describes that planning boundary, not the current status of sibling package ports:

| Candidate | Shared building blocks available | Work still needed after approval |
|---|---|---|
| package-tools | Providers, config, command registry, schema/migration contracts | Package metadata DSL, publishing, discovery, views, assets, routes, translations |
| ignition | Error-reporting and rendering boundaries, events | Error UI, stack/context capture, log/query/job instrumentation, safe solution execution, external reporting |
| permission | Gate context, cache, model/pivot persistence, composite unique constraints | Roles/permissions, relationships, guards/teams behavior, invalidation, middleware, Blade integration |
| activitylog | Model lifecycle notifications, JSON attributes, polymorphic references, transactions, scoped services | Dirty tracking, activity records, actor context, batching, reliable after-commit audit events |
| medialibrary | Streaming local/cloud disks, HTTP/multipart, MIME attachments, model observers, transactional outbox, durable queue | Package-owned media collections, image/video engines, responsive images and worker handlers |

SQL support is SQLite only. The schema API creates tables but does not alter/drop them or express foreign keys, nonunique indexes, or database-specific features. Internal rows use integer IDs; polymorphic owner references accept integer and string/UUID keys. Migration names are journaled without checksums; migrations are forward-only and independent, not one atomic batch. SQLite uses immediate write transactions and nested savepoints. Other adapters must preserve isolation for compare-and-swap and outbox reservations.

Providers, the container, event dispatcher, database, disk, queue, and reporter are caller-owned application objects. Services themselves use `Send + Sync`, and the memory cache uses a mutex. The HTTP server is blocking, not an async application runtime. Independent database connections coordinate through SQLite locks; application objects are not a shared request pool. The design does not promise dependency autowiring, global facades, an ORM query language, collection macros, validation, scheduling, translations, view compilation, or filesystem publishing.

The SQLite adapter is caller-owned and passed to `Models` explicitly. Its connection is not `Send + Sync`, so it cannot be bound directly in the typed service container. The application's persistence boundary owns it rather than hiding it in a global database facade. A concurrent framework adapter will need a connection pool and a deliberate transaction scope.

The HTTP layer does not provide a router, authentication, TLS termination, mail transport or a view engine. Cloud adapters use provider SDKs; live-provider qualification requires application credentials. Streaming bounds concern file-byte buffers, not whole-process RSS. Native processors and worker supervision belong to packages and deployment configuration. Durable jobs are at least once and have no heartbeat; do not assume exactly-once side effects or a distributed transaction with storage.

Error rendering produces JSON data, not a rendered error UI. No private roadmap details or target release claims belong in these files. Keep all code and docs local until publication is explicitly approved.
