use serde_json::json;
use spatie_laravel_contracts::{Disk, DurableQueue, Job, Queue};
use spatie_laravel_standin::{filesystem::LocalDisk, queue::SqliteQueue};

#[test]
fn storage_survives_reopening_and_rejects_unsafe_keys() {
    let directory = tempfile::tempdir().unwrap();
    let mut disk =
        LocalDisk::new(directory.path(), Some("https://example.test/media".into())).unwrap();
    disk.put("42/a b+.txt", b"original\0bytes").unwrap();
    disk.put("42/a b+.txt", b"replacement").unwrap();
    assert_eq!(
        disk.url("42/a b+.txt").unwrap(),
        "https://example.test/media/42/a%20b%2B.txt"
    );
    let mut disk = LocalDisk::new(directory.path(), None).unwrap();
    assert_eq!(disk.get("42/a b+.txt").unwrap(), b"replacement");
    assert!(disk.url("42/a b+.txt").is_err());
    for key in [
        "../escape",
        "/absolute",
        "C:/drive",
        "a/../escape",
        "a\\b",
        "a//b",
    ] {
        assert!(disk.put(key, b"no").is_err(), "{key}");
    }
    disk.delete("42/a b+.txt").unwrap();
    disk.delete("42/a b+.txt").unwrap();
    assert!(disk.get("42/a b+.txt").is_err());
}

#[cfg(unix)]
#[test]
fn storage_rejects_symlinks_inside_the_root() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
    let mut disk = LocalDisk::new(root.path(), None).unwrap();
    assert!(disk.put("link/file", b"escape").is_err());
    assert!(!outside.path().join("file").exists());
}

#[test]
fn reservations_survive_restart_expire_and_reject_stale_acknowledgements() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("queue.sqlite");
    let job = Job {
        name: "convert".into(),
        payload: json!({"id":17}),
    };
    let mut queue = SqliteQueue::open(&path).unwrap();
    queue.push("media", job.clone()).unwrap();
    assert!(queue.reserve("other", 100, 5).unwrap().is_none());
    let first = queue.reserve("media", 100, 5).unwrap().unwrap();
    drop(queue);
    let mut queue = SqliteQueue::open(&path).unwrap();
    assert!(queue.reserve("media", 104, 5).unwrap().is_none());
    let second = queue.reserve("media", 105, 5).unwrap().unwrap();
    assert_eq!(second.job, job);
    assert_eq!(second.attempt, 2);
    assert!(queue.acknowledge(&first).is_err());
    assert!(queue.release(&first, 110, "late", 3).is_err());
    queue.acknowledge(&second).unwrap();
    assert!(queue.reserve("media", 200, 5).unwrap().is_none());
}

#[test]
fn failed_jobs_back_off_then_remain_inspectable() {
    let directory = tempfile::tempdir().unwrap();
    let mut queue = SqliteQueue::open(directory.path().join("queue.sqlite")).unwrap();
    let job = Job {
        name: "convert".into(),
        payload: json!({}),
    };
    queue.push("media", job.clone()).unwrap();
    let first = queue.reserve("media", 10, 3).unwrap().unwrap();
    queue.release(&first, 20, "transient", 2).unwrap();
    assert!(queue.reserve("media", 19, 3).unwrap().is_none());
    let second = queue.reserve("media", 20, 3).unwrap().unwrap();
    queue.release(&second, 30, "permanent", 2).unwrap();
    assert!(queue.reserve("media", 100, 3).unwrap().is_none());
    assert_eq!(
        queue.failed_jobs().unwrap(),
        vec![(second.id, job, "permanent".into())]
    );
    assert!(queue.reserve("media", 0, 0).is_err());
}
