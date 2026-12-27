//! Regression tests for restores.
use super::*;

// a power cut during Restore can leave a "finished" journal over files never written to disk, and the restore
// request (restore-pending.json) is rewritten in place, so a crash mid-write leaves it empty. While the start updates
// the request, a reader must never find it empty or half-written; and every restored file is synced to disk.
#[test]
fn restore_request_never_empty_and_restored_files_synced() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let d = std::env::temp_dir().join(format!("gtm-reg-r156-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dir");
    let file = d.join(PENDING);
    // A big request (a long folder name), so a rewrite takes long enough to be seen part way.
    let request = json!({ "code": "ABCD-EFGH-IJKL", "dir": d.join("no-such-backup").join("x".repeat(4000)), "tries": 0 })
        .to_string();
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let torn = std::sync::Arc::new(AtomicUsize::new(0));
    let reader = {
        let (file, done, torn) = (file.clone(), done.clone(), torn.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if let Ok(t) = std::fs::read_to_string(&file)
                    && serde_json::from_str::<Value>(&t).is_err()
                {
                    torn.fetch_add(1, Ordering::Relaxed);
                }
            }
        })
    };
    let tmp = d.join("request.tmp");
    for _ in 0..3000 {
        // The request as the Restore menu leaves it (written whole, then moved in place).
        std::fs::write(&tmp, &request).expect("request");
        std::fs::rename(&tmp, &file).expect("request");
        let _ = resume_restore(&d, &json!({}), &|_| Ok(()));
        if torn.load(Ordering::Relaxed) > 0 {
            break;
        }
    }
    done.store(true, Ordering::Relaxed);
    reader.join().expect("reader");
    let torn = torn.load(Ordering::Relaxed);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(
        torn, 0,
        "the restore request was seen empty or half-written {torn} times while the start updated it"
    );
    // Restored files reach the disk before the journal says the restore finished.
    let src = include_str!("backup.rs");
    let at = src
        .find("u.take(&mut piece[..n])?;")
        .expect("the unpack loop");
    assert!(
        src[at..at + 700].contains("sync"),
        "restored files are flushed but never synced to disk before the journal moves on"
    );
}
