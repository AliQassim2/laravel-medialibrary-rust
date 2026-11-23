use image::{ImageFormat, RgbImage};
use spatie_laravel_contracts::{Disk, database::Database};
use spatie_laravel_standin::{
    adapters::LocalEvents,
    database::SqliteDatabase,
    filesystem::{LocalDisk, SystemClock},
};
use spatie_medialibrary::*;
use std::{io::Cursor, sync::atomic::AtomicBool};

fn owner() -> ModelRef {
    ModelRef {
        kind: "Article".into(),
        id: 1.into(),
    }
}

#[test]
fn maintenance_selection_and_clear_do_not_skip_records_across_pages() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut disk = LocalDisk::new(root.path(), None)?;
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&MediaMigration])?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
    for _ in 0..132 {
        library
            .add_media_from_string(&owner(), "data")
            .to_media_collection("docs", None)?;
    }
    let mut exists = |_: &ModelRef| Ok(true);
    let first = Maintenance::Clear {
        selection: Selection {
            ids: vec![2, 3, 6],
            starting_from_id: Some(3),
            exclude_starting_id: true,
            ..Selection::default()
        },
        force: false,
    };
    assert!(library.maintenance(&first, true, &mut exists).is_err());
    assert_eq!(
        library.maintenance(&first, false, &mut exists)?.processed,
        1
    );
    assert!(matches!(library.find(6), Err(Error::NotFound(6))));
    assert!(library.find(2).is_ok());
    assert!(library.find(3).is_ok());
    let clear = Maintenance::Clear {
        selection: Selection {
            model_type: Some("Article".into()),
            collection_name: Some("docs".into()),
            ..Selection::default()
        },
        force: true,
    };
    assert_eq!(
        library.maintenance(&clear, true, &mut exists)?.processed,
        131
    );
    assert!(library.get_media(&owner(), "*")?.is_empty());
    Ok(())
}

#[test]
fn regeneration_queues_selected_missing_work_and_clean_respects_dry_run_and_prefix() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut disk = LocalDisk::new(root.path(), None)?;
    disk.put("owned/orphan.txt", b"orphan")?;
    disk.put("neighbor.txt", b"unrelated")?;
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&MediaMigration])?;
    let events = LocalEvents::default();
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
    library.path_generator(DefaultPathGenerator {
        prefix: "owned".into(),
    });
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::new(80, 40).write_to(&mut bytes, ImageFormat::Png)?;
    let media = library
        .add_media_from_bytes(&owner(), "image.png", bytes.into_inner())
        .to_media_collection("photos", None)?;
    library.register_conversion(
        "Article",
        Conversion::new("thumb")
            .width(12)
            .non_optimized()
            .non_queued(),
    );
    let regenerate = Maintenance::Regenerate {
        selection: Selection::default(),
        only: vec!["thumb".into()],
        only_missing: true,
        with_responsive_images: false,
        queue_all: true,
        force: false,
    };
    let mut exists = |_: &ModelRef| Ok(true);
    assert!(
        library
            .maintenance(&regenerate, false, &mut exists)?
            .errors
            .is_empty()
    );
    assert!(!library.find(media.id)?.has_generated_conversion("thumb"));
    let options = WorkerOptions {
        once: true,
        ..WorkerOptions::default()
    };
    assert_eq!(
        library.run_worker(&options, &AtomicBool::new(false), &mut |error| panic!(
            "{error}"
        ))?,
        1
    );
    assert!(library.find(media.id)?.has_generated_conversion("thumb"));
    library.maintenance(&regenerate, false, &mut exists)?;
    assert_eq!(
        library.run_worker(&options, &AtomicBool::new(false), &mut |error| panic!(
            "{error}"
        ))?,
        0
    );
    let clean = Maintenance::Clean {
        selection: Selection::default(),
        disk: None,
        dry_run: true,
        delete_orphaned: false,
        skip_conversions: true,
        rate_limit: None,
        force: false,
        exclusive_prefix: Some("owned".into()),
    };
    let report = library.maintenance(&clean, false, &mut exists)?;
    assert_eq!(
        report.files,
        vec![("public".into(), "owned/orphan.txt".into())]
    );
    assert!(root.path().join("owned/orphan.txt").exists());
    let mut clean = clean;
    if let Maintenance::Clean { dry_run, .. } = &mut clean {
        *dry_run = false;
    }
    library.maintenance(&clean, false, &mut exists)?;
    assert!(!root.path().join("owned/orphan.txt").exists());
    assert!(root.path().join("neighbor.txt").exists());
    assert_eq!(
        library.download(&library.find(media.id)?, "")?.bytes.len() as u64,
        media.size
    );
    Ok(())
}

#[cfg(feature = "runtime")]
#[test]
fn executable_worker_drains_persisted_jobs_after_application_exits() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("db.sqlite");
    let files = root.path().join("files");
    let mut database = SqliteDatabase::open(&path)?;
    database.migrate(&[&MediaMigration])?;
    let events = LocalEvents::default();
    let mut disk = LocalDisk::new(&files, None)?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let mut library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
    library.register_conversion(
        "Article",
        Conversion::new("thumb").width(11).non_optimized(),
    );
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::new(60, 30).write_to(&mut bytes, ImageFormat::Png)?;
    let media = library
        .add_media_from_bytes(&owner(), "image.png", bytes.into_inner())
        .to_media_collection("photos", None)?;
    drop(library);
    drop(database);
    let config = root.path().join("app.json");
    std::fs::write(
        &config,
        serde_json::to_vec(
            &serde_json::json!({"database":path,"disks":{"public":{"root":files}}}),
        )?,
    )?;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_medialibrary"))
        .arg("--config")
        .arg(&config)
        .args(["media-library:work", "--stop-when-empty"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "1 jobs completed"
    );
    let mut database = SqliteDatabase::open(&path)?;
    let mut storage = Storage::new();
    storage.add("public", &mut disk);
    let library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
    let media = library.find(media.id)?;
    let image = image::load_from_memory(&library.download(&media, "thumb")?.bytes)?;
    assert_eq!(image.width(), 11);
    Ok(())
}
