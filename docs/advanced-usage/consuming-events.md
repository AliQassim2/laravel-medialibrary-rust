---
title: Consuming events
weight: 8
---

The package dispatches a real typed `MediaEvent` through the framework dispatcher. It contains `name` and `media`, not an erased stand-in JSON payload. Names are `media.added`, `media.deleted`, `media.conversion_will_start`, `media.conversion_completed` and `media.responsive_images_generated`.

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
