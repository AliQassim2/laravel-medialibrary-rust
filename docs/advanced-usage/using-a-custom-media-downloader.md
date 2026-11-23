---
title: Using a custom media downloader
weight: 6
---

`add_media_from_url` uses an HTTP client to download the file. If the file is behind a firewall or needs authentication headers, register your own `Downloader` with `library.downloader(...)`.

Implement `download(url, maximum)` to return a filename and bytes. For large files, also implement `stream(url, maximum)` to return a filename and an owned `Read + Send` reader.

## Using an HTTP client

Store your configured HTTP client in the downloader and use it to fetch the URL. In tests, register a downloader that returns fixture bytes instead:

```rust
use spatie_medialibrary::{Downloader, Result};

struct FixtureDownloader;

impl Downloader for FixtureDownloader {
    fn download(&self, _url: &str, _maximum: u64) -> Result<(String, Vec<u8>)> {
        Ok(("fixture.txt".into(), b"file contents".to_vec()))
    }
}
```

The library still checks the resulting file against its size and collection rules. See [URL security](../../COMPATIBILITY.md#intentional-safety-differences) before accepting user-supplied URLs.
