# PHP interoperability fixtures

`composer.lock` pins PHP `spatie/laravel-medialibrary` 11.23.15 and Laravel 12.
The fixture uses the package's actual migration, Eloquent media relation, file adder,
conversion processor and responsive image generator, with GD and local disks.
PHP and Rust open the same SQLite database and filesystem roots, without translating
the schema or moving files between the two runtimes.

Install PHP 8.4 with GD, SQLite, DOM and mbstring, then run from the repository root:

```sh
composer install --working-dir=tests/php
cargo test --all-features --test php_interop -- --include-ignored --nocapture
```

The live test runs PHP to create a table, an original, PNG conversions, responsive
images, nested custom properties and stored manipulation overrides. Rust reads and
updates that row, then uploads another file and writes derivatives. PHP reads the
Rust row through its morph relation, checks its paths and image dimensions,
regenerates its persisted manipulation and writes a property back for Rust to read.

The checked-in `tests/fixtures/php-media` snapshot lets the ordinary test suite read
real PHP output without a PHP runtime. To regenerate it, run `php
tests/php/roundtrip.php generate <empty-directory>`, then copy `database.sqlite`,
`expected.json`, `originals/` and `derivatives/` into the fixture directory. Do not
copy temporary source files or generated thumbnails outside those disk roots.

`s3_visibility` separately tests Laravel's real S3 disk and AWS SDK against Moto
5.1.21. Set `MEDIA_S3_ENDPOINT` to a local Moto server and run:

```sh
MEDIA_S3_ENDPOINT=http://127.0.0.1:5000 cargo test --all-features --test s3_visibility -- --ignored --nocapture
```

It checks anonymous HTTP access, not just ACL request construction: private uploads
return 403; originals, conversions, responsive images and renamed public uploads
return 200. This is an S3 emulator check, not an AWS production qualification.
