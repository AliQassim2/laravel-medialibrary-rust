use base64::Engine;
use image::{GenericImageView, ImageFormat, Rgb, RgbImage};
use serde_json::json;
use spatie_laravel_contracts::{Clock, Disk, Events, Queue, database::Database};
use spatie_laravel_standin::{
    adapters::{LocalEvents, MemoryDisk, MemoryQueue},
    database::SqliteDatabase,
    filesystem::LocalDisk,
};
use spatie_medialibrary::*;
use std::{
    io::{Cursor, Read},
    sync::{Arc, Mutex},
    time::Duration,
};

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> Duration {
        Duration::from_secs(1_700_000_000)
    }
}
fn owner() -> ModelRef {
    ModelRef {
        kind: "Article".into(),
        id: 42.into(),
    }
}
fn png() -> Vec<u8> {
    let image = RgbImage::from_fn(90, 30, |x, y| Rgb([x as u8, y as u8, 200]));
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}
fn database() -> SqliteDatabase {
    let mut database = SqliteDatabase::memory().unwrap();
    database.migrate(&[&MediaMigration]).unwrap();
    database
}

#[test]
fn originals_conversions_and_metadata_survive_reopening_real_storage() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let db_path = directory.path().join("database.sqlite");
    let originals = directory.path().join("originals");
    let derivatives = directory.path().join("derivatives");
    let mut database = SqliteDatabase::open(&db_path)?;
    database.migrate(&[&MediaMigration])?;
    let mut original_disk =
        LocalDisk::new(&originals, Some("https://example.test/originals".into()))?;
    let mut conversion_disk =
        LocalDisk::new(&derivatives, Some("https://example.test/derived".into()))?;
    let event_log = Arc::new(Mutex::new(Vec::new()));
    let mut events = LocalEvents::default();
    for name in [
        "media.added",
        "media.conversion_will_start",
        "media.conversion_completed",
    ] {
        let log = event_log.clone();
        events.listen(
            name,
            Arc::new(move |event| {
                log.lock().unwrap().push(event.name.clone());
                Ok(())
            }),
        );
    }
    let mut storage = Storage::new();
    storage.add("public", &mut original_disk);
    storage.add("derived", &mut conversion_disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.config.version_urls = true;
    library.register_collection(
        "Article",
        Collection::new("photos")
            .store_conversions_on_disk("derived")
            .accepts_mime_types(["image/png"])
            .conversion(
                Conversion::new("thumb")
                    .fit(Fit::Crop, 20, 12)
                    .format(OutputFormat::Png)
                    .non_queued()
                    .non_optimized()
                    .with_responsive_images(),
            ),
    );
    let bytes = png();
    let mut media = library
        .add_media_from_bytes(&owner(), "my photo.png", bytes.clone())
        .using_name("A <photo> & friends")
        .with_custom_properties(json!({"credits":{"author":"Ada"}}))
        .to_media_collection("photos", None)?;
    assert_eq!(media.mime_type, "image/png");
    assert_eq!(library.download(&media, "")?.bytes, bytes);
    let thumb = library.download(&media, "thumb")?;
    assert_eq!(
        image::load_from_memory(&thumb.bytes)?.dimensions(),
        (20, 12)
    );
    assert!(
        library
            .get_url(&media, "thumb")?
            .starts_with("https://example.test/derived/1/conversions/my%20photo-thumb.png?v=")
    );
    assert_eq!(
        media.get_custom_property("credits.author"),
        Some(&json!("Ada"))
    );
    media.set_custom_property("credits.license", json!("CC0"))?;
    media.forget_custom_property("credits.author");
    library.save(&mut media)?;
    assert!(!media.has_custom_property("credits.author"));
    let html = library.img(&media, "thumb", &[("loading", "lazy")])?;
    assert!(html.contains("alt=\"A &lt;photo&gt; &amp; friends\""));
    assert!(html.contains("srcset="));
    assert!(html.contains("loading=\"lazy\""));
    assert!(
        library
            .img(&media, "thumb", &[("onerror", "evil()")])
            .is_err()
    );
    assert!(media.placeholders["thumb"].starts_with("data:image/jpeg;base64,"));
    assert_eq!(
        *event_log.lock().unwrap(),
        vec![
            "media.added",
            "media.conversion_will_start",
            "media.conversion_completed"
        ]
    );
    struct Cdn;
    impl UrlGenerator for Cdn {
        fn url(&self, disk: &str, path: &str, version: Option<u64>) -> Result<String> {
            let mut url = url::Url::parse("https://cdn.test/").unwrap();
            url.path_segments_mut()
                .unwrap()
                .push(disk)
                .extend(path.split('/'));
            if let Some(version) = version {
                url.query_pairs_mut().append_pair("v", &version.to_string());
            }
            Ok(url.into())
        }
    }
    library.url_generator(Cdn);
    let custom_srcset = library.srcset(&media, "thumb")?;
    assert!(!custom_srcset.is_empty());
    for entry in custom_srcset.split(", ") {
        assert!(
            entry.starts_with("https://cdn.test/derived/1/responsive-images/"),
            "{entry}"
        );
        assert!(entry.contains("?v=1700000003 "), "{entry}");
    }
    let id = media.id;
    drop(library);
    drop(database);
    let mut database = SqliteDatabase::open(&db_path)?;
    let mut storage = Storage::new();
    storage.add("public", &mut original_disk);
    storage.add("derived", &mut conversion_disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    assert_eq!(library.find(id)?, media);
    assert_eq!(library.download(&media, "")?.bytes, bytes);
    library.delete_media(id)?;
    assert!(matches!(library.find(id), Err(Error::NotFound(_))));
    assert!(!originals.join(&media.original_path).exists());
    assert!(
        !derivatives
            .join(&media.generated_conversions["thumb"])
            .exists()
    );
    Ok(())
}

#[test]
fn collections_filter_before_replacing_and_order_is_scoped() -> Result<()> {
    let mut database = database();
    let mut disk = MemoryDisk::default();
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.register_collection(
        "Article",
        Collection::new("avatar")
            .single_file()
            .accepts_file(|file| file.size < 5)
            .use_fallback_url("", "https://example.test/fallback.png"),
    );
    assert_eq!(
        library.get_first_media_url(&owner(), "avatar", "")?,
        "https://example.test/fallback.png"
    );
    let first = library
        .add_media_from_string(&owner(), "one")
        .to_media_collection("avatar", None)?;
    assert!(
        library
            .add_media_from_string(&owner(), "too large")
            .to_media_collection("avatar", None)
            .is_err()
    );
    assert_eq!(
        library.get_first_media(&owner(), "avatar")?.unwrap().id,
        first.id
    );
    let next = library
        .add_media_from_string(&owner(), "two")
        .to_media_collection("avatar", None)?;
    assert!(library.find(first.id).is_err());
    let other = library
        .add_media_from_string(&owner(), "three")
        .to_media_collection("docs", None)?;
    library.set_new_order(&owner(), &[other.id, next.id], 7)?;
    assert_eq!(
        library
            .get_media(&owner(), "*")?
            .iter()
            .map(|media| media.id)
            .collect::<Vec<_>>(),
        vec![other.id, next.id]
    );
    let different_owner = ModelRef {
        kind: "User".into(),
        id: 42.into(),
    };
    assert!(library.get_media(&different_owner, "*")?.is_empty());
    assert!(
        library
            .set_new_order(&different_owner, &[other.id], 0)
            .is_err()
    );
    library.clear_media_collection_except(&owner(), "*", &[next.id])?;
    assert_eq!(library.get_media(&owner(), "*")?.len(), 1);
    library.delete_owner(&owner(), true)?;
    assert!(library.find(next.id).is_ok());
    library.delete_owner(&owner(), false)?;
    assert!(library.get_media(&owner(), "*")?.is_empty());
    Ok(())
}

#[test]
fn ingestion_sources_moving_copying_and_zip_preserve_bytes() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("source.txt");
    std::fs::write(&source, b"source contents")?;
    let mut database = database();
    let mut disk = MemoryDisk::default();
    let mut remote = MemoryDisk::default();
    remote.put("inbox/remote.txt", b"remote bytes")?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    storage.add("remote", &mut remote);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    let copied = library
        .copy_media(&owner(), &source)?
        .set_order(17)
        .to_media_collection("docs", None)?;
    assert!(source.exists());
    let moved = library
        .add_media(&owner(), &source)?
        .to_media_collection("docs", None)?;
    assert!(!source.exists());
    assert_eq!(library.download(&moved, "")?.bytes, b"source contents");
    let remote = library
        .add_media_from_disk(&owner(), "remote", "inbox/remote.txt")?
        .to_media_collection("docs", None)?;
    assert_eq!(library.download(&remote, "")?.bytes, b"remote bytes");
    let binary = [0_u8, 255, 13, 10, 128];
    let encoded = base64::engine::general_purpose::STANDARD.encode(binary);
    let binary_media = library
        .add_media_from_base64(
            &owner(),
            "data.bin",
            &format!("data:application/octet-stream;base64,{encoded}"),
        )?
        .to_media_collection("docs", None)?;
    assert_eq!(library.download(&binary_media, "")?.bytes, binary);
    let target = ModelRef {
        kind: "Page".into(),
        id: 18.into(),
    };
    let copy = library.copy_to(copied.id, &target, "files", Some("remote"))?;
    assert!(library.find(copied.id).is_ok());
    assert_eq!(copy.owner, target);
    assert_eq!(copy.order_column, 17);
    let moved_copy = library.move_media(copy.id, &owner(), "docs", None)?;
    assert!(library.find(copy.id).is_err());
    assert_eq!(moved_copy.owner, owner());
    assert_eq!(moved_copy.order_column, 17);
    let renamed = library.rename_media(moved_copy.id, "renamed.txt")?;
    assert_eq!(library.download(&renamed, "")?.bytes, b"source contents");
    let mut output = Cursor::new(Vec::new());
    library.download_zip(&[copied.clone(), moved.clone()], &mut output)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(output.into_inner()))?;
    assert_eq!(archive.len(), 2);
    for index in 0..2 {
        let mut file = archive.by_index(index)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        assert_eq!(bytes, b"source contents");
    }
    Ok(())
}

#[test]
fn unsafe_names_sizes_and_mime_spoofing_leave_no_records() -> Result<()> {
    let mut database = database();
    let mut disk = MemoryDisk::default();
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    for name in [
        "../escape.txt",
        "/absolute",
        "shell.PHp.jpg",
        "shell.PHT.jpg",
        "shell.PHP6.jpg",
        "shell.shtml.jpg",
        ".htpasswd",
        "a\\b",
        "a/b",
        "name\0.txt",
    ] {
        assert!(
            library
                .add_media_from_bytes(&owner(), name, b"x")
                .to_media_collection("default", None)
                .is_err(),
            "{name:?}"
        );
    }
    library.config.max_file_size = 3;
    assert!(matches!(
        library
            .add_media_from_string(&owner(), "1234")
            .to_media_collection("default", None),
        Err(Error::TooBig { .. })
    ));
    let valid = library
        .add_media_from_string(&owner(), "123")
        .to_media_collection("default", None)?;
    assert_eq!(valid.size, 3);
    library.register_collection(
        "Article",
        Collection::new("images").accepts_mime_types(["image/png"]),
    );
    assert!(matches!(
        library
            .add_media_from_bytes(&owner(), "fake.png", b"x")
            .to_media_collection("images", None),
        Err(Error::Rejected(_))
    ));
    assert!(
        library
            .add_media_from_base64(&owner(), "bad.bin", "%%%%")
            .is_err()
    );
    assert_eq!(library.get_media(&owner(), "*")?.len(), 1);
    library.config.max_file_size = u64::MAX;
    library.config.allowed_extensions = Some(Vec::new());
    let unlimited = library
        .add_media_from_base64(&owner(), "unlimited.txt", "dGVzdA==")?
        .to_media_collection("default", None)?;
    assert_eq!(library.download(&unlimited, "")?.bytes, b"test");
    library.config.allowed_extensions = Some(vec![".png".into()]);
    assert!(matches!(
        library
            .add_media_from_bytes(&owner(), "not-allowed.txt", b"text")
            .to_media_collection("default", None),
        Err(Error::Rejected(_))
    ));
    library.config.allowed_extensions = Some(vec!["php".into()]);
    assert!(matches!(
        library
            .add_media_from_bytes(&owner(), "blocked.php", b"text")
            .to_media_collection("default", None),
        Err(Error::Rejected(_))
    ));
    struct Escape;
    impl PathGenerator for Escape {
        fn directory(&self, _: &Media) -> String {
            "../outside".into()
        }
    }
    library.config.allowed_extensions = None;
    library.path_generator(Escape);
    assert!(
        library
            .add_media_from_bytes(&owner(), "safe.txt", b"text")
            .to_media_collection("default", None)
            .is_err()
    );
    assert_eq!(library.get_media(&owner(), "*")?.len(), 2);
    Ok(())
}

#[test]
fn custom_removal_preserves_records_on_failure_and_neighboring_files() -> Result<()> {
    struct SharedDirectory;
    impl PathGenerator for SharedDirectory {
        fn directory(&self, _: &Media) -> String {
            "shared".into()
        }
    }
    struct SidecarRemover {
        reject: bool,
    }
    impl FileRemover for SidecarRemover {
        fn remove(&self, media: &Media, storage: &mut Storage<'_>) -> Result<()> {
            if self.reject {
                return Err(Error::Invalid("cleanup refused".into()));
            }
            storage.delete(&media.disk, &format!("{}.metadata", media.original_path))?;
            ExactFileRemover.remove(media, storage)
        }
    }
    let mut database = database();
    let mut disk = MemoryDisk::default();
    disk.put("shared/first.txt.metadata", b"sidecar")?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.path_generator(SharedDirectory);
    let first = library
        .add_media_from_bytes(&owner(), "first.txt", b"first")
        .to_media_collection("default", None)?;
    let neighbor = library
        .add_media_from_bytes(&owner(), "neighbor.txt", b"neighbor")
        .to_media_collection("default", None)?;
    library.file_remover(SidecarRemover { reject: true });
    assert!(library.delete_media(first.id).is_err());
    assert_eq!(library.find(first.id)?, first);
    assert_eq!(library.download(&first, "")?.bytes, b"first");
    library.file_remover(SidecarRemover { reject: false });
    library.delete_media(first.id)?;
    assert!(matches!(library.find(first.id), Err(Error::NotFound(_))));
    assert_eq!(library.download(&neighbor, "")?.bytes, b"neighbor");
    drop(library);
    assert!(disk.get("shared/first.txt").is_err());
    assert!(disk.get("shared/first.txt.metadata").is_err());
    Ok(())
}

struct FailingDisk;
impl Disk for FailingDisk {
    fn put(&mut self, _: &str, _: &[u8]) -> spatie_laravel_contracts::Result<()> {
        Err(spatie_laravel_contracts::Error::Backend("disk full".into()))
    }
    fn get(&self, _: &str) -> spatie_laravel_contracts::Result<Vec<u8>> {
        unreachable!()
    }
    fn delete(&mut self, _: &str) -> spatie_laravel_contracts::Result<()> {
        Ok(())
    }
}
#[test]
fn failed_original_storage_rolls_back_the_sql_record_and_preserves_source() -> Result<()> {
    let mut database = database();
    let mut disk = FailingDisk;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("file.txt");
    std::fs::write(&path, b"original")?;
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    assert!(
        library
            .add_media(&owner(), &path)?
            .to_media_collection("default", None)
            .is_err()
    );
    assert!(path.exists());
    assert!(library.get_media(&owner(), "*")?.is_empty());
    Ok(())
}

#[test]
fn queued_jobs_serialize_and_deferred_jobs_wait_for_explicit_execution() -> Result<()> {
    let mut database = database();
    let mut disk = MemoryDisk::default();
    let events = LocalEvents::default();
    let mut queue = MemoryQueue::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.queue(&mut queue);
    library.register_conversion(
        "Article",
        Conversion::new("queued").width(15).non_optimized(),
    );
    library.register_conversion(
        "Article",
        Conversion::new("later")
            .height(8)
            .deferred()
            .non_optimized(),
    );
    let media = library
        .add_media_from_bytes(&owner(), "image.png", png())
        .to_media_collection("default", None)?;
    assert!(!media.has_generated_conversion("queued"));
    assert!(!media.has_generated_conversion("later"));
    assert_eq!(library.run_deferred()?, 1);
    assert!(library.find(media.id)?.has_generated_conversion("later"));
    drop(library);
    let job = queue.pop("media")?.unwrap();
    let job = serde_json::from_str(&serde_json::to_string(&job)?)?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.handle_job(&job)?;
    library.handle_job(&job)?;
    let media = library.find(media.id)?;
    assert!(media.has_generated_conversion("queued"));
    assert_eq!(
        image::load_from_memory(&library.download(&media, "queued")?.bytes)?.dimensions(),
        (15, 5)
    );
    library.delete_media(media.id)?;
    library.handle_job(&job)?;
    Ok(())
}

#[test]
fn manipulation_order_and_fit_modes_have_distinct_observable_results() -> Result<()> {
    let input = png();
    let processor = RasterProcessor;
    for (fit, expected) in [
        (Fit::Contain, (40, 13)),
        (Fit::Crop, (40, 25)),
        (Fit::Stretch, (40, 25)),
        (Fit::Fill, (40, 25)),
        (Fit::Max, (40, 25)),
    ] {
        let bytes = processor.convert(
            &input,
            "image/png",
            &Conversion::new("test")
                .fit(fit, 40, 25)
                .format(OutputFormat::Png),
        )?;
        assert_eq!(
            image::load_from_memory(&bytes)?.dimensions(),
            expected,
            "{fit:?}"
        );
    }
    let conversion = Conversion::new("test")
        .width(30)
        .manipulation(Manipulation::Rotate90)
        .format(OutputFormat::Png);
    assert_eq!(
        image::load_from_memory(&processor.convert(&input, "image/png", &conversion)?)?
            .dimensions(),
        (10, 30)
    );
    assert!(
        processor
            .convert(&input, "image/png", &Conversion::new("zero").width(0))
            .is_err()
    );
    assert!(
        processor
            .convert(
                &input,
                "image/png",
                &Conversion::new("outside").manipulation(Manipulation::Crop {
                    x: 80,
                    y: 20,
                    width: 20,
                    height: 20
                })
            )
            .is_err()
    );
    assert_eq!(
        FileSizeOptimizedWidthCalculator.widths(20_000, 100, 50),
        vec![100, 83]
    );
    let mut jpeg = Cursor::new(Vec::new());
    image::load_from_memory(&input)?.write_to(&mut jpeg, ImageFormat::Jpeg)?;
    let jpeg = jpeg.into_inner();
    let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let mut oriented = vec![0xff, 0xd8, 0xff, 0xe1];
    oriented.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    oriented.extend_from_slice(exif);
    oriented.extend_from_slice(&jpeg[2..]);
    let output = processor.convert(
        &oriented,
        "image/jpeg",
        &Conversion::new("oriented").format(OutputFormat::Png),
    )?;
    assert_eq!(image::load_from_memory(&output)?.dimensions(), (30, 90));
    Ok(())
}

#[test]
fn disk_ingestion_does_not_delete_an_original_already_at_its_destination() -> Result<()> {
    let mut database = database();
    let events = LocalEvents::default();
    let mut disk = MemoryDisk::default();
    disk.put("1/existing.txt", b"keep these bytes")?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    let media = library
        .add_media_from_disk(&owner(), "public", "1/existing.txt")?
        .to_media_collection("files", None)?;
    assert_eq!(library.download(&media, "")?.bytes, b"keep these bytes");
    Ok(())
}

#[test]
fn responsive_regeneration_invalidates_versioned_urls_even_with_a_fixed_clock() -> Result<()> {
    let mut database = database();
    let events = LocalEvents::default();
    let directory = tempfile::tempdir()?;
    let mut disk = LocalDisk::new(directory.path(), Some("https://cdn.test".into()))?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.config.version_urls = true;
    let media = library
        .add_media_from_bytes(&owner(), "image.png", png())
        .to_media_collection("photos", None)?;
    library.generate_responsive_images(media.id, "")?;
    let before = library.find(media.id)?;
    let srcset = library.srcset(&before, "")?;
    library.generate_responsive_images(media.id, "")?;
    let after = library.find(media.id)?;
    assert!(after.updated_at > before.updated_at);
    assert_ne!(library.srcset(&after, "")?, srcset);
    Ok(())
}

#[test]
fn external_worker_cannot_consume_jobs_inside_an_application_transaction() -> Result<()> {
    use spatie_laravel_standin::queue::SqliteQueue;
    let directory = tempfile::tempdir()?;
    let mut queue = SqliteQueue::open(directory.path().join("queue.sqlite"))?;
    queue.push(
        "media",
        spatie_laravel_contracts::Job {
            name: "media.event".into(),
            payload: json!({"name":"test.event","payload":null}),
        },
    )?;
    let mut database = database();
    let events = LocalEvents::default();
    let mut disk = MemoryDisk::default();
    database.transaction(&mut |database| {
        let mut storage = Storage::new();
        storage.add("public", &mut disk);
        let mut library = MediaLibrary::new(database, &events, &FixedClock, storage);
        assert!(library.work_next(&mut queue, 120, 30, 3).is_err());
        Ok(())
    })?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    assert!(library.work_next(&mut queue, 120, 30, 3)?);
    assert!(!library.work_next(&mut queue, 120, 30, 3)?);
    Ok(())
}

#[test]
fn durable_worker_retries_failures_and_acknowledges_successful_conversions() -> Result<()> {
    use spatie_laravel_standin::queue::SqliteQueue;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("queue.sqlite");
    let mut queue = SqliteQueue::open(&path)?;
    let mut database = database();
    let events = LocalEvents::default();
    let mut disk = MemoryDisk::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    let media = library
        .add_media_from_bytes(&owner(), "image.png", png())
        .to_media_collection("default", None)?;
    queue.push("media",spatie_laravel_contracts::Job { name: "media.convert".into(), payload: json!({"media_id":media.id,"conversion":Conversion::new("thumb").width(18).non_optimized()}) })?;
    drop(queue);
    let mut queue = SqliteQueue::open(&path)?;
    assert!(library.work_next(&mut queue, 120, 30, 3)?);
    assert!(!library.work_next(&mut queue, 120, 30, 3)?);
    let media = library.find(media.id)?;
    assert_eq!(
        image::load_from_memory(&library.download(&media, "thumb")?.bytes)?.dimensions(),
        (18, 6)
    );
    queue.push(
        "media",
        spatie_laravel_contracts::Job {
            name: "unknown".into(),
            payload: json!({}),
        },
    )?;
    assert!(library.work_next(&mut queue, 120, 0, 1).is_err());
    assert_eq!(queue.failed_jobs()?.len(), 1);
    assert!(!library.work_next(&mut queue, 120, 30, 3)?);
    Ok(())
}

#[test]
fn conversions_can_use_an_owned_model_snapshot_and_media_properties() -> Result<()> {
    struct Article {
        id: i64,
        width: u32,
    }
    impl HasMedia for Article {
        fn media_owner(&self) -> ModelRef {
            ModelRef {
                kind: "Article".into(),
                id: self.id.into(),
            }
        }
        fn media_conversions(&self, media: Option<&Media>) -> Vec<Conversion> {
            let height = media
                .and_then(|media| media.get_custom_property("height"))
                .and_then(|value| value.as_u64())
                .unwrap_or(9) as u32;
            vec![
                Conversion::new("dynamic")
                    .fit(Fit::Stretch, self.width, height)
                    .non_queued()
                    .non_optimized(),
            ]
        }
    }
    let mut database = database();
    let mut disk = MemoryDisk::default();
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &FixedClock, storage);
    library.register_model(Article { id: 42, width: 17 });
    let media = library
        .add_media_from_bytes(&owner(), "image.png", png())
        .with_custom_properties(json!({"height":11}))
        .to_media_collection("default", None)?;
    assert_eq!(
        image::load_from_memory(&library.download(&media, "dynamic")?.bytes)?.dimensions(),
        (17, 11)
    );
    library.register_model(Article { id: 42, width: 23 });
    let media = library.regenerate(media.id, &["dynamic"], false)?;
    assert_eq!(
        image::load_from_memory(&library.download(&media, "dynamic")?.bytes)?.dimensions(),
        (23, 11)
    );
    let text = library
        .add_media_from_string(&owner(), "unsupported content")
        .to_media_collection("default", None)?;
    assert!(!text.has_generated_conversion("dynamic"));
    Ok(())
}

#[test]
fn http_downloader_handles_real_responses_errors_and_size_boundaries() -> Result<()> {
    use std::net::TcpListener;
    fn server(status: &str, body: &[u8]) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let body = body.to_vec();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let count = socket.read(&mut request).unwrap();
            assert!(count > 0);
            socket.write_all(response.as_bytes()).unwrap();
            socket.write_all(&body).unwrap();
        });
        (format!("http://{address}/file.bin"), worker)
    }
    use std::io::Write;
    let (url, worker) = server("200 OK", b"abc");
    assert_eq!(
        HttpDownloader.download(&url, 3)?,
        ("file.bin".into(), b"abc".to_vec())
    );
    worker.join().unwrap();
    let (url, worker) = server("200 OK", b"abcd");
    assert!(matches!(
        HttpDownloader.download(&url, 3),
        Err(Error::TooBig { .. })
    ));
    worker.join().unwrap();
    let (url, worker) = server("404 Not Found", b"missing");
    assert!(matches!(
        HttpDownloader.download(&url, 100),
        Err(Error::Download(_))
    ));
    worker.join().unwrap();
    assert!(HttpDownloader.download("file:///etc/passwd", 100).is_err());
    Ok(())
}
