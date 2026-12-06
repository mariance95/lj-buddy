use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use zip::write::SimpleFileOptions;

use crate::effects::{CustomForm, Effect};
use crate::output::Output;
use crate::playback::{Cue, Sequence};
use crate::screens::{FaderScreen, Grid, Page};
use crate::show::{Drawing, Fixture, Group, HistoryEntry, Pool, PoolGroup, StageView};

pub const EXTENSION: &str = "buddy";
pub const SHOW: &str = "show";
pub const LAST_SAVE: &str = "backup";
const AUTOSAVE: &str = "autosave";
pub const HEAVY_BACKUPS: u32 = 10;
pub const MAX_BACKUPS: u32 = 100;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct BackupSettings {
    pub minutes: u32,
    pub limit: u32,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self { minutes: 15, limit: 10 }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Common {
    pub name: String,
    pub grid: Grid,
    pub page: u16,
    pub pages: BTreeMap<u16, Page>,
    pub fader_screens: Vec<FaderScreen>,
    pub views: BTreeMap<u16, StageView>,
    pub backups: BackupSettings,
    #[serde(default)]
    pub styles: BTreeMap<String, Drawing>,
    #[serde(default)]
    pub pool_colours: BTreeMap<String, [u8; 3]>,
    #[serde(default)]
    pub devices: crate::screens::DeviceGrids,
    #[serde(default)]
    pub actions: BTreeMap<u16, crate::show::ActionMacro>,
    #[serde(default)]
    pub displays: Vec<crate::screens::Display>,
    #[serde(default)]
    pub stages: BTreeMap<u16, crate::show::StageLayout>,
    #[serde(default)]
    pub active_stage: Option<u16>,
    #[serde(default = "crate::show::default_icons")]
    pub icons: BTreeMap<u16, crate::show::Icon>,
    #[serde(default)]
    pub icon_links: BTreeMap<String, u16>,
    #[serde(default = "crate::show::default_masters")]
    pub masters: Vec<crate::show::MasterSpeed>,
    #[serde(default)]
    pub group_levels: BTreeMap<u32, f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FixtureList {
    pub groups: Vec<Group>,
    pub fixtures: Vec<Fixture>,
    #[serde(default)]
    pub pool_groups: BTreeMap<u32, PoolGroup>,
    #[serde(default)]
    pub types: Vec<crate::library::FixtureType>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EffectList {
    pub effects: Vec<Effect>,
    pub forms: Vec<CustomForm>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct SequenceInfo {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub common: Common,
    pub connection: Output,
    pub fixtures: FixtureList,
    pub sequences: Vec<SequenceInfo>,
    pub cues: BTreeMap<u32, Vec<Cue>>,
    pub presets: Vec<Pool>,
    pub effects: EffectList,
    pub history: Vec<HistoryEntry>,
}

pub type Parts = BTreeMap<String, Vec<u8>>;

fn json<T: Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec_pretty(value).expect("show data is always serializable")
}

fn part<T: DeserializeOwned>(parts: &Parts, name: &str) -> Result<T, String> {
    let bytes = parts.get(name).ok_or_else(|| format!("{name}.json is missing"))?;
    serde_json::from_slice(bytes).map_err(|e| format!("{name}.json: {e}"))
}

impl Document {
    pub fn split_sequences(sequences: &BTreeMap<u32, Sequence>) -> (Vec<SequenceInfo>, BTreeMap<u32, Vec<Cue>>) {
        let info = sequences.values().map(|s| SequenceInfo { id: s.id, name: s.name.clone() }).collect();
        let cues = sequences.values().map(|s| (s.id, s.cues.clone())).collect();
        (info, cues)
    }

    pub fn join_sequences(&self) -> BTreeMap<u32, Sequence> {
        self.sequences.iter().map(|s| (s.id, Sequence { id: s.id, name: s.name.clone(), cues: self.cues.get(&s.id).cloned().unwrap_or_default() })).collect()
    }

    pub fn to_parts(&self) -> Parts {
        let mut parts = Parts::new();
        parts.insert("common".into(), json(&self.common));
        parts.insert("connection".into(), json(&self.connection));
        parts.insert("fixtures".into(), json(&self.fixtures));
        parts.insert("sequences".into(), json(&self.sequences));
        parts.insert("cues".into(), json(&self.cues));
        parts.insert("presets".into(), json(&self.presets));
        parts.insert("effects".into(), json(&self.effects));
        parts.insert("history".into(), json(&self.history));
        parts
    }

    pub fn from_parts(parts: &Parts) -> Result<Self, String> {
        Ok(Self {
            common: part(parts, "common")?,
            connection: part(parts, "connection")?,
            fixtures: part(parts, "fixtures")?,
            sequences: part(parts, "sequences").unwrap_or_default(),
            cues: part(parts, "cues").unwrap_or_default(),
            presets: part(parts, "presets")?,
            effects: part(parts, "effects").unwrap_or_default(),
            history: part(parts, "history").unwrap_or_default(),
        })
    }
}

/// How far a save has gone, in thousandths: reading the old file is the first tenth.
pub type Progress = std::sync::Arc<std::sync::atomic::AtomicU32>;

fn report(progress: Option<&Progress>, value: u32) {
    if let Some(progress) = progress {
        progress.store(value.min(1000), std::sync::atomic::Ordering::Relaxed);
    }
}

fn read_entries(path: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut entries = BTreeMap::new();
    if !path.exists() {
        return Ok(entries);
    }
    let mut archive = zip::ZipArchive::new(File::open(path)?).map_err(io::Error::other)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(io::Error::other)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(io::Error::other)?.into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        entries.insert(name, bytes);
    }
    Ok(entries)
}

fn write_entries_with(path: &Path, entries: &BTreeMap<String, Vec<u8>>, progress: Option<&Progress>) -> io::Result<()> {
    let total = entries.values().map(|b| b.len() as u64 + 1).sum::<u64>().max(1);
    let mut written = 0u64;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("saving");
    {
        let mut writer = zip::ZipWriter::new(File::create(&temporary)?);
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in entries {
            writer.start_file(name.as_str(), options).map_err(io::Error::other)?;
            writer.write_all(bytes)?;
            written += bytes.len() as u64 + 1;
            report(progress, 100 + (880 * written / total) as u32);
        }
        writer.finish().map_err(io::Error::other)?;
    }
    std::fs::rename(&temporary, path)?;
    report(progress, 1000);
    Ok(())
}

fn put(entries: &mut BTreeMap<String, Vec<u8>>, folder: &str, parts: &Parts) {
    for (name, bytes) in parts {
        entries.insert(format!("{folder}/{name}.json"), bytes.clone());
    }
}

fn take(entries: &BTreeMap<String, Vec<u8>>, folder: &str) -> Parts {
    let prefix = format!("{folder}/");
    entries
        .iter()
        .filter_map(|(name, bytes)| {
            let rest = name.strip_prefix(&prefix)?;
            (!rest.contains('/')).then(|| (rest.trim_end_matches(".json").to_string(), bytes.clone()))
        })
        .collect()
}

#[cfg(test)]
pub fn save(path: &Path, document: &Document) -> io::Result<()> {
    save_parts(path, &document.common.name, &document.to_parts(), None)
}

/// Saves already serialized parts, so it can run away from the screen and report how far it got.
pub fn save_parts(path: &Path, name: &str, parts: &Parts, progress: Option<&Progress>) -> io::Result<()> {
    report(progress, 0);
    let mut entries = read_entries(path)?;
    report(progress, 100);
    let previous = take(&entries, SHOW);
    entries.retain(|name, _| !name.starts_with("show/") && !name.starts_with("backup/"));
    if !previous.is_empty() {
        put(&mut entries, LAST_SAVE, &previous);
    }
    put(&mut entries, SHOW, parts);
    entries.insert("manifest.json".into(), json(&serde_json::json!({ "app": "LJ Buddy", "format": 1, "name": name })));
    write_entries_with(path, &entries, progress)
}

#[cfg(test)]
pub fn add_backup(path: &Path, document: &Document, label: &str, limit: u32) -> io::Result<()> {
    add_backup_parts(path, &document.to_parts(), label, limit, None)
}

pub fn add_backup_parts(path: &Path, parts: &Parts, label: &str, limit: u32, progress: Option<&Progress>) -> io::Result<()> {
    report(progress, 0);
    let mut entries = read_entries(path)?;
    report(progress, 100);
    put(&mut entries, &format!("{AUTOSAVE}/{label}"), parts);
    let mut labels = backup_labels(&entries);
    while labels.len() > limit.max(1) as usize {
        let oldest = labels.remove(0);
        let prefix = format!("{AUTOSAVE}/{oldest}/");
        entries.retain(|name, _| !name.starts_with(&prefix));
    }
    write_entries_with(path, &entries, progress)
}

fn backup_labels(entries: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut labels: Vec<String> =
        entries.keys().filter_map(|name| name.strip_prefix("autosave/")).filter_map(|rest| rest.split_once('/')).map(|(label, _)| label.to_string()).collect();
    labels.dedup();
    labels
}

pub fn backups(path: &Path) -> io::Result<Vec<String>> {
    let entries = read_entries(path)?;
    let mut list: Vec<String> = backup_labels(&entries).into_iter().rev().map(|l| format!("{AUTOSAVE}/{l}")).collect();
    if entries.keys().any(|n| n.starts_with("backup/")) {
        list.insert(0, LAST_SAVE.into());
    }
    Ok(list)
}

pub fn load(path: &Path, folder: &str) -> Result<Document, String> {
    let entries = read_entries(path).map_err(|e| e.to_string())?;
    let parts = take(&entries, folder);
    if parts.is_empty() {
        return Err(format!("{} has no {folder}", path.display()));
    }
    Document::from_parts(&parts)
}

pub fn shows_folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Documents").join("LJ Buddy").join("Shows")
}

pub fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARTS: [&str; 8] = ["common", "connection", "fixtures", "sequences", "cues", "presets", "effects", "history"];

    fn document(name: &str) -> Document {
        Document { common: Common { name: name.into(), ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn saving_keeps_the_previous_save_as_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Gig.buddy");
        save(&path, &document("First")).unwrap();
        assert_eq!(backups(&path).unwrap(), Vec::<String>::new());
        save(&path, &document("Second")).unwrap();
        save(&path, &document("Third")).unwrap();
        assert_eq!(load(&path, SHOW).unwrap().common.name, "Third");
        assert_eq!(load(&path, LAST_SAVE).unwrap().common.name, "Second");

        let names: Vec<String> = read_entries(&path).unwrap().into_keys().collect();
        for part in PARTS {
            assert!(names.contains(&format!("show/{part}.json")), "{part}");
        }
        assert!(names.contains(&"manifest.json".to_string()));
    }

    #[test]
    fn automatic_backups_keep_the_newest_up_to_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Gig.buddy");
        save(&path, &document("Show")).unwrap();
        for minute in 0..5 {
            add_backup(&path, &document(&format!("Backup {minute}")), &format!("2026-12-01 10-0{minute}-00"), 3).unwrap();
        }
        let list = backups(&path).unwrap();
        assert_eq!(list, vec!["autosave/2026-12-01 10-04-00", "autosave/2026-12-01 10-03-00", "autosave/2026-12-01 10-02-00"]);
        assert_eq!(load(&path, &list[2]).unwrap().common.name, "Backup 2");
        save(&path, &document("Show 2")).unwrap();
        assert_eq!(backups(&path).unwrap().len(), 4, "saving keeps the automatic backups");
        assert!(load(&path, "autosave/nothing").is_err());
    }
}
