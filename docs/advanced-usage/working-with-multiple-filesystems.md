---
title: Working with multiple filesystems
weight: 1
---

Configure named disks through the real application's `config.filesystems`. The library resolves them with `laravel::storage::disk`, not a separate registry.

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .storing_conversions_on_disk("conversions")
    .to_media_collection("images", Some("public")).await?;
assert_eq!(media.disk, "public");
assert_eq!(media.conversions_disk, "conversions");
```

```rust
library.config.disk = "public".into();
library.config.conversions_disk = Some("conversions".into());
```

The adder overrides collection settings, which override global defaults. With no derivative disk, conversions stay on the original's disk. All examples use real local disks; they do not pretend a local directory is S3.

Enable the real framework's S3 feature and configure its native S3 backend for object storage. Live cloud credentials and qualification belong to the app. The old fake runtime's Azure/GCP adapters are removed and are not provided by this integration.
