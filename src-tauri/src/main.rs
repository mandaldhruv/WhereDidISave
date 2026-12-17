#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod classify;
mod db;
mod model;
mod organizer;
mod safety;
#[cfg(test)]
mod tests;

use db::Result;
use model::{History, IndexedFile, Options, Planned, Progress, Settings};
use organizer::Control;
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
    thread,
    time::{Duration, Instant},
};
use tauri::{Manager, State};

struct AppState {
    database: PathBuf,
    control: Arc<Control>,
}

#[tauri::command]
fn folders() -> Vec<(String, String)> {
    [
        ("Downloads", dirs::download_dir()),
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
    ]
    .into_iter()
    .filter_map(|(name, path)| {
        path.filter(|p| p.is_dir())
            .map(|p| (name.into(), p.to_string_lossy().into_owned()))
    })
    .collect()
}
#[tauri::command]
fn scan(folder: String, options: Options, state: State<AppState>) -> Result<()> {
    classify::validate(&options)?;
    let database = state.database.clone();
    state.control.launch("scanning", move |control| {
        organizer::scan(
            &mut db::open(&database)?,
            &PathBuf::from(folder),
            options,
            &control,
            None,
        )?;
        Ok(())
    })
}
#[tauri::command]
fn progress(state: State<AppState>) -> Progress {
    state.control.progress.lock().unwrap().clone()
}
#[tauri::command]
fn pause(paused: bool, state: State<AppState>) {
    state.control.paused.store(paused, Ordering::Relaxed);
    state.control.update(|p| p.paused = paused);
}
#[tauri::command]
fn cancel(state: State<AppState>) {
    state.control.cancel.store(true, Ordering::Relaxed);
    state.control.paused.store(false, Ordering::Relaxed);
}
#[tauri::command]
fn reset_progress(state: State<AppState>) -> Result<()> {
    if state.control.busy.load(Ordering::Acquire) {
        return Err("An operation is still running".into());
    }
    state.control.update(|p| *p = Progress::default());
    Ok(())
}
#[tauri::command]
fn preview(
    plan_id: String,
    category: String,
    offset: u64,
    limit: u64,
    state: State<AppState>,
) -> Result<Vec<Planned>> {
    organizer::page(
        &db::open(&state.database)?,
        &plan_id,
        &category,
        offset,
        limit,
    )
}
#[tauri::command]
fn apply(
    plan_id: String,
    exclude_ids: Vec<i64>,
    exclude_categories: Vec<String>,
    confirmed: bool,
    state: State<AppState>,
) -> Result<()> {
    let database = state.database.clone();
    state.control.launch("applying", move |control| {
        organizer::apply(
            &mut db::open(&database)?,
            &plan_id,
            &exclude_ids,
            &exclude_categories,
            confirmed,
            &control,
        )
    })
}
#[tauri::command]
fn undo(run_id: String, state: State<AppState>) -> Result<()> {
    let database = state.database.clone();
    state.control.launch("undoing", move |control| {
        organizer::undo(&mut db::open(&database)?, &run_id, &control)
    })
}
#[tauri::command]
fn history(state: State<AppState>) -> Result<Vec<History>> {
    db::history(&db::open(&state.database)?)
}
#[tauri::command]
fn settings(state: State<AppState>) -> Result<Settings> {
    db::settings(&db::open(&state.database)?)
}
#[tauri::command]
fn save_settings(mut value: Settings, state: State<AppState>) -> Result<()> {
    classify::validate(&value.defaults)?;
    for preset in &value.presets {
        classify::validate(&Options {
            rules: preset.rules.clone(),
            ..Options::default()
        })?;
    }
    let connection = db::open(&state.database)?;
    let previous = db::settings(&connection)?;
    for watch in &mut value.watches {
        classify::validate(&watch.options)?;
        if watch.enabled {
            safety::root(&PathBuf::from(&watch.folder))?;
            watch.enabled_at = previous
                .watches
                .iter()
                .find(|old| old.folder == watch.folder && old.enabled && old.enabled_at > 0)
                .map(|old| old.enabled_at)
                .unwrap_or_else(|| chrono::Utc::now().timestamp());
        }
        if watch.interval_minutes < 1 {
            return Err("Auto-organize interval must be at least one minute.".into());
        }
    }
    db::save_settings(&connection, &value)
}
#[tauri::command]
fn export_report(
    plan_id: String,
    exclude_ids: Vec<i64>,
    exclude_categories: Vec<String>,
    path: String,
    state: State<AppState>,
) -> Result<()> {
    use std::io::Write;
    let rows = organizer::selected(
        &db::open(&state.database)?,
        &plan_id,
        &exclude_ids,
        &exclude_categories,
    )?;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "source,destination,category,bytes").map_err(|e| e.to_string())?;
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    for (row, _) in rows {
        writeln!(
            file,
            "{},{},{},{}",
            quote(&row.source),
            quote(&row.destination),
            quote(&row.category),
            row.size
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
fn search(query: String, state: State<AppState>) -> Result<Vec<IndexedFile>> {
    db::search(&db::open(&state.database)?, &query)
}
#[tauri::command]
fn data_folder(state: State<AppState>) -> String {
    state
        .database
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn auto_scheduler(database: PathBuf, control: Arc<Control>) {
    thread::spawn(move || {
        let mut last = HashMap::<String, Instant>::new();
        loop {
            thread::sleep(Duration::from_secs(30));
            if control.busy.load(Ordering::Acquire)
                || control.progress.lock().unwrap().stage == "review"
            {
                continue;
            }
            let Ok(connection) = db::open(&database) else {
                continue;
            };
            let Ok(settings) = db::settings(&connection) else {
                continue;
            };
            for watch in settings.watches.into_iter().filter(|w| w.enabled) {
                if last.get(&watch.folder).is_some_and(|time| {
                    time.elapsed() < Duration::from_secs(watch.interval_minutes.saturating_mul(60))
                }) {
                    continue;
                }
                let path = database.clone();
                let folder = watch.folder.clone();
                if control.launch("scanning",move|control|{let mut connection=db::open(&path)?;let summary=organizer::scan(&mut connection,&PathBuf::from(watch.folder),watch.options,&control,Some(watch.enabled_at))?;
                if summary.files>100{control.update(|p|p.message="Auto-organize found more than 100 files. Review and confirm to continue.".into());}
                else if summary.files>0 && control.checkpoint(){control.update(|p|p.stage="applying".into());organizer::apply(&mut connection,&summary.plan_id,&[],&[],false,&control)?;}
                else if control.checkpoint(){control.update(|p|p.stage="idle".into());}Ok(())}).is_ok(){last.insert(folder,Instant::now());}
                break;
            }
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let directory = app.path().app_data_dir()?;
            fs::create_dir_all(&directory)?;
            let database = directory.join("organizer.sqlite");
            let mut connection = db::open(&database).map_err(std::io::Error::other)?;
            organizer::recover(&mut connection).map_err(std::io::Error::other)?;
            let control = Arc::new(Control::default());
            auto_scheduler(database.clone(), control.clone());
            app.manage(AppState { database, control });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            folders,
            scan,
            progress,
            pause,
            cancel,
            reset_progress,
            preview,
            apply,
            undo,
            history,
            settings,
            save_settings,
            export_report,
            search,
            data_folder
        ])
        .run(tauri::generate_context!())
        .expect("Could not launch WhereDidISave");
}
