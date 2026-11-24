---
title: Consuming events
weight: 8
---

The media library will fire the following events that your handlers can listen for:

### MediaHasBeenAddedEvent

This event is fired after a file has been saved to disk.

Listen for `media.added`; its payload contains the `Media` object of which the file has been stored.

### ConversionWillStartEvent

This event is fired right before a conversion will start.

Listen for `media.conversion_will_start`. Its payload contains two properties:

- `media`: the `Media` object of which a conversion will be started.
- `conversion`: the `Conversion` that will start.

### ConversionHasBeenCompletedEvent

This event is fired when a conversion has been completed.

Listen for `media.conversion_completed`. Its payload contains two properties:

- `media`: the `Media` object of which a conversion has been completed.
- `conversion`: the `Conversion` that has just been completed.

### CollectionHasBeenClearedEvent

This event will be fired after a collection has been cleared.

Listen for `media.collection_cleared`. Its payload identifies the owner, collection and any excluded media IDs.

## Sample usage

First you must create a listener. Here's one that will log the paths of added media. Register it before constructing the library:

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

The library also emits `media.deleted` and `media.responsive_images_generated`. Events saved inside a transaction are delivered after commit, through `dispatch_outbox` or the worker. See [delivery guarantees](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#memory-concurrency-and-failure-guarantees) when a listener has external side effects.
