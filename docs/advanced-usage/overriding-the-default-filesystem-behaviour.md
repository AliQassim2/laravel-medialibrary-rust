---
title: Overriding default filesystem behavior
weight: 10
---

The `Storage` type contains the behavior for actions like adding files and deleting files. It applies these actions to the disks (local, S3, etc.) that you configured.

To change that behavior, implement the framework `Disk` trait and register your adapter with `storage.add("media", &mut disk)` before constructing the library.

Implement `read`, `write`, `write_with_headers` and `files` for streaming uploads and maintenance. The default `get` and `put` compatibility methods buffer file contents; use the streaming methods for large files.

For directory or filename changes, use a [path generator](using-a-custom-directory-structure.md) or [file namer](naming-files.md) instead.

Generally speaking you do not want to mess with this behavior, so only override it if you know what you're doing.
