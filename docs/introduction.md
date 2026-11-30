---
title: Introduction
weight: 1
---

Associate files with persisted framework models. After [application setup](installation-setup.md), derive the owner with `HasMedia::media_owner` and add a file:

```rust
let owner = article.media_owner()?;
let media = library.add_media(&owner, &path_to_file)?
    .preserving_original()
    .to_media_collection("images", None).await?;
let url = library.get_url(&media, "").await?;
```

Configure collections and conversions on real [ORM models](basic-usage/preparing-your-model.md) or register definitions directly. Conversions use the real native queue worker by default. Files use the real application's named disks; the package has no separate framework runtime.

See [requirements](requirements.md) and [delivery guarantees](storage-and-delivery.md) before deploying.
