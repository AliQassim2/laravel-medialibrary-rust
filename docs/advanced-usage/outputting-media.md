---
title: Outputting media
weight: 5
---

If you want to output your `media` instance to the browser, you may use the `response` method.

```rust
let response = library.response(&media, "", false)?;
```

By passing `false`, your browser is instructed to download the file with the `attachment` Content-Disposition.

If you want to output your `media` instance to your browser, but want to inline render it, you may pass `true`.

```rust
let response = library.response(&media, "", true)?;
```

This instructs your browser to inline render the file by setting the Content-Disposition to `inline`. Both responses use a streaming adapter to ensure low memory usage.

If you want to output a conversion of the media, pass the conversion name.

```rust
let response = library.response(&media, "thumb", true)?;
```

To choose an available conversion, check `has_generated_conversion` in your preferred order and pass the first generated name to `response`. Use `""` if none is ready.
