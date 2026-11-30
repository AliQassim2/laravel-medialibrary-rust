# Media library integration status

The package now runs on the real framework rather than the bundled stand-in. Its ORM model, migration, disks, events, queue and console commands use native APIs.

The [compatibility inventory](COMPATIBILITY.md) records breaking changes, framework gaps and verification boundaries. Read it before upgrading an existing application. The old framework's outbox, cloud adapters and soft-delete claims no longer apply.

Core file association, conversions, collections, responsive images and exports remain package features. Integration tests use real SQLite databases, local storage and the native database queue worker. No fake framework is used in tests.
