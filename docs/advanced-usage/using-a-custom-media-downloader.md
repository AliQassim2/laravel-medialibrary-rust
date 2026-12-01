---
title: Using a custom media downloader
weight: 6
---

- `add_media_from_url` uses a dedicated Laravel HTTP client by default. Connections are pooled per downloader, and native HTTP fakes and tracing apply.
- Responses stream into temporary files without buffering the whole body. The downloader counts bytes across chunks, rejects oversized responses even without a trustworthy `Content-Length`, and limits the entire download to 30 seconds.
- Only HTTP(S) URLs without embedded credentials are accepted. Redirects remain enabled. The application must enforce its own SSRF policy, including redirect destinations.
- Implement `Downloader` and register it with `library.downloader(...)` for authentication, custom headers or network policy.
- Implement `download(url, maximum)` to return a filename and bytes. For large files, also implement `stream(url, maximum)` to return a filename and an owned `Read + Send` reader.
- Existing synchronous implementations run on a blocking worker. Async implementations can override `fetch(self: Arc<Self>, url: String, maximum: u64)` and return a boxed future containing a filename and an owned `tempfile::NamedTempFile`. Keep reads bounded and flush writes before returning. The library rechecks the final size and rewinds the file before ingestion.
- Direct calls to `HttpDownloader::default().download(...)` or `.stream(...)` remain synchronous and do not use native HTTP fakes. Use `add_media_from_url(...).await` for Laravel integration.

## Testing URL ingestion

- Fake the outgoing HTTP request and check the stored media through the public API:

```rust
use laravel::http::client;

let http = client::fake()
    .with("https://files.example/note.txt", "downloaded contents")
    .prevent_stray_requests();
let media = library.add_media_from_url(&your_model, "https://files.example/note.txt")
    .await?.to_media_collection("documents", None).await?;
assert_eq!(media.file_name, "note.txt");
assert_eq!(library.download(&media, "").await?.bytes, b"downloaded contents");
http.assert_sent_count(1);
```

## Using an HTTP client

- Store a configured client in the downloader, or return a deterministic fixture in tests:

```rust
use spatie_medialibrary::{Downloader, Result};

struct FixtureDownloader;

impl Downloader for FixtureDownloader {
    fn download(&self, _url: &str, _maximum: u64) -> Result<(String, Vec<u8>)> {
        Ok(("fixture.txt".into(), b"file contents".to_vec()))
    }
}

library.downloader(FixtureDownloader);
let media = library.add_media_from_url(&your_model, "fixture://note").await?
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"file contents");
```

- The library checks the resulting file against size and collection rules. Read [URL security](../storage-and-delivery.md#paths-urls-and-html) before accepting user-supplied URLs.
