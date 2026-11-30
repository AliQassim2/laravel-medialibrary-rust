---
title: Adding files
weight: 1
---

Start an adder with an owner and input, configure it, then finish asynchronously:

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .using_name("Photo")
    .with_custom_properties(json!({"credit": "Ada"}))
    .preserving_original()
    .to_media_collection("images", None).await?;
```

## Sources

| Method | Input and result |
|---|---|
| `add_media(owner, path)?` | Local file, source removed after commit |
| `copy_media(owner, path)?` | Local file, source preserved |
| `add_media_from_bytes(owner, name, bytes)` | Owned in-memory bytes |
| `add_media_from_string(owner, text)` | UTF-8 bytes, default name `text.txt` |
| `add_media_from_stream(owner, name, reader)?` | `Read`, bounded temporary spool |
| `add_media_from_base64(owner, name, encoded)?` | Strict base64 or base64 data URI |
| `add_media_from_url(owner, url).await?` | HTTP(S), capped download; app owns SSRF rules |
| `add_media_from_disk(owner, disk, key).await?` | Real disk; source removed after commit |
| `add_media_from_upload(owner, &upload)?` | Real framework `UploadedFile`, source preserved |

Multipart parsing belongs to the framework. Iterate real uploaded-file values for multiple uploads; no stand-in HTTP parser remains.

```rust
let media = library.add_media_from_stream(&your_model, "readme.txt", std::io::Cursor::new("hello"))?
    .using_file_name("greeting.txt")
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"hello");
```

## Options

`using_name`, `using_file_name`, `preserving_original`, `with_custom_properties`, `with_manipulations`, `storing_conversions_on_disk`, `with_responsive_images` and `set_order` configure the adder. Arbitrary object write headers are not supported by the real disk API and are no longer accepted.

`to_media_collection(collection, disk).await?` validates and persists the file. An explicit disk overrides the collection/default disk. A native cloud disk must already be configured in the application; the package does not ship cloud adapters.
