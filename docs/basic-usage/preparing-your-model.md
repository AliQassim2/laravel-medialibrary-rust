---
title: Preparing your model
weight: 1
---

To associate media with a model, implement `HasMedia`:

```rust
use spatie_medialibrary::{HasMedia, ModelRef};

struct Article { id: i64 }

impl HasMedia for Article {
    fn media_owner(&self) -> ModelRef {
        ModelRef::new("Article", self.id)
    }
}
```

Register the model with `library.register_model(article)` before adding files. You can also use a `ModelRef` directly when you don't need model-specific collections or conversions.

To generate a preview thumbnail, add a conversion to the model:

```rust
use spatie_medialibrary::{Conversion, Fit, HasMedia, Media, ModelRef};

struct Article { id: i64 }

impl HasMedia for Article {
    fn media_owner(&self) -> ModelRef { ModelRef::new("Article", self.id) }

    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        vec![Conversion::new("preview")
            .fit(Fit::Contain, 300, 300)
            .non_queued()]
    }
}
```

For automatic cleanup when a persisted model is deleted, return `Box::new(MediaObserver::default())` from its framework `Model::observers` method. Use the same model reference in `HasMedia` and `Model::reference`. Soft deletion preserves the files.
