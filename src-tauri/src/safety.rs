use crate::model::Options;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

pub const PROJECT_MARKERS: &[&str] = &[
    ".git",
    "package.json",
    "pom.xml",
    "Cargo.toml",
    "pyproject.toml",
    "go.mod",
    "composer.json",
    "Gemfile",
    "build.gradle",
    "settings.gradle",
    "CMakeLists.txt",
    "Makefile",
    "requirements.txt",
    ".hg",
    ".svn",
    "mix.exs",
    "pubspec.yaml",
    "deno.json",
    "deno.jsonc",
    "Podfile",
    "Package.swift",
];
const PROTECTED: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "appdata",
    "system volume information",
    "$recycle.bin",
    "library",
    "applications",
    "system",
    "private",
    "dev",
    "proc",
    "sys",
    "usr",
    "bin",
    "sbin",
    "etc",
    "node_modules",
    ".git",
    ".svn",
    ".hg",
    "windowsapps",
    "system32",
    "recovery",
    "cores",
    "boot",
    "windows.old",
    "venv",
    ".venv",
];

pub fn project(path: &Path) -> bool {
    if PROJECT_MARKERS.iter().any(|name| path.join(name).exists()) {
        return true;
    }
    fs::read_dir(path)
        .map(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                [".sln", ".csproj", ".xcodeproj", ".xcworkspace", ".vcxproj"]
                    .iter()
                    .any(|ext| name.ends_with(ext))
            })
        })
        .unwrap_or(true)
}

pub fn protected(path: &Path) -> bool {
    path.components().any(|part| match part {
        Component::Normal(name) => {
            let name = name.to_string_lossy().to_lowercase();
            PROTECTED.contains(&name.as_str())
                || [".app", ".framework", ".bundle", ".kext"]
                    .iter()
                    .any(|extension| name.ends_with(extension))
        }
        _ => false,
    })
}

pub fn hidden(path: &Path, meta: &fs::Metadata) -> bool {
    if path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'))
    {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & (0x2 | 0x4 | 0x400) != 0 {
            return true;
        }
    }
    let _ = meta;
    false
}

pub fn root(path: &Path) -> Result<PathBuf, String> {
    let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    if !path.is_dir() || path.parent().is_none() || protected(&path) {
        return Err("Choose a regular folder outside system and application directories.".into());
    }
    if path.ancestors().any(|p| {
        p.parent().is_some()
            && fs::symlink_metadata(p)
                .map(|m| hidden(p, &m))
                .unwrap_or(true)
    }) {
        return Err("The folder or one of its parents is hidden or inaccessible.".into());
    }
    let home = dirs::home_dir().and_then(|directory| fs::canonicalize(directory).ok());
    if let Some(directory) = project_ancestor(&path, home.as_deref()) {
        return Err(format!(
            "Project folder detected: {}. Choose a folder outside that project.",
            directory.display()
        ));
    }
    Ok(path)
}

pub(crate) fn project_ancestor<'a>(path: &'a Path, home: Option<&Path>) -> Option<&'a Path> {
    // A manifest directly in a user's home directory must not classify all
    // personal folders as part of a project. The selected folder and any
    // project directories nested inside the home are still protected.
    path.ancestors()
        .take_while(|ancestor| {
            ancestor.parent().is_some() && (Some(*ancestor) != home || *ancestor == path)
        })
        .find(|ancestor| project(ancestor))
}

pub fn relative_destination(value: &str) -> Result<PathBuf, String> {
    let normalized = value.replace('\\', "/");
    let mut path = PathBuf::new();
    for part in normalized.split('/') {
        let lower = part.to_lowercase();
        let stem = lower.split('.').next().unwrap_or("");
        let reserved = [
            "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7",
            "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
        ];
        if part.is_empty()
            || part.starts_with('.')
            || part.ends_with(['.', ' '])
            || part
                .chars()
                .any(|c| c.is_control() || "<>:\"|?*".contains(c))
            || reserved.contains(&stem)
            || PROTECTED.contains(&lower.as_str())
        {
            return Err(format!("Invalid destination folder: {value}"));
        }
        path.push(part);
    }
    Ok(path)
}

pub fn ignored(path: &Path, options: &Options) -> bool {
    let text = path.to_string_lossy().to_lowercase();
    options
        .ignore
        .iter()
        .any(|item| !item.trim().is_empty() && text.contains(&item.trim().to_lowercase()))
}

pub fn skip_file(
    path: &Path,
    meta: &fs::Metadata,
    options: &Options,
    opened: &HashSet<PathBuf>,
) -> Option<&'static str> {
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Some("Links or special files");
    }
    if hidden(path, meta) {
        return Some("Hidden or system files");
    }
    if ignored(path, options) {
        return Some("Ignore list");
    }
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if ["lnk", "url", "webloc", "alias", "desktop"].contains(&extension.as_str()) {
        return Some("Shortcuts");
    }
    if [
        "crdownload",
        "part",
        "tmp",
        "download",
        "partial",
        "opdownload",
        "filepart",
    ]
    .contains(&extension.as_str())
    {
        return Some("Incomplete downloads");
    }
    if meta
        .modified()
        .ok()
        .and_then(|time| SystemTime::now().duration_since(time).ok())
        .is_none_or(|age| {
            age < Duration::from_secs(options.minimum_age_minutes.max(3).saturating_mul(60))
        })
    {
        return Some("Recently modified");
    }
    if opened.contains(path) || !unlocked(path) {
        return Some("Open or inaccessible files");
    }
    None
}

#[cfg(target_os = "windows")]
pub fn unlocked(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .is_ok()
}
#[cfg(unix)]
pub fn unlocked(path: &Path) -> bool {
    use std::os::fd::AsRawFd;
    fs::File::open(path)
        .map(|file| unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 })
        .unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub fn open_files() -> Result<HashSet<PathBuf>, String> {
    let output = std::process::Command::new("/usr/sbin/lsof")
        .args(["-n", "-P", "-Fn"])
        .output()
        .map_err(|e| e.to_string())?;
    if output.stdout.is_empty() {
        return Err("Could not inspect open files.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix('n'))
        .filter(|path| path.starts_with('/'))
        .map(PathBuf::from)
        .collect())
}
#[cfg(not(target_os = "macos"))]
pub fn open_files() -> Result<HashSet<PathBuf>, String> {
    Ok(HashSet::new())
}

pub fn safe_parent(root: &Path, parent: &Path, create: bool) -> Result<(), String> {
    safe_parent_cached(root, parent, create, &mut HashMap::new())
}

pub fn safe_parent_cached(
    root: &Path,
    parent: &Path,
    create: bool,
    cache: &mut HashMap<PathBuf, (Instant, bool)>,
) -> Result<(), String> {
    let relative = parent
        .strip_prefix(root)
        .map_err(|_| "Destination is outside the selected folder")?;
    let mut current = root.to_owned();
    for segment in relative.components() {
        if !matches!(segment, Component::Normal(_)) {
            return Err("Unsafe destination".into());
        }
        current.push(segment);
        match fs::symlink_metadata(&current) {
            Ok(meta)
                if meta.is_dir()
                    && !meta.file_type().is_symlink()
                    && !hidden(&current, &meta)
                    && !protected(&current) =>
            {
                if PROJECT_MARKERS
                    .iter()
                    .any(|marker| current.join(marker).exists())
                {
                    return Err(format!("Project folder: {}", current.display()));
                }
                let entry = cache
                    .entry(current.clone())
                    .or_insert_with(|| (Instant::now(), project(&current)));
                if entry.0.elapsed() >= Duration::from_secs(2) {
                    *entry = (Instant::now(), project(&current));
                }
                if entry.1 {
                    return Err(format!("Project folder: {}", current.display()));
                }
            }
            Ok(_) => return Err(format!("Protected folder: {}", current.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
                fs::create_dir(&current).map_err(|e| e.to_string())?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

pub fn conflict_path(path: &Path, reserved: &HashSet<String>) -> Result<PathBuf, String> {
    let key = |p: &Path| p.to_string_lossy().to_lowercase();
    let available = |p: &Path| {
        fs::symlink_metadata(p).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            && !reserved.contains(&key(p))
    };
    if available(path) {
        return Ok(path.to_owned());
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    for n in 1..=10_000 {
        let candidate = path.with_file_name(format!("{stem} ({n}){extension}"));
        if available(&candidate) {
            return Ok(candidate);
        }
    }
    Err("No available filename found in the destination.".into())
}

#[cfg(windows)]
pub fn move_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    if unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(unix)]
pub fn move_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    #[cfg(target_os = "macos")]
    let result = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
