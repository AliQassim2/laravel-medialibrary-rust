# Changelog

All notable changes to `spatie-laravel-medialibrary` will be documented in this file.

## Unreleased

- Add session-bound temporary uploads, replaceable native upload models, validation, attach/sync, pruning and browser upload/collection components.
- Correct Crop and Max resizing, add FillMax, and match fit rounding and canvas positioning in both image processors.
- Preserve public media UUIDs when moving files, including during temporary-upload attachment.
- Rename the Cargo package while keeping the `spatie_medialibrary` library name.
- Register package resources through `service_provider()` and package tools.
- Initial development: media collections, file storage, image conversions, responsive images, downloads and maintenance commands.
