---
title: Consuming events
weight: 8
---

The package dispatches typed events through the native framework dispatcher:

- `MediaEvent { name, media }` retains the generic lifecycle notifications. Names are `media.added`, `media.deleted`, `media.conversion_will_start`, `media.conversion_completed` and `media.responsive_images_generated`.
- `ConversionWillStart { media, conversion }` carries the resolved conversion and its manipulations.
- `ConversionCompleted { media, conversion, path }` carries the persisted output path and updated snapshot.
- `CollectionCleared { owner, collection, excluded }` fires after clearing a collection, including the IDs deliberately preserved by `clear_media_collection_except`.

Register listeners with `Application::configure().with_events(...)`:

```rust
use laravel::{Application, event::Event};
use spatie_medialibrary::MediaEvent;

let app = Application::configure()
    .with_events(|events, _| {
        events.listen(|event: Event<MediaEvent>| async move {
            println!("{}: {}", event.name, event.media.id);
        });
    })
    .create();
```

Ordinary native listeners inside a transaction run after commit and are discarded on rollback. They are not a durable event outbox. Listeners that opt into native at-dispatch delivery own their rollback behavior. See [transaction guarantees](../storage-and-delivery.md#transactions-and-retries).

Listen to the detailed conversion payload in the same way:

```rust
use laravel::{Application, event::Event};
use spatie_medialibrary::ConversionCompleted;

let app = Application::configure()
    .with_events(|events, _| {
        events.listen(|event: Event<ConversionCompleted>| async move {
            println!("{}: {} -> {}", event.media.id, event.conversion.name, event.path);
        });
    })
    .create();
```
