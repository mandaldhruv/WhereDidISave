use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub extension: String,
    pub contains: String,
    pub destination: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub mode: String,
    pub recursive: bool,
    pub minimum_age_minutes: u64,
    pub naming: String,
    pub ignore: Vec<String>,
    pub rules: Vec<Rule>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            mode: "type".into(),
            recursive: false,
            minimum_age_minutes: 5,
            naming: "original".into(),
            ignore: vec![],
            rules: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    pub folder: String,
    pub options: Options,
    pub enabled: bool,
    pub interval_minutes: u64,
    #[serde(default)]
    pub enabled_at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub defaults: Options,
    pub presets: Vec<Preset>,
    pub watches: Vec<Watch>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Planned {
    pub id: i64,
    pub source: String,
    pub destination: String,
    pub category: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub plan_id: String,
    pub folder: String,
    pub files: u64,
    pub bytes: u64,
    pub categories: BTreeMap<String, CategoryCount>,
    pub skipped: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: String,
    pub done: u64,
    pub total: u64,
    pub paused: bool,
    pub message: String,
    pub summary: Option<Summary>,
    pub run_id: Option<String>,
    pub moved: u64,
    pub bytes: u64,
    pub folders: u64,
    pub skipped: u64,
    pub error: Option<String>,
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            stage: "idle".into(),
            done: 0,
            total: 0,
            paused: false,
            message: String::new(),
            summary: None,
            run_id: None,
            moved: 0,
            bytes: 0,
            folders: 0,
            skipped: 0,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub id: String,
    pub folder: String,
    pub created: String,
    pub status: String,
    pub moved: u64,
    pub reverted: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub source: String,
    pub category: String,
    pub source_url: Option<String>,
}
