---
title: Using your own model
weight: 4
---

A custom media type lets you add your own fields and methods. Embed `Media` in a serializable type:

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
```

Load it with `library.find_as::<CreditedMedia>(id)`. Change its fields and call `library.save_as(&mut media)` to save it. Custom fields are preserved when conversions or maintenance update the media record.

For model-specific collections and conversions, implement [`HasMedia`](../basic-usage/preparing-your-model.md) on the owner. Owner references accept integer or string/UUID keys.
