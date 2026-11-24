---
title: Customising Database Connections
weight: 13
---

### Media model connection

Pass the database connection to `MediaLibrary::new`. To store media in a tenant database, pass that tenant's `Database` adapter and run `MediaMigration` on it.

### Parent model connection

Use the same connection for the owner and its media when their changes should share a transaction. The connection is passed explicitly; it is not selected from a property on the owner.

After an outer transaction commits, call `dispatch_outbox` or let the worker deliver its jobs. See [transaction guarantees](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#memory-concurrency-and-failure-guarantees) for rollback and file cleanup.
