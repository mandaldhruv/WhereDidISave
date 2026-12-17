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
    let hint = path.parent().and_then(|parent| {
        parent.components().rev().find_map(|component| {
            let folder = component.as_os_str().to_string_lossy().to_lowercase();
            match folder.as_str() {
                "whatsapp" | "whatsapp desktop" | "whatsapp documents" | "whatsapp images"
                | "whatsapp video" => Some("WhatsApp"),
                "telegram" | "telegram desktop" => Some("Telegram"),
                "airdrop" => Some("AirDrop"),
                "screenshots" => Some("Screenshots"),
                "outlook" | "mail attachments" => Some("Email"),
                "chrome" | "google chrome" => Some("Chrome"),
                "slack" => Some("Slack"),
                "discord" => Some("Discord"),
                "teams" | "microsoft teams" => Some("Teams"),
                _ => None,
            }
        })
    });
    let screenshot = path.file_name().is_some_and(|name| {
        let name = name.to_string_lossy().to_lowercase();
        (name.starts_with("screenshot ")
            || name.starts_with("screen shot ")
            || name.starts_with("screenshot_"))
            && file_type(path) == "Images"
    });
    let hint = hint.or(screenshot.then_some("Screenshots"));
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
                return (
                    hint.unwrap_or("Web download").into(),
                    Some(url.trim().into()),
                );
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        if let Ok(native) = CString::new(path.as_os_str().as_bytes()) {
            let mut buffer = [0u8; 4096];
            let len = unsafe {
                libc::getxattr(
                    native.as_ptr(),
                    c"com.apple.quarantine".as_ptr(),
                    buffer.as_mut_ptr().cast(),
                    buffer.len(),
                    0,
                    0,
                )
            };
            if len > 0 && len as usize <= buffer.len() {
                let record = String::from_utf8_lossy(&buffer[..len as usize]);
                if let Some(app) = record
                    .split(';')
                    .nth(2)
                    .filter(|app| !app.trim().is_empty())
                {
                    let source = match app.trim().to_lowercase().as_str() {
                        "google chrome" => "Chrome",
                        "microsoft outlook" | "mail" | "apple mail" => "Email",
                        "telegram desktop" => "Telegram",
                        _ => app.trim(),
                    };
                    return (source.into(), None);
                }
            }
        }
    }
    (hint.unwrap_or("Unknown source").into(), None)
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
