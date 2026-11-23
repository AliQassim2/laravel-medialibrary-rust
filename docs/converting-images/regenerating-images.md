---
title: Regenerating images
weight: 4
---

When you change a conversion on your model, all images that were previously generated will not be updated automatically. You can regenerate your images via the maintenance command.

```sh
medialibrary --config app.json media-library:regenerate
```

If you only want to regenerate the images for a single model, you can specify it as a parameter:

```sh
medialibrary --config app.json media-library:regenerate Article
```

When using a morph map, you should use the name of the morph.

If you only want to regenerate images for a few specific media items, you can pass their IDs using the `--ids` option:

```sh
medialibrary --config app.json media-library:regenerate --ids 1,2,3
```

If you only want to regenerate images for one or many specific conversions, you can use the `--only` option:

```sh
medialibrary --config app.json media-library:regenerate --only thumb,preview
```

If you only want to regenerate missing images, you can use the `--only-missing` option.

If you want to force responsive images to be regenerated, you can use the `--with-responsive-images` option.

If you want to regenerate images starting at a specific ID (inclusive), you can use the `--starting-from-id` option. You can also start after the provided ID by also passing the `--exclude-starting-id` option:

```sh
medialibrary --config app.json media-library:regenerate Article --starting-from-id 100 --exclude-starting-id
```

Add `--queue-all` to leave generation to the worker. Production commands require `--force`. See [maintenance and workers](../advanced-usage/maintenance.md) for building the executable and configuring it.

From application code, call `library.regenerate(id, &["thumb"], false)`. An empty conversion slice selects all conversions; the final argument enables missing-only regeneration.
