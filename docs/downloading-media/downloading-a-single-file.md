---
title: Downloading a single file
weight: 1
---

You can download a single media file by returning a response from your download handler:

```rust
let response = library.response(&media, "", false)?;
```

The response instructs the browser to download the file using its filename and MIME type. It streams the file rather than loading it all into memory.

Pass a conversion name instead of `""` to download a conversion. Use `stream(&media, "")` if your HTTP server needs a reader rather than a framework response.

## Are you a visual learner?

Watch [Downloading files](https://www.youtube.com/watch?v=cVcN03MWTb4).
