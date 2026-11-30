---
title: Using your own model
weight: 4
---

A custom model allows you to add your own methods and fields.

The easiest way to use your own custom model is to embed the default `Media` type in a serializable type. Here's an example:

```rust
use serde::{Deserialize, Serialize};
use spatie_medialibrary::Media;

#[derive(Serialize, Deserialize)]
struct CreditedMedia {
    #[serde(flatten)]
    media: Media,
    #[serde(default)]
    credit: String,
}

let mut media_item = library.find_as::<CreditedMedia>(id).await?;
media_item.credit = "Jane Doe".into();
library.save_as(&mut media_item).await?;
```

Load it with `library.find_as::<CreditedMedia>(id)`. Change its fields and call `library.save_as(&mut media)` to save it. Custom fields are preserved when conversions or maintenance update the media record.

For model-specific collections and conversions, implement [`HasMedia`](../basic-usage/preparing-your-model.md) on the owner. Owner references accept integer or string/UUID keys.
