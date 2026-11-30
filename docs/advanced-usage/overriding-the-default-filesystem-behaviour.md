---
title: Filesystem behavior
weight: 10
---

All file operations use `laravel::storage::disk(name)` directly. Configure native disks in `config.filesystems`; there is no package `Storage` registry or replacement `Disk` trait. Local and S3 behavior belongs to the framework, not this package.

Use a [path generator](using-a-custom-directory-structure.md), [file namer](naming-files.md) or [removal strategy](using-a-custom-file-removal-strategy.md) for package-specific policies. Per-object arbitrary storage headers are not exposed by framework 0.1.0's disk writes, so the old `add_custom_headers` API has been removed rather than silently dropping headers.
