---
title: Generating custom URLs
weight: 9
---

When `get_url` is called, the task of generating that URL is passed to the selected disk, or to your registered `UrlGenerator`.

The package can generate URLs for a media library that is stored inside the public path. It can also generate URLs for S3.

If you are storing your media files in a private directory or are using a different filesystem, you can write your own `UrlGenerator`. Your generator must implement the `UrlGenerator` trait.

```rust
use spatie_medialibrary::{Result, UrlGenerator};

struct Routes;

impl UrlGenerator for Routes {
    fn url(&self, _disk: &str, path: &str, version: Option<u64>) -> Result<String> {
        let mut url = url::Url::parse("https://example.com/media/").unwrap();
        url.path_segments_mut().unwrap().pop_if_empty().extend(path.split('/'));
        if let Some(version) = version {
            url.query_pairs_mut().append_pair("v", &version.to_string());
        }
        Ok(url.into())
    }
}

assert_eq!(Routes.url("public", "1/a b.png", None)?, "https://example.com/media/1/a%20b.png");
```

Register it with `library.url_generator(Routes)`. Implement `temporary_url` too if you need expiring links.
