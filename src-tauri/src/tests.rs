use crate::{
    classify, db,
    model::{Options, Rule},
    organizer::{self, Control},
    safety,
};
use std::{collections::HashSet, fs, path::Path, time::SystemTime};

#[test]
fn filename_mentions_do_not_create_application_provenance() {
    assert_eq!(
        classify::source(Path::new("Downloads/Chrome overview.pdf")).0,
        "Unknown source"
    );
    assert_eq!(
        classify::source(Path::new("Downloads/Telegram Desktop/report.pdf")).0,
        "Telegram"
    );
    assert_eq!(
        classify::source(Path::new("Downloads/Screenshot 2026.png")).0,
        "Screenshots"
    );
}

#[cfg(windows)]
#[test]
fn windows_zone_identifier_retains_url_with_folder_hint() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("Chrome");
    fs::create_dir(&folder).unwrap();
    let file = folder.join("sample.pdf");
    fs::write(&file, b"sample").unwrap();
    let mut stream = file.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    fs::write(
        stream,
        b"[ZoneTransfer]\nZoneId=3\nReferrerUrl=https://example.com/download\n",
    )
    .unwrap();
    assert_eq!(
        classify::source(&file),
        ("Chrome".into(), Some("https://example.com/download".into()))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn macos_quarantine_reads_downloading_application() {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("sample.pdf");
    fs::write(&file, b"sample").unwrap();
    let path = CString::new(file.as_os_str().as_bytes()).unwrap();
    let value = b"0081;00000000;Google Chrome;example";
    assert_eq!(
        unsafe {
            libc::setxattr(
                path.as_ptr(),
                c"com.apple.quarantine".as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
                0,
            )
        },
        0
    );
    assert_eq!(classify::source(&file).0, "Chrome");
}

#[test]
fn preview_parent_category_includes_descendants_only() {
    let temp = tempfile::tempdir().unwrap();
    let db = db::open(&temp.path().join("plans.sqlite")).unwrap();
    db.execute(
        "INSERT INTO plans(id,root,options) VALUES('plan','root','{}')",
        [],
    )
    .unwrap();
    for category in [
        "PDFs/2026/November",
        "PDFs/2026/December",
        "PDFs/2025",
        "PDFsExtra",
    ] {
        db.execute("INSERT INTO planned(plan_id,source,destination,category,size,modified) VALUES('plan','source','destination',?1,1,0)", [category]).unwrap();
    }
    assert_eq!(
        organizer::page(&db, "plan", "PDFs/2026", 0, 100)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        organizer::page(&db, "plan", "PDFs", 0, 100).unwrap().len(),
        3
    );
    assert_eq!(
        organizer::page(&db, "plan", "PDFsExtra", 0, 100)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn rule_engine_matches_both_conditions_and_uses_first_match() {
    let options = Options {
        mode: "smart".into(),
        rules: vec![Rule {
            extension: ".PDF".into(),
            contains: "invoice".into(),
            destination: "Finance/Invoices".into(),
        }],
        ..Options::default()
    };
    assert_eq!(
        classify::destination(
            Path::new("January INVOICE.pdf"),
            &options,
            "Unknown source",
            "Invoices",
            SystemTime::now()
        )
        .unwrap(),
        Path::new("Finance/Invoices")
    );
    assert_eq!(
        classify::destination(
            Path::new("January invoice.txt"),
            &options,
            "Unknown source",
            "",
            SystemTime::now()
        )
        .unwrap(),
        Path::new("Documents")
    );
    assert!(safety::relative_destination("../outside").is_err());
    assert!(safety::relative_destination("C:/Windows").is_err());
    assert!(safety::relative_destination("Finance/../../outside").is_err());
}

#[test]
fn conflicts_receive_suffix_and_moves_never_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("report.pdf");
    let source = temp.path().join("source.pdf");
    fs::write(&target, b"existing").unwrap();
    fs::write(&source, b"new").unwrap();
    let next = safety::conflict_path(&target, &HashSet::new()).unwrap();
    assert_eq!(next.file_name().unwrap(), "report (1).pdf");
    assert!(safety::move_exclusive(&source, &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"existing");
    assert_eq!(fs::read(&source).unwrap(), b"new");
    safety::move_exclusive(&source, &next).unwrap();
    assert!(!source.exists());
    assert_eq!(fs::read(&next).unwrap(), b"new");
}

#[test]
fn project_detection_recognizes_manifests_and_solution_files() {
    let temp = tempfile::tempdir().unwrap();
    assert!(!safety::project(temp.path()));
    fs::write(temp.path().join("project.sln"), b"").unwrap();
    assert!(safety::project(temp.path()));
    fs::remove_file(temp.path().join("project.sln")).unwrap();
    fs::create_dir(temp.path().join(".git")).unwrap();
    assert!(safety::project(temp.path()));
}

#[test]
fn home_manifest_does_not_block_personal_folders() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("Home");
    let downloads = home.join("Downloads");
    let ordinary_folder = downloads.join("Mobile Devices");
    fs::create_dir_all(&ordinary_folder).unwrap();
    fs::write(home.join("package.json"), b"{}").unwrap();

    assert_eq!(safety::project_ancestor(&downloads, Some(&home)), None);
    assert_eq!(
        safety::project_ancestor(&ordinary_folder, Some(&home)),
        None
    );
    assert_eq!(
        safety::project_ancestor(&home, Some(&home)),
        Some(home.as_path())
    );

    let project = downloads.join("Project");
    let source = project.join("src");
    fs::create_dir_all(&source).unwrap();
    fs::write(project.join("package.json"), b"{}").unwrap();
    assert_eq!(
        safety::project_ancestor(&project, Some(&home)),
        Some(project.as_path())
    );
    assert_eq!(
        safety::project_ancestor(&source, Some(&home)),
        Some(project.as_path())
    );
}

#[test]
fn locked_file_is_detected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("locked.txt");
    fs::write(&path, b"locked").unwrap();
    #[cfg(windows)]
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap()
    };
    #[cfg(unix)]
    let lock = {
        use std::os::fd::AsRawFd;
        let f = fs::File::open(&path).unwrap();
        assert_eq!(
            unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
            0
        );
        f
    };
    assert!(!safety::unlocked(&path));
    drop(lock);
    assert!(safety::unlocked(&path));
}

#[test]
fn undo_keeps_provenance_and_preserves_a_new_file_at_original_path() {
    use rusqlite::params;
    use sha2::{Digest, Sha256};
    let home = dirs::home_dir().unwrap();
    let temp = tempfile::Builder::new()
        .prefix("wheredidisave-test-")
        .tempdir_in(home)
        .unwrap();
    let root = safety::root(temp.path()).unwrap();
    let original = root.join("invoice.txt");
    let destination = root.join("Documents").join("invoice.txt");
    fs::create_dir(destination.parent().unwrap()).unwrap();
    fs::write(&destination, b"invoice from example").unwrap();
    fs::write(&original, b"keep this").unwrap();
    let mut db = db::open(&root.join("test.sqlite")).unwrap();
    db.execute(
        "INSERT INTO runs(id,folder,status) VALUES('test',?1,'complete')",
        [root.to_str().unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO files VALUES(?1,'invoice.txt',20,'WhatsApp','Invoices',NULL,0)",
        [destination.to_str().unwrap()],
    )
    .unwrap();
    db.execute("INSERT INTO moves(run_id,src,dst,size,fingerprint,status) VALUES('test',?1,?2,20,?3,'moved')",params![original.to_str().unwrap(),destination.to_str().unwrap(),format!("{:x}",Sha256::digest(b"invoice from example"))]).unwrap();
    organizer::undo(&mut db, "test", &Control::default()).unwrap();
    let restored = root.join("invoice (1).txt");
    assert_eq!(fs::read(&original).unwrap(), b"keep this");
    assert_eq!(fs::read(&restored).unwrap(), b"invoice from example");
    assert!(!destination.exists());
    let results = db::search(&db, "WhatsApp").unwrap();
    assert_eq!(results[0].path, restored.to_str().unwrap());
}
