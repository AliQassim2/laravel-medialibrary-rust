---
title: Troubleshooting
weight: 8
---

Queued conversions remain pending until a worker processes the database outbox. Run `media-library:work`, use `run_worker`, or attach an external transport and process it with `work_next`. Native format/filter errors usually mean a required binary or codec is missing; install ImageMagick 7, Poppler and FFmpeg as needed.

An unsupported source type is stored without derived images. Register an appropriate `ImageGenerator` through `GeneratingProcessor` before adding it.

`disk does not support public URLs` is expected for private disks. Supply a URL/signing adapter rather than making the disk public as a workaround.

An error after the original is committed can leave the media record present. Look up the record and retry its conversion by ID. Do not blindly repeat ingestion. See the [failure boundaries](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md).
