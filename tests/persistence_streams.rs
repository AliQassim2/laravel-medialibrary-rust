use image::{ImageFormat, RgbImage};
use serde::{Deserialize, Serialize};
use spatie_laravel_contracts::{
    Clock, Disk, Events,
    database::{Database, Query},
};
use spatie_laravel_standin::{
    adapters::LocalEvents, database::SqliteDatabase, filesystem::LocalDisk,
};
use spatie_medialibrary::*;
use std::{
    io::{Cursor, Read},
    time::Duration,
};

struct ClockAt;
impl Clock for ClockAt {
    fn now(&self) -> Duration {
        Duration::from_secs(1000)
    }
}
fn owner() -> ModelRef {
    ModelRef {
        kind: "Article".into(),
        id: 1.into(),
    }
}

struct StreamDisk(LocalDisk);
impl Disk for StreamDisk {
    fn put(&mut self, _: &str, _: &[u8]) -> spatie_laravel_contracts::Result<()> {
        panic!("buffered put is forbidden in this scenario")
    }
    fn get(&self, _: &str) -> spatie_laravel_contracts::Result<Vec<u8>> {
        panic!("buffered get is forbidden in this scenario")
    }
    fn delete(&mut self, key: &str) -> spatie_laravel_contracts::Result<()> {
        self.0.delete(key)
    }
    fn read(&self, key: &str) -> spatie_laravel_contracts::Result<Box<dyn Read + Send>> {
        self.0.read(key)
    }
    fn write(&mut self, key: &str, reader: &mut dyn Read) -> spatie_laravel_contracts::Result<u64> {
        self.0.write(key, reader)
    }
}

#[test]
fn large_upload_response_zip_and_mail_use_streaming_disk_operations() -> Result<()> {
    struct Generated {
        remaining: u64,
        offset: u64,
    }
    impl Read for Generated {
        fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
            assert!(
                output.len() <= 65536,
                "ingestion requested a growing whole-file buffer"
            );
            let count = self.remaining.min(output.len() as u64) as usize;
            for (index, byte) in output[..count].iter_mut().enumerate() {
                *byte = ((self.offset + index as u64) % 251) as u8;
            }
            self.offset += count as u64;
            self.remaining -= count as u64;
            Ok(count)
        }
    }
    let directory = tempfile::tempdir()?;
    let mut disk = StreamDisk(LocalDisk::new(directory.path(), None)?);
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&MediaMigration])?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let size = 24 * 1024 * 1024 + 7;
    library.config.max_file_size = size;
    let upload = spatie_laravel_contracts::http::Upload {
        file_name: "large file.bin".into(),
        content_type: Some("image/png".into()),
        reader: Box::new(Generated {
            remaining: size,
            offset: 0,
        }),
    };
    let media = library
        .add_media_from_upload(&owner(), upload)?
        .to_media_collection("files", None)?;
    assert_eq!(media.size, size);
    assert_ne!(media.mime_type, "image/png");
    let mut response = library.response(&media, "", false)?;
    assert!(response.headers["content-disposition"].contains("large%20file.bin"));
    let mut total = 0;
    let mut buffer = [0; 8192];
    loop {
        let read = response.body.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        for (index, byte) in buffer[..read].iter().enumerate() {
            assert_eq!(*byte, ((total + index as u64) % 251) as u8);
        }
        total += read as u64;
    }
    assert_eq!(total, size);
    let mut zip = tempfile::tempfile()?;
    library.download_zip(std::slice::from_ref(&media), &mut zip)?;
    use std::io::Seek;
    zip.rewind()?;
    let mut archive = zip::ZipArchive::new(zip)?;
    assert_eq!(archive.by_index(0)?.size(), size);
    let mut streamed = library.zip_response(
        std::slice::from_ref(&media),
        "large.zip",
        zip::write::SimpleFileOptions::default(),
    )?;
    let mut zip = tempfile::tempfile()?;
    streamed.write_body(&mut zip)?;
    zip.rewind()?;
    assert_eq!(zip::ZipArchive::new(zip)?.by_index(0)?.size(), size);
    let small = library
        .add_media_from_bytes(&owner(), "mail.bin", [0, 255, 13, 10, 99])
        .to_media_collection("files", None)?;
    let mut attachment = library.attachment(&small, "")?;
    let mut encoded = Vec::new();
    assert_eq!(attachment.write_base64(&mut encoded)?, 5);
    assert_eq!(encoded, b"AP8NCmM=");
    drop(library);
    assert_eq!(response.body.read(&mut buffer)?, 0);
    Ok(())
}

#[test]
fn custom_typed_media_fields_persist_and_stale_updates_cannot_overwrite() -> Result<()> {
    #[derive(Serialize, Deserialize)]
    struct CustomMedia {
        #[serde(flatten)]
        media: Media,
        #[serde(default)]
        credit: String,
    }
    let directory = tempfile::tempdir()?;
    let mut database = SqliteDatabase::open(directory.path().join("database.sqlite"))?;
    database.migrate(&[&MediaMigration])?;
    let mut disk = LocalDisk::new(directory.path().join("files"), None)?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let media = library
        .add_media_from_string(&owner(), "bytes")
        .to_media_collection("docs", None)?;
    let mut stale = media.clone();
    let mut custom: CustomMedia = library.find_as(media.id)?;
    custom.credit = "Ada".into();
    library.save_as(&mut custom)?;
    stale.name = "must not overwrite".into();
    assert!(matches!(library.save(&mut stale), Err(Error::Conflict(_))));
    drop(library);
    drop(database);
    let mut database = SqliteDatabase::open(directory.path().join("database.sqlite"))?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let saved: CustomMedia = library.find_as(media.id)?;
    assert_eq!(saved.credit, "Ada");
    assert_eq!(saved.media.name, "text");
    assert!(saved.media.revision > media.revision);
    Ok(())
}

#[test]
fn zip_http_stream_preserves_prefixes_bytes_options_and_duplicate_names() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut disk = LocalDisk::new(root.path(), None)?;
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&MediaMigration])?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let mut media = Vec::new();
    for (name, bytes) in [
        ("report.txt", "first"),
        ("report.txt", "second"),
        ("report (1).txt", "third"),
    ] {
        media.push(
            library
                .add_media_from_bytes(&owner(), name, bytes.as_bytes())
                .with_custom_properties(serde_json::json!({"zip_filename_prefix":"exports/2026/"}))
                .to_media_collection("files", None)?,
        );
    }
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut non_seekable = Vec::new();
    library.download_zip_with_options(&media, &mut non_seekable, options)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(non_seekable))?;
    assert_eq!(archive.len(), 3);
    for (name, expected) in [
        ("exports/2026/report.txt", "first"),
        ("exports/2026/report (1).txt", "second"),
        ("exports/2026/report (1) (1).txt", "third"),
    ] {
        let mut entry = archive.by_name(name)?;
        assert_eq!(entry.compression(), zip::CompressionMethod::Stored);
        let mut bytes = String::new();
        entry.read_to_string(&mut bytes)?;
        assert_eq!(bytes, expected);
    }
    let response = library.zip_response(&media, "my archive.zip", options)?;
    assert!(response.headers["content-disposition"].ends_with("my%20archive.zip"));
    let server = spatie_laravel_standin::http::Server::bind("127.0.0.1:0")?;
    let address = server.address();
    let handler = std::thread::spawn(move || server.serve_one(|_| Ok(response)));
    let mut client = std::net::TcpStream::connect(address)?;
    use std::io::Write;
    client.write_all(b"GET /archive HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut bytes = Vec::new();
    client.read_to_end(&mut bytes)?;
    handler.join().unwrap()?;
    assert!(bytes.starts_with(b"HTTP/1.0 200"));
    let start = bytes
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .unwrap()
        + 4;
    assert_eq!(zip::ZipArchive::new(Cursor::new(&bytes[start..]))?.len(), 3);
    media[0].set_custom_property("zip_filename_prefix", serde_json::json!("../escape"))?;
    assert!(
        library
            .zip_response(&media, "archive.zip", options)
            .is_err()
    );
    media[0].set_custom_property("zip_filename_prefix", serde_json::json!("/"))?;
    assert!(library.download_zip(&media, Vec::new()).is_err());
    Ok(())
}

#[test]
fn rollback_preserves_old_files_and_cleanup_never_deletes_a_reused_path() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut disk = LocalDisk::new(root.path(), None)?;
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&MediaMigration])?;
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut events = LocalEvents::default();
    for name in [
        "media.conversion_will_start",
        "media.conversion_completed",
        "media.collection_cleared",
    ] {
        let log = log.clone();
        events.listen(
            name,
            std::sync::Arc::new(move |event| {
                log.lock().unwrap().push(event.name.clone());
                Ok(())
            }),
        );
    }
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::new(31, 17).write_to(&mut bytes, ImageFormat::Png)?;
    let media = library
        .add_media_from_bytes(&owner(), "source.png", bytes.into_inner())
        .to_media_collection("photos", None)?;
    library.perform_conversion(
        media.id,
        &Conversion::new("thumb")
            .width(9)
            .format(OutputFormat::Png)
            .non_optimized(),
    )?;
    let before = library.find(media.id)?;
    drop(library);
    log.lock().unwrap().clear();
    let result = database.transaction(&mut |database| {
        let mut storage = Storage::new();
        storage.add("public", &mut disk);
        let mut library = MediaLibrary::new(database, &events, &ClockAt, storage);
        library.rename_media(media.id, "changed.png").unwrap();
        library
            .perform_conversion(media.id, &Conversion::new("thumb").width(7).non_optimized())
            .unwrap();
        library.clear_media_collection(&owner(), "empty").unwrap();
        assert!(log.lock().unwrap().is_empty());
        assert_eq!(
            library.download(&before, "").unwrap().bytes.len() as u64,
            before.size
        );
        assert!(library.download(&before, "thumb").is_ok());
        Err(spatie_laravel_contracts::Error::Invalid("rollback".into()))
    });
    assert!(result.is_err());
    assert!(log.lock().unwrap().is_empty());
    assert!(database.query("jobs", &Query::default())?.is_empty());
    database.transaction(&mut |database| {
        let mut storage = Storage::new();
        storage.add("public", &mut disk);
        let mut library = MediaLibrary::new(database, &events, &ClockAt, storage);
        let renamed = library.rename_media(media.id, "changed.png").unwrap();
        assert!(renamed.generated_conversions["thumb"].ends_with("/changed-thumb.png"));
        assert_eq!(
            library.download(&renamed, "thumb").unwrap().bytes,
            library.download(&before, "thumb").unwrap().bytes
        );
        library.rename_media(media.id, "source.png").unwrap();
        assert!(library.download(&before, "").is_ok());
        Ok(())
    })?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    library.dispatch_outbox()?;
    assert_eq!(library.find(media.id)?.file_name, "source.png");
    assert!(library.download(&before, "").is_ok());
    assert!(library.download(&before, "thumb").is_ok());
    drop(library);
    assert!(disk.read(&format!("{}/changed.png", media.id)).is_err());
    Ok(())
}

#[test]
fn queued_and_deferred_conversions_survive_reopening_and_rollback_leaks_no_jobs() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("db.sqlite");
    let mut database = SqliteDatabase::open(&path)?;
    database.migrate(&[&MediaMigration])?;
    let mut disk = LocalDisk::new(directory.path().join("files"), None)?;
    let events = LocalEvents::default();
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::new(30, 10).write_to(&mut bytes, ImageFormat::Png)?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    library.register_conversion(
        "Article",
        Conversion::new("queued").width(9).non_optimized(),
    );
    library.register_conversion(
        "Article",
        Conversion::new("later")
            .height(7)
            .non_optimized()
            .deferred(),
    );
    let media = library
        .add_media_from_bytes(&owner(), "source.png", bytes.into_inner())
        .with_responsive_images()
        .to_media_collection("photos", None)?;
    assert!(!media.has_generated_conversion("queued"));
    assert!(media.responsive_images.is_empty());
    drop(library);
    drop(database);
    let mut database = SqliteDatabase::open(&path)?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    assert!(library.work_outbox_next(Scheduling::Queued, 300, 1, 3, false)?);
    assert!(library.work_outbox_next(Scheduling::Queued, 300, 1, 3, false)?);
    assert_eq!(library.run_deferred()?, 1);
    let media = library.find(media.id)?;
    assert!(!media.responsive_images[""].is_empty());
    assert!(media.placeholders[""].starts_with("data:image/jpeg;base64,"));
    use image::GenericImageView;
    assert_eq!(
        image::load_from_memory(&library.download(&media, "queued")?.bytes)?.dimensions(),
        (9, 3)
    );
    assert_eq!(
        image::load_from_memory(&library.download(&media, "later")?.bytes)?.dimensions(),
        (21, 7)
    );
    library.register_conversion(
        "Article",
        Conversion::new("queued").width(9).non_optimized(),
    );
    let mut edited = media.clone();
    edited
        .manipulations
        .insert("queued".into(), vec![Manipulation::Rotate90]);
    library.save(&mut edited)?;
    assert!(library.work_outbox_next(Scheduling::Queued, 300, 1, 3, false)?);
    assert!(library.work_outbox_next(Scheduling::Queued, 300, 1, 3, false)?);
    let regenerated = library.find(media.id)?;
    assert_eq!(
        image::load_from_memory(&library.download(&regenerated, "queued")?.bytes)?.dimensions(),
        (9, 27)
    );
    drop(library);
    assert!(database.query("jobs", &Query::default())?.is_empty());
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut events = LocalEvents::default();
    let records = log.clone();
    events.listen(
        "media.added",
        std::sync::Arc::new(move |event| {
            records.lock().unwrap().push(event.payload.clone());
            Ok(())
        }),
    );
    let result = database.transaction(&mut |database| {
        let mut storage = Storage::new();
        storage.add("public", &mut disk);
        let mut library = MediaLibrary::new(database, &events, &ClockAt, storage);
        library.register_conversion(
            "Article",
            Conversion::new("queued").width(9).non_optimized(),
        );
        let mut edited = library
            .find(media.id)
            .map_err(|error| spatie_laravel_contracts::Error::Backend(error.to_string()))?;
        edited.manipulations.clear();
        library
            .save(&mut edited)
            .map_err(|error| spatie_laravel_contracts::Error::Backend(error.to_string()))?;
        library
            .add_media_from_string(&owner(), "rolled back")
            .to_media_collection("rollback", None)
            .map_err(|error| spatie_laravel_contracts::Error::Backend(error.to_string()))?;
        assert!(log.lock().unwrap().is_empty());
        Err(spatie_laravel_contracts::Error::Invalid("rollback".into()))
    });
    assert!(result.is_err());
    assert!(log.lock().unwrap().is_empty());
    assert!(database.query("jobs", &Query::default())?.is_empty());
    assert_eq!(database.query("media", &Query::default())?.len(), 1);
    Ok(())
}

#[test]
fn automatic_model_observers_respect_soft_delete_preservation_and_rollback() -> Result<()> {
    use spatie_laravel_contracts::database::{
        Column, ColumnType, Deletion, Model, ModelObserver, Models, Table,
    };
    #[derive(Serialize, Deserialize)]
    struct Article {
        id: Option<i64>,
        deleted_at: Option<i64>,
        uuid: String,
    }
    impl Model for Article {
        const TABLE: &'static str = "articles";
        fn id(&self) -> Option<i64> {
            self.id
        }
        fn set_id(&mut self, id: i64) {
            self.id = Some(id);
        }
        fn reference(&self) -> spatie_laravel_contracts::Result<ModelRef> {
            Ok(ModelRef::new("articles", self.uuid.clone()))
        }
        fn observers() -> Vec<Box<dyn ModelObserver>> {
            vec![Box::new(MediaObserver::default())]
        }
    }
    let directory = tempfile::tempdir()?;
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&MediaMigration])?;
    database.create_table(&Table {
        name: "articles".into(),
        columns: vec![
            Column {
                name: "deleted_at".into(),
                kind: ColumnType::Integer,
                nullable: true,
            },
            Column {
                name: "uuid".into(),
                kind: ColumnType::Text,
                nullable: false,
            },
        ],
        unique: vec![],
    })?;
    let events = LocalEvents::default();
    let mut article = Article {
        id: None,
        deleted_at: None,
        uuid: "0a091d44-f329-469e-acb7-d57237698187".into(),
    };
    Models::new(&mut database, &events).save(&mut article)?;
    let owner = article.reference()?;
    let mut disk = LocalDisk::new(directory.path(), None)?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let integer_owner = ModelRef::new("articles", 1);
    let string_owner = ModelRef::new("articles", "1");
    let integer_media = library
        .add_media_from_string(&integer_owner, "integer")
        .to_media_collection("docs", None)?;
    let string_media = library
        .add_media_from_string(&string_owner, "string")
        .to_media_collection("docs", None)?;
    assert_eq!(
        library.get_media(&integer_owner, "docs")?[0].id,
        integer_media.id
    );
    assert_eq!(
        library.get_media(&string_owner, "docs")?[0].id,
        string_media.id
    );
    let media = library
        .add_media_from_string(&owner, "keep until hard delete")
        .to_media_collection("docs", None)?;
    drop(library);
    Models::new(&mut database, &events).soft_delete(&mut article, "deleted_at", 42)?;
    assert_eq!(article.deleted_at, Some(42));
    assert!(database.find("media", media.id)?.is_some());
    let rolled_back = database.transaction(&mut |database| {
        Models::new(database, &events).delete(&article)?;
        assert!(database.find("media", media.id)?.is_none());
        Err(spatie_laravel_contracts::Error::Invalid("rollback".into()))
    });
    assert!(rolled_back.is_err());
    assert!(database.find("media", media.id)?.is_some());
    assert!(disk.read(&media.original_path).is_ok());
    let preserved = database.transaction(&mut |database| {
        Models::new(database, &events).delete_with(
            &article,
            Deletion {
                preserve_related: true,
                ..Deletion::default()
            },
        )?;
        assert!(database.find("media", media.id)?.is_some());
        Err(spatie_laravel_contracts::Error::Invalid(
            "rollback preserved owner".into(),
        ))
    });
    assert!(preserved.is_err());
    Models::new(&mut database, &events).delete(&article)?;
    assert!(database.find("media", media.id)?.is_none());
    assert!(disk.read(&media.original_path).is_ok());
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    MediaLibrary::new(&mut database, &events, &ClockAt, storage).dispatch_outbox()?;
    assert!(disk.read(&media.original_path).is_err());
    assert!(disk.read(&integer_media.original_path).is_ok());
    assert!(disk.read(&string_media.original_path).is_ok());
    Ok(())
}

#[test]
fn independent_connections_serialize_retention_and_merge_parallel_conversion_results() -> Result<()>
{
    use std::sync::{Arc, Barrier};
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("db.sqlite");
    let files = directory.path().join("files");
    let mut database = SqliteDatabase::open(&path)?;
    database.migrate(&[&MediaMigration])?;
    let barrier = Arc::new(Barrier::new(4));
    let handles: Vec<_> = (0..4)
        .map(|thread| {
            let path = path.clone();
            let files = files.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || -> Result<()> {
                let mut database = SqliteDatabase::open(path)?;
                let events = LocalEvents::default();
                let mut disk = LocalDisk::new(files, None)?;
                let mut storage = Storage::new();
                storage.add("public", &mut disk);
                let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
                library.register_collection(
                    "Article",
                    Collection::new("latest")
                        .only_keep_latest(std::num::NonZeroUsize::new(3).unwrap()),
                );
                barrier.wait();
                for index in 0..8 {
                    library
                        .add_media_from_string(&owner(), &format!("thread {thread}, item {index}"))
                        .to_media_collection("latest", None)?;
                }
                Ok(())
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap()?;
    }
    let mut disk = LocalDisk::new(&files, None)?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    library.dispatch_outbox()?;
    let retained = library.get_media(&owner(), "latest")?;
    assert_eq!(retained.len(), 3);
    assert_eq!(
        retained
            .iter()
            .map(|media| media.order_column)
            .collect::<Vec<_>>(),
        vec![30, 31, 32]
    );
    for media in &retained {
        assert!(!library.download(media, "")?.bytes.is_empty());
    }
    let mut input = Cursor::new(Vec::new());
    RgbImage::new(80, 40).write_to(&mut input, ImageFormat::Png)?;
    let media = library
        .add_media_from_bytes(&owner(), "image.png", input.into_inner())
        .to_media_collection("images", None)?;
    drop(library);
    let barrier = Arc::new(Barrier::new(2));
    struct Synchronized(Arc<Barrier>);
    impl ImageProcessor for Synchronized {
        fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
            self.0.wait();
            RasterProcessor.convert(input, mime, conversion)
        }
    }
    let handles: Vec<_> = [("wide", 20), ("small", 8)]
        .into_iter()
        .map(|(name, width)| {
            let barrier = barrier.clone();
            let path = path.clone();
            let files = files.clone();
            let id = media.id;
            std::thread::spawn(move || -> Result<()> {
                let mut database = SqliteDatabase::open(path)?;
                let events = LocalEvents::default();
                let mut disk = LocalDisk::new(files, None)?;
                let mut storage = Storage::new();
                storage.add("public", &mut disk);
                let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
                library.image_processor(Synchronized(barrier));
                library.perform_conversion(id, &Conversion::new(name).width(width).non_optimized())
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap()?;
    }
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
    let media = library.find(media.id)?;
    assert_eq!(media.generated_conversions.len(), 2);
    use image::GenericImageView;
    assert_eq!(
        image::load_from_memory(&library.download(&media, "wide")?.bytes)?.dimensions(),
        (20, 10)
    );
    assert_eq!(
        image::load_from_memory(&library.download(&media, "small")?.bytes)?.dimensions(),
        (8, 4)
    );
    struct Paused(Arc<Barrier>);
    impl ImageProcessor for Paused {
        fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
            self.0.wait();
            self.0.wait();
            RasterProcessor.convert(input, mime, conversion)
        }
    }
    let barrier = Arc::new(Barrier::new(2));
    let pause = barrier.clone();
    let id = media.id;
    let pending = std::thread::spawn(move || -> Result<()> {
        let mut database = SqliteDatabase::open(path)?;
        let events = LocalEvents::default();
        let mut disk = LocalDisk::new(files, None)?;
        let mut storage = Storage::new();
        storage.add("public", &mut disk);
        let mut library = MediaLibrary::new(&mut database, &events, &ClockAt, storage);
        library.image_processor(Paused(pause));
        library.perform_conversion(id, &Conversion::new("wide").width(20).non_optimized())
    });
    barrier.wait();
    let mut edited = library.find(media.id)?;
    edited
        .manipulations
        .insert("wide".into(), vec![Manipulation::Rotate90]);
    library.save(&mut edited)?;
    barrier.wait();
    assert!(pending.join().unwrap().is_err());
    assert_eq!(
        image::load_from_memory(&library.download(&edited, "wide")?.bytes)?.dimensions(),
        (20, 10)
    );
    library.perform_conversion(media.id, &Conversion::new("wide").width(20).non_optimized())?;
    assert_eq!(
        image::load_from_memory(&library.download(&library.find(media.id)?, "wide")?.bytes)?
            .dimensions(),
        (20, 40)
    );
    Ok(())
}
