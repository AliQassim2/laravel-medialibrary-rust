---
title: Customising database connections
weight: 13
---

`MediaRecord` uses the real ORM's default connection in the current application context. Configure `config.database.default` and `config.database.add_connection` before creating the application. Run the package migration on that connection.

Keep owners and media on the same native connection when their changes should share a transaction. This package does not accept a stand-in `Database` or dynamically select tenants from owner metadata. Multi-tenant apps must establish their native connection context before using the library, and separately verify cross-database behavior. Integration tests cover SQLite only.
