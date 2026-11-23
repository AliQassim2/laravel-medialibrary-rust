---
title: Outputting media
weight: 5
---

Use `response` to send a media file to the browser:

```rust
use spatie_laravel_contracts::http::Response;
use spatie_medialibrary::{MediaLibrary, Media, Result};

fn download(library: &MediaLibrary<'_>, media: &Media) -> Result<Response> {
    library.response(media, "", false)
}
```

Passing `false` sets `Content-Disposition: attachment` so the browser downloads the file. Pass `true` to display it inline.

Both responses stream the file. Pass a conversion name, such as `"thumb"`, instead of `""` to send a converted image.

To choose an available conversion, check `has_generated_conversion` in your preferred order and pass the first generated name to `response`. Use `""` if none is ready.
