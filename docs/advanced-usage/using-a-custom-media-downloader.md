---
title: Using a custom media downloader
weight: 6
---

By default, when using the `add_media_from_url` method, the package internally uses an HTTP client to download the media. In some cases though, the media can be behind a firewall or you need to attach specific headers to get access.

To do that, you can specify your own media downloader by creating a type that implements the `Downloader` trait. Register it with `library.downloader(...)`.

Implement `download(url, maximum)` to return a filename and bytes. For large files, also implement `stream(url, maximum)` to return a filename and an owned `Read + Send` reader.

## Using an HTTP client

Store your configured HTTP client in the downloader and use it to fetch the URL. This then makes it easier in tests to mock the download of files:

```rust
use spatie_medialibrary::{Downloader, Result};

struct FixtureDownloader;

impl Downloader for FixtureDownloader {
    fn download(&self, _url: &str, _maximum: u64) -> Result<(String, Vec<u8>)> {
        Ok(("fixture.txt".into(), b"file contents".to_vec()))
    }
}
```

The library still checks the resulting file against its size and collection rules. See [URL security](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#intentional-safety-differences) before accepting user-supplied URLs.
