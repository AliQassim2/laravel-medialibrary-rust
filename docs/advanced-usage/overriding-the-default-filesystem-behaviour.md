---
title: Overriding default filesystem behavior
weight: 10
---

The media library uses the disks registered in `Storage` to read, write and delete files.

To change that behavior, implement the framework `Disk` trait and register your adapter with `storage.add("media", &mut disk)` before constructing the library.

Implement `read`, `write`, `write_with_headers` and `files` for streaming uploads and maintenance. The default `get` and `put` compatibility methods buffer file contents; use the streaming methods for large files.

For directory or filename changes, use a [path generator](using-a-custom-directory-structure.md) or [file namer](naming-files.md) instead.
