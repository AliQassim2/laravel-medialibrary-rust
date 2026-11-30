---
title: Storing media specific manipulations
weight: 3
---

Imagine you need to apply a 90 degree rotation to a single image. So the rotation should be applied to one specific `Media` and not to all media linked to the given `your_model`.

When adding an image to the media library, you can use `with_manipulations` to set any media specific manipulations.

Here's a quick example:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("thumb", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

The package will regenerate all files (conversions) using the saved manipulation as the first manipulation when creating each derived image.

You can also apply media specific manipulations to an existing `Media` instance.

```rust
let mut media_items = library.get_media(&your_model, "images").await?;
media_items[0].manipulations.insert("thumb".into(), vec![Manipulation::Rotate90]);
library.save(&mut media_items[0]).await?;
```

First the rotation will be applied for this specific media item, then the other manipulations you specified in the `thumb` conversion. Register the model's current conversion definitions in the process making the change.

Of course you can also set media specific manipulations for multiple conversions in one go:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("thumb", vec![Manipulation::Rotate90])
    .with_manipulations("otherConversion", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

You can avoid having to add all these manipulation keys by using a wildcard. Manipulations of the wildcard will be added to each conversion of the media.

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("*", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

You can also combine wildcard manipulations with one for a specific conversion. The wildcard manipulations will always be performed before the conversion specific ones.

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("*", vec![Manipulation::Rotate90])
    .with_manipulations("thumb", vec![Manipulation::Grayscale])
    .to_media_collection("images", None).await?;
```
