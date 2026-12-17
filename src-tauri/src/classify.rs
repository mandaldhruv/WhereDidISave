use crate::{model::Options, safety::relative_destination};
use chrono::{DateTime, Local};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub fn file_type(path: &Path) -> &'static str {
    match path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
        .as_str()
    {
        "pdf" => "PDFs",
        "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "pages" => "Documents",
        "ppt" | "pptx" | "key" | "odp" => "Presentations",
        "xls" | "xlsx" | "csv" | "numbers" | "ods" => "Spreadsheets",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "tiff" | "svg" | "raw" => {
            "Images"
        }
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" => "Videos",
        "mp3" | "wav" | "m4a" | "flac" | "aac" | "ogg" => "Audio",
        "zip" | "rar" | "7z" | "gz" | "tar" | "bz2" | "xz" => "Archives",
        "exe" | "msi" | "dmg" | "pkg" | "deb" | "appimage" => "Installers",
        "rs" | "js" | "ts" | "tsx" | "jsx" | "py" | "java" | "c" | "cpp" | "h" | "cs" | "html"
        | "css" | "json" | "sql" | "sh" | "swift" | "go" | "rb" | "php" | "xml" | "yaml"
        | "yml" => "Code",
        _ => "Others",
    }
}

pub fn source(path: &Path) -> (String, Option<String>) {
    let name = path.to_string_lossy().to_lowercase();
    for (needle, source) in [
        ("whatsapp", "WhatsApp"),
        ("telegram", "Telegram"),
        ("airdrop", "AirDrop"),
        ("screenshots", "Screenshots"),
        ("screenshot", "Screenshots"),
        ("outlook", "Email"),
        ("mail attachments", "Email"),
        ("chrome", "Chrome"),
        ("slack", "Slack"),
        ("discord", "Discord"),
        ("teams", "Teams"),
    ] {
        if name.contains(needle) {
            return (source.into(), None);
        }
    }
    #[cfg(windows)]
    {
        use std::ffi::OsString;
        let mut stream = OsString::from(path);
        stream.push(":Zone.Identifier");
        if let Ok(data) = fs::read_to_string(stream) {
            let url = data
                .lines()
                .find_map(|line| line.strip_prefix("ReferrerUrl="))
                .or_else(|| data.lines().find_map(|line| line.strip_prefix("HostUrl=")));
            if let Some(url) = url {
                return ("Web download".into(), Some(url.trim().into()));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(result) = std::process::Command::new("/usr/bin/xattr")
            .args(["-p", "com.apple.quarantine"])
            .arg(path)
            .output()
        {
            if result.status.success() {
                let record = String::from_utf8_lossy(&result.stdout);
                if let Some(app) = record
                    .split(';')
                    .nth(2)
                    .filter(|app| !app.trim().is_empty())
                {
                    return (app.trim().into(), None);
                }
            }
        }
    }
    ("Unknown source".into(), None)
}

pub fn category(path: &Path) -> String {
    use std::io::Read;
    let mut text = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if matches!(
        path.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "txt" | "md" | "csv"
    ) {
        let mut bytes = vec![];
        if let Ok(file) = fs::File::open(path) {
            let _ = file.take(64 * 1024).read_to_end(&mut bytes);
        }
        text.push_str(&String::from_utf8_lossy(&bytes).to_lowercase());
    }
    for (terms, label) in [
        (&["invoice", "tax invoice"][..], "Invoices"),
        (&["receipt", "payment receipt"][..], "Receipts"),
        (&["resume", "résumé", "curriculum vitae"][..], "Resumes"),
        (
            &["study material", "lecture", "syllabus", "assignment"][..],
            "Study material",
        ),
        (&["notes", "meeting minutes"][..], "Notes"),
    ] {
        if terms.iter().any(|term| text.contains(term)) {
            return label.into();
        }
    }
    String::new()
}

pub fn validate(options: &Options) -> Result<(), String> {
    if !["type", "date", "source", "smart"].contains(&options.mode.as_str()) {
        return Err("Invalid organization mode".into());
    }
    if !["original", "lowercase", "underscores"].contains(&options.naming.as_str()) {
        return Err("Invalid naming style".into());
    }
    for rule in &options.rules {
        if rule.extension.trim().is_empty() && rule.contains.trim().is_empty() {
            return Err("Each rule needs an extension or filename condition.".into());
        }
        relative_destination(&rule.destination)?;
    }
    Ok(())
}

pub fn destination(
    path: &Path,
    options: &Options,
    source: &str,
    category: &str,
    modified: SystemTime,
) -> Result<PathBuf, String> {
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    for rule in &options.rules {
        let ext = rule.extension.trim().trim_start_matches('.').to_lowercase();
        if (ext.is_empty() || ext == extension)
            && (rule.contains.trim().is_empty()
                || name.contains(&rule.contains.trim().to_lowercase()))
        {
            return relative_destination(&rule.destination);
        }
    }
    let kind = file_type(path);
    let folder = match options.mode.as_str() {
        "date" => {
            let date: DateTime<Local> = modified.into();
            format!("{kind}/{}", date.format("%Y/%B"))
        }
        "source" => {
            if relative_destination(source).is_ok() && !source.contains(['/', '\\']) {
                source.into()
            } else {
                "Unknown source".into()
            }
        }
        "smart" if !category.is_empty() && relative_destination(category).is_ok() => {
            category.into()
        }
        _ => kind.into(),
    };
    relative_destination(&folder)
}

pub fn filename(path: &Path, options: &Options) -> std::ffi::OsString {
    match options.naming.as_str() {
        "lowercase" => path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .into(),
        "underscores" => path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .replace(' ', "_")
            .into(),
        _ => path.file_name().unwrap_or_default().to_owned(),
    }
}
