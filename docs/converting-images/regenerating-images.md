---
title: Regenerating images
weight: 4
---

Changing a conversion definition does not update images that were already generated. Regenerate them with the maintenance command:

```sh
medialibrary --config app.json media-library:regenerate
```

To regenerate images for a single model, pass its kind or morph alias:

```sh
medialibrary --config app.json media-library:regenerate Article
```

Pass IDs to regenerate specific media:

```sh
medialibrary --config app.json media-library:regenerate --ids 1,2,3
```

Use `--only` to select conversions:

```sh
medialibrary --config app.json media-library:regenerate --only thumb,preview
```

Use `--only-missing` to skip conversions already marked generated, or `--with-responsive-images` to regenerate responsive images too.

To start at an ID, use `--starting-from-id`. Add `--exclude-starting-id` to start after it:

```sh
medialibrary --config app.json media-library:regenerate Article --starting-from-id 100 --exclude-starting-id
```

Add `--queue-all` to leave generation to the worker. Production commands require `--force`. See [maintenance and workers](../advanced-usage/maintenance.md) for building the executable and configuring it.

From application code, call `library.regenerate(id, &["thumb"], false)`. An empty conversion slice selects all conversions; the final argument enables missing-only regeneration.
