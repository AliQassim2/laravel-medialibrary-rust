---
title: Working with multiple filesystems
weight: 1
---

By default, all files are stored on the disk specified as `library.config.disk`.

Files can also be stored on any filesystem that is registered in your application. When adding a file to the media library you can choose on which disk the file should be stored. This is useful when you have a combination of small files that should be stored locally and big files that you want to save on S3.

`to_media_collection` accepts a disk name as a second parameter:

```rust
library.add_media(&your_model, &path_to_file)?
    .to_media_collection("images", Some("s3"))?;
```

The supplied cloud adapter supports S3-compatible storage, Azure Blob and Google Cloud Storage. Configure its credentials through the provider's credential chain.

## Storing conversions on a separate disk

You can let the media library store [your conversions](../converting-images/defining-conversions.md) and [responsive images](../responsive-images/getting-started-with-responsive-images.md) on a disk other than the one where you save the original item. Pass the name of the disk where you want conversions to be saved to the `storing_conversions_on_disk` method.

Here's an example where the original file is saved on the local disk and the conversions on S3.

```rust
library.add_media(&your_model, &path_to_file)?
    .storing_conversions_on_disk("s3")
    .to_media_collection("images", Some("local"))?;
```

### Configuring a default conversions disk

If you want every conversion to land on a particular disk without repeating `storing_conversions_on_disk(...)` for every upload, set `library.config.conversions_disk`:

```rust
library.config.disk = "s3".into();
library.config.conversions_disk = Some("public".into());
```

With this in place, conversions and responsive images are saved on the `public` disk by default, while the originals still live on `s3`. Anything you set explicitly, either via `storing_conversions_on_disk(...)` on a `FileAdder` or via `store_conversions_on_disk(...)` on a media collection, takes precedence. When the value is `None` (the default), conversions stay on the originals' disk, preserving the historical behavior.

## Are you a visual learner?

Watch [Working with multiple filesystems](https://www.youtube.com/watch?v=kUXKhjKvmsY).
