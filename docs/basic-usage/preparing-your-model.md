---
title: Preparing your model
weight: 1
---

To associate media with a model, the model must implement the `HasMedia` trait:

```rust
use serde::{Deserialize, Serialize};
use spatie_laravel_contracts::database::{Model, ModelObserver};
use spatie_medialibrary::{HasMedia, MediaObserver, ModelRef};

#[derive(Serialize, Deserialize)]
struct YourModel { id: Option<i64> }

impl Model for YourModel {
    const TABLE: &'static str = "your_models";
    fn id(&self) -> Option<i64> { self.id }
    fn set_id(&mut self, id: i64) { self.id = Some(id); }
    fn observers() -> Vec<Box<dyn ModelObserver>> {
        vec![Box::new(MediaObserver::default())]
    }
}

impl HasMedia for YourModel {
    fn media_owner(&self) -> ModelRef {
        self.reference().expect("persist the model before adding media")
    }
}
```

Your model repository is `Models::<YourModel>::new(&mut database, &events)`. Its `find` method loads a persisted model. `reference()` returns the owner passed to the media library. Create your model's table in a migration before saving models.

The media library can generate thumbnails and other derived images for you. To do this, add `media_conversions` to your model:

```rust
use spatie_medialibrary::{Conversion, Fit, HasMedia, Media, ModelRef};

struct YourModel { id: i64 }

impl HasMedia for YourModel {
    fn media_owner(&self) -> ModelRef { ModelRef::new("your_models", self.id) }

    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        vec![Conversion::new("preview")
            .fit(Fit::Contain, 300, 300)
            .non_queued()]
    }
}
```

Register the model with `library.register_model(your_model)` before adding files to use its conversions. The `MediaObserver` above removes its media when the model is deleted. Soft deletion preserves the files. You can also use a `ModelRef` directly when you don't need model-specific collections or conversions.
