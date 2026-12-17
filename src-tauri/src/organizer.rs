use crate::{
    classify,
    db::{self, Result},
    model::{Options, Planned, Progress, Summary},
    safety,
};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};
use uuid::Uuid;

#[derive(Default)]
pub struct Control {
    pub progress: Mutex<Progress>,
    pub cancel: AtomicBool,
    pub paused: AtomicBool,
    pub busy: AtomicBool,
}
impl Control {
    pub fn update(&self, change: impl FnOnce(&mut Progress)) {
        change(&mut self.progress.lock().unwrap());
    }
    pub fn checkpoint(&self) -> bool {
        while self.paused.load(Ordering::Relaxed) && !self.cancel.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(100));
        }
        !self.cancel.load(Ordering::Relaxed)
    }
    pub fn launch(
        self: &Arc<Self>,
        stage: &str,
        work: impl FnOnce(Arc<Self>) -> Result<()> + Send + 'static,
    ) -> Result<()> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err("An organizer operation is already running.".into());
        }
        self.cancel.store(false, Ordering::Relaxed);
        self.paused.store(false, Ordering::Relaxed);
        self.update(|p| {
            *p = Progress {
                stage: stage.into(),
                ..Progress::default()
            }
        });
        let control = self.clone();
        thread::spawn(move || {
            let result = work(control.clone());
            if let Err(error) = result {
                control.update(|p| {
                    p.stage = "error".into();
                    p.error = Some(error);
                });
            }
            control.update(|p| p.paused = false);
            control.busy.store(false, Ordering::Release);
        });
        Ok(())
    }
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| "Path contains unsupported characters.".into())
}
fn modified(meta: &fs::Metadata) -> Result<i64> {
    Ok(meta
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos()
        .min(i64::MAX as u128) as i64)
}
fn digest(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn skip(summary: &mut Summary, reason: &str) {
    *summary.skipped.entry(reason.into()).or_default() += 1;
}

pub fn scan(
    db: &mut Connection,
    requested: &Path,
    options: Options,
    control: &Control,
    new_after: Option<i64>,
) -> Result<Summary> {
    classify::validate(&options)?;
    let root = safety::root(requested)?;
    let plan_id = Uuid::new_v4().to_string();
    let mut summary = Summary {
        plan_id: plan_id.clone(),
        folder: path_text(&root)?.into(),
        ..Summary::default()
    };
    let opened = safety::open_files()?;
    let mut reserved = HashSet::new();
    let organized: HashSet<String> = {
        let mut statement = db
            .prepare("SELECT path FROM organized")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(|e| e.to_string())?
    };
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO plans(id,root,options) VALUES(?1,?2,?3)",
        params![
            plan_id,
            summary.folder,
            serde_json::to_string(&options).map_err(|e| e.to_string())?
        ],
    )
    .map_err(|e| e.to_string())?;
    let mut directories = vec![root.clone()];
    let mut visited = 0u64;
    let mut checked_destinations = std::collections::HashMap::new();
    while let Some(directory) = directories.pop() {
        if !control.checkpoint() {
            break;
        }
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => {
                skip(&mut summary, "Inaccessible folders");
                continue;
            }
        };
        for entry in entries {
            if !control.checkpoint() {
                break;
            }
            visited += 1;
            if visited % 64 == 0 {
                control.update(|p| {
                    p.done = visited;
                    p.message = format!("{} files ready for review", summary.files);
                });
                thread::sleep(Duration::from_millis(2));
            }
            let entry = match entry {
                Ok(e) => e,
                Err(_) => {
                    skip(&mut summary, "Inaccessible entries");
                    continue;
                }
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => {
                    skip(&mut summary, "Inaccessible entries");
                    continue;
                }
            };
            if meta.is_dir() {
                if options.recursive
                    && !meta.file_type().is_symlink()
                    && !safety::hidden(&path, &meta)
                    && !safety::protected(&path)
                    && !safety::ignored(&path, &options)
                    && !organized.contains(path.to_string_lossy().as_ref())
                    && !safety::project(&path)
                {
                    directories.push(path);
                } else {
                    skip(&mut summary, "Skipped folders");
                }
                continue;
            }
            if let Some(reason) = safety::skip_file(&path, &meta, &options, &opened) {
                skip(&mut summary, reason);
                continue;
            }
            if let Some(cutoff) = new_after {
                if meta
                    .created()
                    .or_else(|_| meta.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .is_none_or(|t| (t.as_secs() as i64) < cutoff)
                {
                    continue;
                }
            }
            if path.to_str().is_none() {
                skip(&mut summary, "Unsupported filename");
                continue;
            }
            let time = modified(&meta)?;
            let (source, category) = db::index(&tx, &path, meta.len(), time)?;
            let relative = classify::destination(
                &path,
                &options,
                &source,
                &category,
                meta.modified().map_err(|e| e.to_string())?,
            )?;
            let parent = root.join(&relative);
            if path.parent() == Some(parent.as_path()) {
                skip(&mut summary, "Already organized");
                continue;
            }
            if !*checked_destinations
                .entry(parent.clone())
                .or_insert_with(|| safety::safe_parent(&root, &parent, false).is_ok())
            {
                skip(&mut summary, "Protected destination");
                continue;
            }
            let target = match safety::conflict_path(
                &parent.join(classify::filename(&path, &options)),
                &reserved,
            ) {
                Ok(path) => path,
                Err(_) => {
                    skip(&mut summary, "Unavailable destination");
                    continue;
                }
            };
            reserved.insert(target.to_string_lossy().to_lowercase());
            let folder = relative.to_string_lossy().replace('\\', "/");
            tx.execute("INSERT INTO planned(plan_id,source,destination,category,size,modified) VALUES(?1,?2,?3,?4,?5,?6)",params![plan_id,path_text(&path)?,path_text(&target)?,folder,meta.len(),time]).map_err(|e| e.to_string())?;
            let count = summary.categories.entry(folder).or_default();
            count.files += 1;
            count.bytes += meta.len();
            summary.files += 1;
            summary.bytes += meta.len();
        }
    }
    if control.cancel.load(Ordering::Relaxed) {
        drop(tx);
        control.update(|p| {
            p.stage = "cancelled".into();
            p.message = "Scan cancelled. No files moved.".into();
        });
        return Ok(Summary::default());
    }
    tx.execute(
        "UPDATE plans SET summary=?1 WHERE id=?2",
        params![
            serde_json::to_string(&summary).map_err(|e| e.to_string())?,
            plan_id
        ],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    control.update(|p| {
        p.stage = "review".into();
        p.done = visited;
        p.summary = Some(summary.clone());
        p.message = "Review the proposed moves".into();
    });
    Ok(summary)
}

pub fn page(
    db: &Connection,
    plan: &str,
    category: &str,
    offset: u64,
    limit: u64,
) -> Result<Vec<Planned>> {
    let mut stmt=db.prepare("SELECT id,source,destination,category,size FROM planned WHERE plan_id=?1 AND (?2='' OR category=?2 OR substr(category,1,length(?2)+1)=?2||'/') ORDER BY category,id LIMIT ?3 OFFSET ?4").map_err(|e|e.to_string())?;
    let rows = stmt
        .query_map(params![plan, category, limit.min(500), offset], |r| {
            Ok(Planned {
                id: r.get(0)?,
                source: r.get(1)?,
                destination: r.get(2)?,
                category: r.get(3)?,
                size: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

pub fn selected(
    db: &Connection,
    plan: &str,
    exclude_ids: &[i64],
    exclude_categories: &[String],
) -> Result<Vec<(Planned, i64)>> {
    let ids: HashSet<_> = exclude_ids.iter().collect();
    let categories: HashSet<_> = exclude_categories.iter().collect();
    let mut stmt=db.prepare("SELECT id,source,destination,category,size,modified FROM planned WHERE plan_id=?1 ORDER BY id").map_err(|e|e.to_string())?;
    let rows = stmt
        .query_map([plan], |r| {
            Ok((
                Planned {
                    id: r.get(0)?,
                    source: r.get(1)?,
                    destination: r.get(2)?,
                    category: r.get(3)?,
                    size: r.get(4)?,
                },
                r.get(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let rows = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .filter(|(p, _)| !ids.contains(&p.id) && !categories.contains(&p.category))
        .collect())
}

pub fn apply(
    db: &mut Connection,
    plan: &str,
    ids: &[i64],
    categories: &[String],
    confirmed: bool,
    control: &Control,
) -> Result<()> {
    let (root, options): (String, String) = db
        .query_row(
            "SELECT root,options FROM plans WHERE id=?1 AND summary IS NOT NULL",
            [plan],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let root = safety::root(Path::new(&root))?;
    let options: Options = serde_json::from_str(&options).map_err(|e| e.to_string())?;
    let items = selected(db, plan, ids, categories)?;
    if items.len() > 100 && !confirmed {
        return Err("Confirm runs of more than 100 files before applying.".into());
    }
    let run_id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO runs(id,folder,status) VALUES(?1,?2,'running')",
        params![run_id, path_text(&root)?],
    )
    .map_err(|e| e.to_string())?;
    control.update(|p| {
        p.total = items.len() as u64;
        p.run_id = Some(run_id.clone());
    });
    let mut folders = HashSet::new();
    let mut opened = safety::open_files()?;
    let mut directory_checks = HashMap::new();
    for (index, (item, time)) in items.into_iter().enumerate() {
        if !control.checkpoint() {
            break;
        }
        if index % 32 == 0 {
            opened = safety::open_files()?;
            thread::sleep(Duration::from_millis(2));
        }
        let result = perform_move(
            db,
            &root,
            &options,
            &run_id,
            &item,
            time,
            &opened,
            &mut directory_checks,
        );
        control.update(|p| {
            p.done += 1;
            match result {
                Ok(()) => {
                    p.moved += 1;
                    p.bytes += item.size;
                    folders.insert(item.category.clone());
                    p.folders = folders.len() as u64;
                }
                Err(error) => {
                    p.skipped += 1;
                    p.message = error;
                }
            }
        });
    }
    let cancelled = control.cancel.load(Ordering::Relaxed);
    db.execute(
        "UPDATE runs SET status=?1 WHERE id=?2",
        params![if cancelled { "cancelled" } else { "complete" }, run_id],
    )
    .map_err(|e| e.to_string())?;
    control.update(|p| {
        p.stage = "complete".into();
        p.message = if cancelled {
            "Stopped safely. Completed moves can be undone.".into()
        } else {
            "Organization complete".into()
        };
    });
    Ok(())
}

fn perform_move(
    db: &mut Connection,
    root: &Path,
    options: &Options,
    run: &str,
    item: &Planned,
    time: i64,
    opened: &HashSet<PathBuf>,
    directory_checks: &mut HashMap<PathBuf, (Instant, bool)>,
) -> Result<()> {
    let from = Path::new(&item.source);
    let to = Path::new(&item.destination);
    let parent = to.parent().ok_or("Invalid destination")?;
    safety::safe_parent_cached(
        root,
        from.parent().ok_or("Invalid source")?,
        false,
        directory_checks,
    )?;
    let meta = fs::symlink_metadata(from).map_err(|e| e.to_string())?;
    if safety::skip_file(from, &meta, options, opened).is_some()
        || meta.len() != item.size
        || modified(&meta)? != time
    {
        return Err(format!("File changed or is open: {}", from.display()));
    }
    safety::safe_parent_cached(root, parent, true, directory_checks)?;
    if fs::symlink_metadata(to).is_ok() {
        return Err(format!(
            "Destination now exists: {}. Scan again to resolve it.",
            to.display()
        ));
    }
    let fingerprint = digest(from)?;
    if modified(&fs::symlink_metadata(from).map_err(|e| e.to_string())?)? != time
        || !safety::unlocked(from)
    {
        return Err("File changed during review".into());
    }
    db.execute("INSERT INTO moves(run_id,src,dst,size,fingerprint,status) VALUES(?1,?2,?3,?4,?5,'pending')",params![run,item.source,item.destination,item.size,fingerprint]).map_err(|e|e.to_string())?;
    let id = db.last_insert_rowid();
    if let Err(error) = safety::move_exclusive(from, to) {
        db.execute(
            "UPDATE moves SET status='failed',error=?1 WHERE id=?2",
            params![error.to_string(), id],
        )
        .map_err(|e| e.to_string())?;
        return Err(error.to_string());
    }
    let tx = db.transaction().map_err(|e| e.to_string())?;
    db::relocate(&tx, &item.source, &item.destination)?;
    for directory in parent.ancestors().take_while(|p| *p != root) {
        tx.execute(
            "INSERT OR IGNORE INTO organized VALUES(?1)",
            [path_text(directory)?],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute("UPDATE moves SET status='moved' WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn undo(db: &mut Connection, run: &str, control: &Control) -> Result<()> {
    let root: String = db
        .query_row("SELECT folder FROM runs WHERE id=?1", [run], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let root = safety::root(Path::new(&root))?;
    let moves: Vec<(i64, String, String, String, u64)> = {
        let mut stmt=db.prepare("SELECT id,src,dst,fingerprint,size FROM moves WHERE run_id=?1 AND status='moved' ORDER BY id DESC").map_err(|e|e.to_string())?;
        let rows = stmt
            .query_map([run], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(|e| e.to_string())?
    };
    control.update(|p| {
        p.total = moves.len() as u64;
        p.run_id = Some(run.into());
    });
    let mut opened = safety::open_files()?;
    let mut directory_checks = HashMap::new();
    for (index, (id, src, dst, hash, size)) in moves.into_iter().enumerate() {
        if !control.checkpoint() {
            break;
        }
        if index % 32 == 0 {
            opened = safety::open_files()?;
        }
        let result = (|| -> Result<()> {
            let from = Path::new(&dst);
            let original = Path::new(&src);
            safety::safe_parent_cached(
                &root,
                from.parent().ok_or("Invalid source")?,
                false,
                &mut directory_checks,
            )?;
            safety::safe_parent_cached(
                &root,
                original.parent().ok_or("Invalid original path")?,
                true,
                &mut directory_checks,
            )?;
            if opened.contains(from)
                || !safety::unlocked(from)
                || fs::symlink_metadata(from)
                    .map_err(|e| e.to_string())?
                    .file_type()
                    .is_symlink()
                || digest(from)? != hash
            {
                return Err("Moved file is open, missing, or changed.".into());
            }
            let to = safety::conflict_path(original, &HashSet::new())?;
            let to = path_text(&to)?.to_owned();
            db.execute(
                "UPDATE moves SET status='undo_pending',undo_path=?1 WHERE id=?2",
                params![to, id],
            )
            .map_err(|e| e.to_string())?;
            if let Err(error) = safety::move_exclusive(from, Path::new(&to)) {
                db.execute(
                    "UPDATE moves SET status='moved',error=?1 WHERE id=?2",
                    params![error.to_string(), id],
                )
                .map_err(|e| e.to_string())?;
                return Err(error.to_string());
            }
            let tx = db.transaction().map_err(|e| e.to_string())?;
            db::relocate(&tx, &dst, &to)?;
            tx.execute(
                "UPDATE moves SET status='undone',error=NULL WHERE id=?1",
                [id],
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(())
        })();
        control.update(|p| {
            p.done += 1;
            if result.is_ok() {
                p.moved += 1;
                p.bytes += size;
            } else {
                p.skipped += 1;
                p.message = result.unwrap_err();
            }
        });
    }
    db.execute("UPDATE runs SET status=CASE WHEN EXISTS(SELECT 1 FROM moves WHERE run_id=?1 AND status IN ('moved','pending','undo_pending')) THEN 'partially reverted' ELSE 'reverted' END WHERE id=?1",[run]).map_err(|e|e.to_string())?;
    control.update(|p| {
        p.stage = "undone".into();
        p.message = "Undo finished".into();
    });
    Ok(())
}

pub fn recover(db: &mut Connection) -> Result<()> {
    let entries: Vec<(i64, String, String, String, String, Option<String>)> = {
        let mut stmt=db.prepare("SELECT id,src,dst,fingerprint,status,undo_path FROM moves WHERE status IN ('pending','undo_pending')").map_err(|e|e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(|e| e.to_string())?
    };
    for (id, src, dst, hash, status, undo) in entries {
        let (from, to, success, failure) = if status == "pending" {
            (src, dst, "moved", "failed")
        } else {
            (
                dst,
                undo.ok_or("Missing undo destination")?,
                "undone",
                "moved",
            )
        };
        let from_exists = Path::new(&from).exists();
        let to_exists = Path::new(&to).exists();
        if !from_exists && to_exists && digest(Path::new(&to)).is_ok_and(|v| v == hash) {
            let tx = db.transaction().map_err(|e| e.to_string())?;
            db::relocate(&tx, &from, &to)?;
            tx.execute(
                "UPDATE moves SET status=?1 WHERE id=?2",
                params![success, id],
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
        } else if from_exists && !to_exists {
            db.execute(
                "UPDATE moves SET status=?1 WHERE id=?2",
                params![failure, id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    db.execute(
        "UPDATE runs SET status='interrupted' WHERE status='running'",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
