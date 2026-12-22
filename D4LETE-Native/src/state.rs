use crate::bridge::AppEntry;
use crate::theme::ThemeMode;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SearchField {
    #[default]
    Any,
    Name,
    Publisher,
    Path,
    Registry,
}

impl SearchField {
    pub const ALL: [SearchField; 5] = [
        SearchField::Any,
        SearchField::Name,
        SearchField::Publisher,
        SearchField::Path,
        SearchField::Registry,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SearchField::Any => "Qualquer campo",
            SearchField::Name => "Nome",
            SearchField::Publisher => "Fabricante",
            SearchField::Path => "Caminho",
            SearchField::Registry => "Registro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SearchMode {
    #[default]
    Contains,
    Exact,
    Regex,
}

impl SearchMode {
    pub const ALL: [SearchMode; 3] = [SearchMode::Contains, SearchMode::Exact, SearchMode::Regex];

    pub fn label(self) -> &'static str {
        match self {
            SearchMode::Contains => "Contém",
            SearchMode::Exact => "Exato",
            SearchMode::Regex => "Regex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GroupBy {
    #[default]
    None,
    Source,
    Publisher,
    Certificate,
    InstallDate,
    Size,
}

impl GroupBy {
    pub const ALL: [GroupBy; 6] = [
        GroupBy::None,
        GroupBy::Source,
        GroupBy::Publisher,
        GroupBy::Certificate,
        GroupBy::InstallDate,
        GroupBy::Size,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroupBy::None => "Nenhum",
            GroupBy::Source => "Fonte",
            GroupBy::Publisher => "Fabricante",
            GroupBy::Certificate => "Certificado",
            GroupBy::InstallDate => "Data de instalação",
            GroupBy::Size => "Tamanho",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SortKey {
    #[default]
    Name,
    Publisher,
    Version,
    Size,
    InstallDate,
    Source,
    Certificate,
    Quiet,
    Boot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AppTag {
    Safe,
    Bloatware,
    Caution,
}

impl AppTag {
    pub const ALL: [AppTag; 3] = [AppTag::Safe, AppTag::Bloatware, AppTag::Caution];

    pub fn label(self) -> &'static str {
        match self {
            AppTag::Safe => "Seguro",
            AppTag::Bloatware => "Bloatware",
            AppTag::Caution => "Cuidado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TreemapScale {
    #[default]
    Balanced,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AppSourceKind {
    Registry,
    Msi,
    Store,
    Winget,
    Scoop,
    Chocolatey,
    Steam,
    Epic,
    Gog,
    Ea,
    Ubisoft,
    Xbox,
    Orphaned,
    Portable,
}

impl AppSourceKind {
    pub const DESKTOP_GROUP: [AppSourceKind; 6] = [
        AppSourceKind::Registry,
        AppSourceKind::Msi,
        AppSourceKind::Winget,
        AppSourceKind::Scoop,
        AppSourceKind::Chocolatey,
        AppSourceKind::Portable,
    ];

    pub const STORE_GAME_GROUP: [AppSourceKind; 7] = [
        AppSourceKind::Store,
        AppSourceKind::Steam,
        AppSourceKind::Epic,
        AppSourceKind::Gog,
        AppSourceKind::Ea,
        AppSourceKind::Ubisoft,
        AppSourceKind::Xbox,
    ];

    pub const ORPHAN_GROUP: [AppSourceKind; 1] = [AppSourceKind::Orphaned];

    pub fn label(self) -> &'static str {
        match self {
            AppSourceKind::Registry => "Registro",
            AppSourceKind::Msi => "MSI",
            AppSourceKind::Store => "Store",
            AppSourceKind::Winget => "Winget",
            AppSourceKind::Scoop => "Scoop",
            AppSourceKind::Chocolatey => "Chocolatey",
            AppSourceKind::Steam => "Steam",
            AppSourceKind::Epic => "Epic",
            AppSourceKind::Gog => "GOG",
            AppSourceKind::Ea => "EA App",
            AppSourceKind::Ubisoft => "Ubisoft",
            AppSourceKind::Xbox => "Xbox",
            AppSourceKind::Orphaned => "Órfão",
            AppSourceKind::Portable => "Portátil",
        }
    }

    pub fn is_game(self) -> bool {
        matches!(
            self,
            AppSourceKind::Steam
                | AppSourceKind::Epic
                | AppSourceKind::Gog
                | AppSourceKind::Ea
                | AppSourceKind::Ubisoft
                | AppSourceKind::Xbox
        )
    }

    /// 0: Registry, 1: MSI, 2: Store, 3: Games, 4: PkgManagers, 5: Orphaned, 6: Portable/Other
    pub fn treemap_tone(self) -> usize {
        match self {
            AppSourceKind::Registry => 0,
            AppSourceKind::Msi => 1,
            AppSourceKind::Store => 2,
            AppSourceKind::Steam
            | AppSourceKind::Epic
            | AppSourceKind::Gog
            | AppSourceKind::Ea
            | AppSourceKind::Ubisoft
            | AppSourceKind::Xbox => 3,
            AppSourceKind::Winget | AppSourceKind::Scoop | AppSourceKind::Chocolatey => 4,
            AppSourceKind::Orphaned => 5,
            AppSourceKind::Portable => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CertStatus {
    #[default]
    Unchecked,
    Signed(Option<String>),
    Unsigned,
}

impl CertStatus {
    pub fn sort_rank(&self) -> u8 {
        match self {
            CertStatus::Signed(_) => 0,
            CertStatus::Unchecked => 1,
            CertStatus::Unsigned => 2,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            CertStatus::Signed(_) => "Assinado",
            CertStatus::Unsigned => "Sem assinatura",
            CertStatus::Unchecked => "Não verificado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnVisibility {
    pub publisher: bool,
    pub version: bool,
    pub size: bool,
    pub install_date: bool,
    pub source: bool,
    pub certificate: bool,
    pub quiet: bool,
    pub boot: bool,
}

impl Default for ColumnVisibility {
    fn default() -> Self {
        Self {
            publisher: true,
            version: true,
            size: true,
            install_date: true,
            source: true,
            certificate: true,
            quiet: true,
            boot: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HoverSync {
    pub hovered_app_id: Option<String>,
    pub from_treemap: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SidebarFilters {
    pub query: String,
    pub field: SearchField,
    pub mode: SearchMode,
    pub invert: bool,
    pub hide_system: bool,
    pub show_store: bool,
    pub show_orphaned: bool,
    pub only_invalid: bool,
    pub only_unsigned: bool,
    pub only_protected: bool,
    pub only_quiet: bool,
    pub only_selected: bool,
    pub active_tags: BTreeSet<AppTag>,
    pub active_sources: BTreeSet<AppSourceKind>,
}

impl SidebarFilters {
    pub fn new(show_system_by_default: bool) -> Self {
        Self {
            hide_system: !show_system_by_default,
            show_store: true,
            show_orphaned: true,
            ..Default::default()
        }
    }

    pub fn has_active_narrowing(&self) -> bool {
        !self.query.trim().is_empty()
            || self.invert
            || self.only_invalid
            || self.only_unsigned
            || self.only_protected
            || self.only_quiet
            || self.only_selected
            || !self.active_tags.is_empty()
            || !self.active_sources.is_empty()
    }

    pub fn reset_narrowing(&mut self) {
        self.query.clear();
        self.invert = false;
        self.only_invalid = false;
        self.only_unsigned = false;
        self.only_protected = false;
        self.only_quiet = false;
        self.only_selected = false;
        self.active_tags.clear();
        self.active_sources.clear();
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppMeta {
    pub tags: BTreeSet<AppTag>,
    pub note: String,
    pub protected: bool,
    pub hidden: bool,
    pub quiet_override: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppMetaStore {
    pub entries: HashMap<String, AppMeta>,
}

impl AppMetaStore {
    fn path() -> PathBuf {
        d4lete_data_dir().join("app_meta.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = atomic_write(&p, json.as_bytes());
        }
    }

    pub fn get(&self, id: &str) -> Option<&AppMeta> {
        self.entries.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> &mut AppMeta {
        self.entries.entry(id.to_owned()).or_default()
    }

    pub fn is_protected(&self, id: &str) -> bool {
        self.entries.get(id).is_some_and(|m| m.protected)
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.entries.get(id).is_some_and(|m| m.hidden)
    }

    pub fn has_tag(&self, id: &str, tag: AppTag) -> bool {
        self.entries.get(id).is_some_and(|m| m.tags.contains(&tag))
    }

    pub fn hidden_count(&self) -> usize {
        self.entries.values().filter(|m| m.hidden).count()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    pub timestamp: String,
    pub app_name: String,
    pub publisher: String,
    pub source: String,
    pub size_bytes: i64,
    pub mode: String,
    pub success: bool,
    pub junk_deleted: i32,
}

impl Default for HistoryEntry {
    fn default() -> Self {
        Self {
            timestamp: String::new(),
            app_name: String::new(),
            publisher: String::new(),
            source: String::new(),
            size_bytes: 0,
            mode: "Normal".to_string(),
            success: true,
            junk_deleted: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UninstallHistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl UninstallHistoryStore {
    fn path() -> PathBuf {
        d4lete_data_dir().join("history.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = atomic_write(&p, json.as_bytes());
        }
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.entries.insert(0, entry);
        if self.entries.len() > 500 {
            self.entries.truncate(500);
        }
        self.save();
    }

    pub fn total_reclaimed_bytes(&self) -> i64 {
        self.entries
            .iter()
            .filter(|e| e.success)
            .map(|e| e.size_bytes.max(0))
            .sum()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }
}

pub const RBUL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetApp {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub publisher: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RbulPreset {
    pub version: u32,
    pub name: String,
    #[serde(default)]
    pub created_at: String,
    pub apps: Vec<PresetApp>,
}

impl RbulPreset {
    pub fn from_selection(name: impl Into<String>, apps: &[AppEntry], selected: &HashSet<String>) -> Self {
        let list = apps
            .iter()
            .filter(|a| selected.contains(&a.id))
            .map(|a| PresetApp {
                id: a.id.clone(),
                display_name: a.display_name.clone(),
                publisher: a.publisher.clone(),
            })
            .collect();
        Self {
            version: RBUL_VERSION,
            name: name.into(),
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            apps: list,
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        atomic_write(path, json.as_bytes()).map_err(|e| e.to_string())
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let preset: Self = serde_json::from_str(&txt).map_err(|e| format!("Preset inválido: {}", e))?;
        if preset.version != RBUL_VERSION {
            return Err(format!("Versão de preset não suportada: {}", preset.version));
        }
        Ok(preset)
    }

    /// Matches preset items against currently discovered apps (exact ID first, then case-insensitive name).
    pub fn resolve_ids(&self, apps: &[AppEntry]) -> (Vec<String>, usize) {
        let mut matched = Vec::new();
        let mut missing = 0usize;
        for p in &self.apps {
            if let Some(a) = apps.iter().find(|a| a.id == p.id) {
                if !matched.contains(&a.id) {
                    matched.push(a.id.clone());
                }
            } else if let Some(a) = apps
                .iter()
                .find(|a| a.display_name.eq_ignore_ascii_case(&p.display_name))
            {
                if !matched.contains(&a.id) {
                    matched.push(a.id.clone());
                }
            } else {
                missing += 1;
            }
        }
        (matched, missing)
    }
}

pub fn d4lete_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("D4LETE");
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    if let Err(_) = std::fs::rename(&tmp, path) {
        // Windows rename can fail if destination exists in rare races
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp, path)?;
    }
    Ok(())
}

/// Compile search query once per filter pass. Returns `(Option<Regex>, invalid_regex)`.
pub fn compile_search(query: &str, mode: SearchMode) -> (Option<Regex>, bool) {
    let q = query.trim();
    if q.is_empty() || mode != SearchMode::Regex {
        return (None, false);
    }
    match Regex::new(&format!("(?i){}", q)) {
        Ok(r) => (Some(r), false),
        Err(_) => (None, true),
    }
}

pub fn matches_search(
    app: &AppEntry,
    query: &str,
    field: SearchField,
    mode: SearchMode,
    invert: bool,
    compiled_regex: Option<&Regex>,
) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let q_low = q.to_lowercase();

    let field_match = |hay: &str| -> bool {
        if hay.is_empty() {
            return false;
        }
        match mode {
            SearchMode::Contains => hay.to_lowercase().contains(&q_low),
            SearchMode::Exact => hay.trim().to_lowercase() == q_low,
            SearchMode::Regex => compiled_regex.is_some_and(|r| r.is_match(hay)),
        }
    };

    let matched = match field {
        SearchField::Name => field_match(&app.display_name),
        SearchField::Publisher => field_match(&app.publisher),
        SearchField::Path => field_match(&app.install_location) || field_match(&app.uninstaller_location),
        SearchField::Registry => field_match(&app.registry_path),
        SearchField::Any => {
            field_match(&app.display_name)
                || field_match(&app.publisher)
                || field_match(&app.install_location)
                || field_match(&app.registry_path)
                || field_match(&app.version)
        }
    };

    if invert { !matched } else { matched }
}

#[derive(Debug, Clone)]
pub enum FlatRow {
    GroupHeader {
        key: String,
        label: String,
        count: usize,
        total_bytes: i64,
        collapsed: bool,
    },
    App(usize),
}

pub fn size_bucket(bytes: i64) -> (&'static str, u8) {
    const MB: i64 = 1024 * 1024;
    const GB: i64 = 1024 * MB;
    if bytes <= 0 {
        ("Tamanho desconhecido", 5)
    } else if bytes < 50 * MB {
        ("Pequeno (< 50 MB)", 4)
    } else if bytes < 500 * MB {
        ("Médio (50–500 MB)", 3)
    } else if bytes < 2 * GB {
        ("Grande (500 MB – 2 GB)", 2)
    } else if bytes < 10 * GB {
        ("Muito grande (2–10 GB)", 1)
    } else {
        ("Enorme (> 10 GB)", 0)
    }
}

pub fn build_flat_rows(
    apps: &[AppEntry],
    filtered_indices: &[usize],
    sources: &HashMap<String, AppSourceKind>,
    certs: &HashMap<String, CertStatus>,
    sizes: &HashMap<String, i64>,
    group_by: GroupBy,
    collapsed_groups: &BTreeSet<String>,
) -> Vec<FlatRow> {
    if group_by == GroupBy::None {
        return filtered_indices.iter().copied().map(FlatRow::App).collect();
    }

    let mut groups: BTreeMap<(u8, String), (String, Vec<usize>, i64)> = BTreeMap::new();
    for &idx in filtered_indices {
        let app = &apps[idx];
        let eff_size = effective_size(app, sizes);
        let (order, key, label) = match group_by {
            GroupBy::None => unreachable!(),
            GroupBy::Source => {
                let s = sources.get(&app.id).copied().unwrap_or(AppSourceKind::Registry);
                (s.treemap_tone() as u8, format!("src:{}", s.label()), s.label().to_string())
            }
            GroupBy::Publisher => {
                let p = if app.publisher.trim().is_empty() {
                    "Sem fabricante".to_string()
                } else {
                    app.publisher.trim().to_string()
                };
                (if p == "Sem fabricante" { 1 } else { 0 }, format!("pub:{}", p.to_lowercase()), p)
            }
            GroupBy::Certificate => {
                let c = certs.get(&app.id).unwrap_or(&CertStatus::Unchecked);
                (c.sort_rank(), format!("cert:{}", c.label()), c.label().to_string())
            }
            GroupBy::InstallDate => {
                let ym = app
                    .install_date
                    .as_deref()
                    .and_then(|d| if d.len() >= 7 { Some(&d[..7]) } else { None })
                    .unwrap_or("Data desconhecida");
                let rev_order = if ym == "Data desconhecida" { 1 } else { 0 };
                (rev_order, format!("date:{}", ym), ym.to_string())
            }
            GroupBy::Size => {
                let (lbl, rank) = size_bucket(eff_size);
                (rank, format!("size:{}", lbl), lbl.to_string())
            }
        };
        let entry = groups
            .entry((order, key))
            .or_insert_with(|| (label, Vec::new(), 0));
        entry.1.push(idx);
        entry.2 = entry.2.saturating_add(eff_size.max(0));
    }

    let mut out = Vec::with_capacity(filtered_indices.len() + groups.len());
    for ((_, key), (label, indices, total_bytes)) in groups {
        let collapsed = collapsed_groups.contains(&key);
        let count = indices.len();
        out.push(FlatRow::GroupHeader {
            key,
            label,
            count,
            total_bytes,
            collapsed,
        });
        if !collapsed {
            for idx in indices {
                out.push(FlatRow::App(idx));
            }
        }
    }
    out
}

pub fn effective_size(app: &AppEntry, extra_sizes: &HashMap<String, i64>) -> i64 {
    if app.estimated_size_bytes > 0 {
        app.estimated_size_bytes
    } else {
        extra_sizes.get(&app.id).copied().unwrap_or(0)
    }
}

pub fn normalize_path_key(path: &str) -> String {
    path.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

pub fn is_system_or_drive_root(path: &str) -> bool {
    let key = normalize_path_key(path);
    if key.is_empty() {
        return true;
    }
    let bytes = key.as_bytes();
    // Drive root like "c:" or "c:\"
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return true;
    }
    if bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        return true;
    }
    matches!(
        key.as_str(),
        r"c:\program files"
            | r"c:\program files (x86)"
            | r"c:\windows"
            | r"c:\windows\system32"
            | r"c:\windows\syswow64"
            | r"c:\programdata"
            | r"c:\program files\common files"
            | r"c:\program files (x86)\common files"
            | r"c:\users"
    )
}

/// Hard safety guard for Force Uninstall.
/// Unlike RBU (which blocks MSI/Store/Games unconditionally), D4LETE keeps Force Uninstall
/// available for broken/portable installs while strictly blocking protected apps, system
/// components, missing locations, and shared/OS root paths.
pub fn force_uninstall_eligible(app: &AppEntry, is_protected: bool) -> Result<(), &'static str> {
    if is_protected {
        return Err("App protegido. Remova a proteção no Inspector para forçar a remoção.");
    }
    if app.is_system_component {
        return Err("Componente do sistema Windows não permite remoção forçada.");
    }
    let loc = app.install_location.trim();
    if loc.is_empty() {
        return Err("Este app não possui pasta de instalação conhecida para análise forçada.");
    }
    if is_system_or_drive_root(loc) {
        return Err("Pasta protegida ou raiz do sistema bloqueada por segurança.");
    }
    Ok(())
}

/// Backwards-compatible config helper referencing ThemeMode.
#[allow(dead_code)]
pub fn default_theme_mode() -> ThemeMode {
    ThemeMode::Obsidian
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app(id: &str, name: &str, publisher: &str, loc: &str) -> AppEntry {
        AppEntry {
            id: id.to_string(),
            display_name: name.to_string(),
            publisher: publisher.to_string(),
            version: "1.0".to_string(),
            install_date: Some("2026-10-15".to_string()),
            estimated_size_bytes: 1024 * 1024 * 120,
            install_location: loc.to_string(),
            uninstaller_location: String::new(),
            uninstall_string: String::new(),
            quiet_uninstall_string: String::new(),
            modify_path: String::new(),
            modify_possible: false,
            quiet_possible: true,
            uninstall_possible: true,
            is_valid: true,
            has_msi_guid: false,
            msi_guid: String::new(),
            uninstaller_kind: "InnoSetup".to_string(),
            category: "desktop".to_string(),
            is_system_component: false,
            is_protected: false,
            is64_bit: true,
            is_orphaned: false,
            is_update: false,
            registry_path: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\App".to_string(),
            about_url: String::new(),
            comment: String::new(),
            startup_count: 0,
            icon_base64: None,
        }
    }

    #[test]
    fn search_contains_exact_regex_invert() {
        let app = sample_app("1", "Google Chrome", "Google LLC", r"C:\Program Files\Google\Chrome");
        assert!(matches_search(&app, "chrome", SearchField::Name, SearchMode::Contains, false, None));
        assert!(!matches_search(&app, "chrome", SearchField::Name, SearchMode::Exact, false, None));
        assert!(matches_search(&app, "Google Chrome", SearchField::Name, SearchMode::Exact, false, None));
        assert!(matches_search(&app, "firefox", SearchField::Name, SearchMode::Contains, true, None));
        let (re, bad) = compile_search("^google\\s+c", SearchMode::Regex);
        assert!(!bad);
        assert!(matches_search(&app, "^google\\s+c", SearchField::Name, SearchMode::Regex, false, re.as_ref()));
        let (re_bad, is_bad) = compile_search("[unclosed", SearchMode::Regex);
        assert!(is_bad);
        assert!(re_bad.is_none());
        assert!(!matches_search(&app, "[unclosed", SearchField::Name, SearchMode::Regex, false, None));
    }

    #[test]
    fn grouping_builds_collapsible_headers() {
        let apps = vec![
            sample_app("1", "App A", "Alpha", r"C:\Apps\A"),
            sample_app("2", "App B", "Alpha", r"C:\Apps\B"),
            sample_app("3", "App C", "Beta", r"C:\Apps\C"),
        ];
        let idxs = vec![0, 1, 2];
        let mut collapsed = BTreeSet::new();
        collapsed.insert("pub:alpha".to_string());
        let rows = build_flat_rows(
            &apps,
            &idxs,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            GroupBy::Publisher,
            &collapsed,
        );
        assert_eq!(rows.len(), 3); // Alpha header (collapsed) + Beta header + App C
        assert!(matches!(rows[0], FlatRow::GroupHeader { count: 2, collapsed: true, .. }));
        assert!(matches!(rows[1], FlatRow::GroupHeader { count: 1, collapsed: false, .. }));
        assert!(matches!(rows[2], FlatRow::App(2)));
    }

    #[test]
    fn force_uninstall_blocks_roots_and_protected() {
        let ok = sample_app("1", "Broken", "Vendor", r"C:\Program Files\BrokenApp");
        assert!(force_uninstall_eligible(&ok, false).is_ok());
        assert!(force_uninstall_eligible(&ok, true).is_err());

        for root in [r"C:\", r"C:\Windows", r"C:\Program Files", r"C:\Program Files (x86)", r"C:\ProgramData", ""] {
            let bad = sample_app("2", "Root", "OS", root);
            assert!(force_uninstall_eligible(&bad, false).is_err(), "root must be blocked: {root}");
        }

        let mut sys = ok.clone();
        sys.is_system_component = true;
        assert!(force_uninstall_eligible(&sys, false).is_err());
    }

    #[test]
    fn preset_roundtrip_and_resolve() {
        let apps = vec![
            sample_app("id1", "Discord", "Discord Inc.", r"C:\Apps\Discord"),
            sample_app("id2", "Spotify", "Spotify AB", r"C:\Apps\Spotify"),
        ];
        let mut sel = HashSet::new();
        sel.insert("id1".to_string());
        let preset = RbulPreset::from_selection("Clean PC", &apps, &sel);
        let json = serde_json::to_string(&preset).unwrap();
        let parsed: RbulPreset = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.version, RBUL_VERSION);
        let (ids, missing) = parsed.resolve_ids(&apps);
        assert_eq!(ids, vec!["id1".to_string()]);
        assert_eq!(missing, 0);
    }
}
