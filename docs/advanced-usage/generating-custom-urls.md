---
title: Generating custom URLs
weight: 9
---

When `get_url` is called, the selected disk generates the URL. Local disks use their public URL; cloud disks can generate public or signed URLs.

To use a private directory, CDN or application route, implement `UrlGenerator`:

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
# Ok::<(), spatie_medialibrary::Error>(())
```

Register it with `library.url_generator(Routes)`. Implement `temporary_url` too if you need expiring links.
