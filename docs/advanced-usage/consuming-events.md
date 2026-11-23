---
title: Consuming events
weight: 8
---

The media library fires events your application can listen for.

### MediaHasBeenAddedEvent

Listen for `media.added`. Its payload contains the saved `Media` record.

### ConversionWillStartEvent

Listen for `media.conversion_will_start`. Its payload contains the `media` and the `conversion` about to run.

### ConversionHasBeenCompletedEvent

Listen for `media.conversion_completed`. Its payload contains the `media` and the completed `conversion`.

### CollectionHasBeenClearedEvent

Listen for `media.collection_cleared`. Its payload identifies the owner, collection and any excluded media IDs.

## Sample usage

Register a listener before constructing the library. This one logs the path of each added file:

```rust
use spatie_laravel_contracts::Events;
use spatie_laravel_standin::adapters::LocalEvents;
use spatie_medialibrary::Media;
use std::sync::Arc;

let mut events = LocalEvents::default();
events.listen("media.added", Arc::new(|event| {
    let media: Media = serde_json::from_value(event.payload.clone())?;
    println!("file {} has been saved for media {}", media.original_path, media.id);
    Ok(())
}));
```

The library also emits `media.deleted` and `media.responsive_images_generated`. Events saved inside a transaction are delivered after commit, through `dispatch_outbox` or the worker. See [delivery guarantees](../../COMPATIBILITY.md#memory-concurrency-and-failure-guarantees) when a listener has external side effects.
