---
title: Regenerating images
weight: 4
---

Changed definitions do not rewrite existing files automatically. Register the current definitions in your application's resolved library, then use its native console command:

```sh
your-app media-library:regenerate Article photos --only=thumb,preview --only-missing --queue-all --force
```

Use `--ids=1,2`, `--starting-from-id=100`, and `--exclude-starting-id` for selection. Omit `--queue-all` for in-command execution. Production commands require `--force`. See [maintenance](../advanced-usage/maintenance.md).

```rust
let regenerated = library.regenerate(id, &["thumb"], false).await?;
assert!(regenerated.has_generated_conversion("thumb"));
```

An empty name slice selects all definitions; the final argument selects missing-only. Call `generate_responsive_images(id, conversion).await?` for responsive variants. Superseded derivative files are reclaimed by an explicit-prefix sweep with writers stopped.
