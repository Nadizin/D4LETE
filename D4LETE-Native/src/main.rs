#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod hunter;
mod icons;
mod theme;
mod ui_cleaner;
mod ui_hunter;
mod ui_startup;
mod ui_tools;
mod ui_uninstall;

use base64::Engine;
use bridge::{
    AppEntry, BcuBridge, BrowserCleanEntry, CleanResultSummary, DeleteJunkResponse,
    HunterResolvedTarget, JunkItem, ProgressEvent, StartupEntry, UninstallBatchResponse,
    UninstallPreflightResponse, WinCleanItem,
};
use egui::{
    pos2, vec2, Align, Color32, ColorImage, CornerRadius, CursorIcon, FontId, Frame, Id, Label,
    Layout, Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2, ViewportCommand,
};
use hunter::{HunterRawKind, HunterTargetInfo};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AppConfig {
    pub auto_restore_point: bool,
    pub default_clean_junk: bool,
    pub default_silent: bool,
    pub show_system_by_default: bool,
    pub send_to_recycle_bin: bool,
    pub backup_registry_by_default: bool,
    pub intelligent_sort_by_default: bool,
    pub auto_kill_processes: bool,
    pub retry_failed_quiet: bool,
    pub default_clean_mode: JunkCleanMode,
    pub scan_win_features: bool,
    pub scan_win_updates: bool,
    pub show_hidden_startup: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_restore_point: false, // Opcional: desativado por padrão
            default_clean_junk: true,
            default_silent: false,
            show_system_by_default: false,
            send_to_recycle_bin: true,
            backup_registry_by_default: false,
            intelligent_sort_by_default: true,
            auto_kill_processes: true,
            retry_failed_quiet: true,
            default_clean_mode: JunkCleanMode::Moderado,
            scan_win_features: false,
            scan_win_updates: false,
            show_hidden_startup: false, // Por padrão: apenas itens do Gerenciador de Tarefas
        }
    }
}

impl AppConfig {
    fn config_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata)
                .join("D4LETE")
                .join("d4lete_config.json");
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("d4lete_config.json")))
            .unwrap_or_else(|| PathBuf::from("d4lete_config.json"))
    }

    fn legacy_config_path() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("d4lete_config.json")))
    }

    fn load() -> Self {
        let path = Self::config_path();
        let text = std::fs::read_to_string(&path)
            .ok()
            .or_else(|| Self::legacy_config_path().and_then(|p| std::fs::read_to_string(p).ok()));
        text.and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

fn format_file_modified(path: &str) -> String {
    let Ok(meta) = std::fs::metadata(path) else {
        return String::new();
    };
    let Ok(modified) = meta.modified() else {
        return String::new();
    };
    let dt: chrono::DateTime<chrono::Local> = modified.into();
    dt.format("%d/%m/%Y %H:%M").to_string()
}

fn clear_readonly_path(path: &std::path::Path) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    let mut permissions = meta.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        let _ = std::fs::set_permissions(path, permissions);
    }
    if meta.is_dir() && !meta.file_type().is_symlink() {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                clear_readonly_path(&entry.path());
            }
        }
    }
}

fn kill_process_by_name(name: &str) {
    let mut command = std::process::Command::new("taskkill");
    command.args(["/F", "/IM", name]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let _ = command.status();
}

fn failed_junk_ids(response: &DeleteJunkResponse) -> HashSet<String> {
    response
        .failed
        .iter()
        .filter_map(|value| value.get("id").and_then(|id| id.as_str()))
        .map(|id| id.to_string())
        .collect()
}

/// True when `child` is strictly inside `parent` (case-insensitive, Windows paths).
fn path_is_child_of(child: &str, parent: &str) -> bool {
    let child = child
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    let parent = parent
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    if parent.is_empty() || child.len() <= parent.len() || !child.starts_with(&parent) {
        return false;
    }
    matches!(child.as_bytes()[parent.len()], b'\\' | b'/')
}

/// Splits `HKEY...\Key => ValueName` into the key path and whether it is a value.
fn registry_key_part(name: &str) -> (&str, bool) {
    match name.rsplit_once(" => ") {
        Some((key, _value)) => (key, true),
        None => (name, false),
    }
}

/// Drops the deleted items and anything that lived inside them (subfolders, subkeys).
fn remove_deleted_junk(modal: &mut UninstallModalState, deleted_ids: &[String]) {
    let deleted: Vec<(String, String)> = modal
        .junk
        .iter()
        .filter(|j| deleted_ids.iter().any(|id| id == &j.id))
        .map(|j| (j.sub_kind.clone(), j.name.clone()))
        .collect();

    modal.junk.retain(|j| {
        if deleted_ids.iter().any(|id| id == &j.id) {
            return false;
        }
        for (sub_kind, name) in &deleted {
            match sub_kind.as_str() {
                "folder" if j.kind != "registry" => {
                    if path_is_child_of(&j.name, name) {
                        return false;
                    }
                }
                "reg_key" if j.kind == "registry" => {
                    let (junk_key, _) = registry_key_part(&j.name);
                    let (deleted_key, _) = registry_key_part(name);
                    if junk_key.eq_ignore_ascii_case(deleted_key)
                        || path_is_child_of(junk_key, deleted_key)
                    {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    });
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Section {
    Programs,
    Startup,
    WinCleaner,
    Browsers,
    Hunter,
    Tools,
    Settings,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum AppFilter {
    All,
    Desktop,
    Store,
    Game,
    Orphans,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum SortBy {
    Name,
    Size,
    Date,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum StartupFilter {
    All,
    Registry,
    Folder,
    Store,
    Task,
    Service,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum HunterViewMode {
    Reticle,
    LockedHud,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum UninstallStage {
    Confirm,
    Uninstalling,
    WaitingToScan,
    ScanningJunk,
    ReviewJunkFiles,
    CleaningJunkFiles,
    ReviewJunkRegistry,
    CleaningJunkRegistry,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum JunkCleanMode {
    Seguro,
    Moderado,
    Avancado,
}

impl JunkCleanMode {
    /// Confidence levels that the selected mode exposes and pre-selects.
    pub fn matches(self, item: &JunkItem) -> bool {
        match self {
            JunkCleanMode::Seguro => matches!(item.confidence.as_str(), "VeryGood" | "Good"),
            JunkCleanMode::Moderado => matches!(
                item.confidence.as_str(),
                "VeryGood" | "Good" | "Questionable"
            ),
            JunkCleanMode::Avancado => true,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            JunkCleanMode::Seguro => "Seguro",
            JunkCleanMode::Moderado => "Moderado",
            JunkCleanMode::Avancado => "Avançado",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            JunkCleanMode::Seguro => "Só sobras de confiança alta",
            JunkCleanMode::Moderado => "Inclui itens para revisar",
            JunkCleanMode::Avancado => "Inclui tudo, inclusive baixa confiança",
        }
    }

    pub fn long_desc(self) -> &'static str {
        match self {
            JunkCleanMode::Seguro => {
                "Mostra apenas resíduos com confiança alta (muito seguros). Ideal para limpeza rápida sem revisar."
            }
            JunkCleanMode::Moderado => {
                "Mostra resíduos seguros e itens que merecem revisão. Equilíbrio recomendado entre limpeza e segurança."
            }
            JunkCleanMode::Avancado => {
                "Mostra TUDO o que foi encontrado, incluindo itens de baixa confiança que podem ser compartilhados com outros aplicativos. Revise antes de excluir."
            }
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            JunkCleanMode::Seguro => theme::ACCENT_EMERALD,
            JunkCleanMode::Moderado => theme::ACCENT_AMBER,
            JunkCleanMode::Avancado => theme::ACCENT_RED,
        }
    }

    pub fn next(self) -> Self {
        match self {
            JunkCleanMode::Seguro => JunkCleanMode::Moderado,
            JunkCleanMode::Moderado => JunkCleanMode::Avancado,
            JunkCleanMode::Avancado => JunkCleanMode::Avancado,
        }
    }
}

pub(crate) struct UninstallModalState {
    pub apps: Vec<AppEntry>,
    pub stage: UninstallStage,
    pub is_junk_only: bool,
    pub elevated: bool,
    pub title_override: String,
    pub silent: bool,
    pub clean_junk: bool,
    pub create_restore_point: bool,
    pub intelligent_sort: bool,
    pub simulate: bool,
    pub send_to_recycle_bin: bool,
    pub backup_registry: bool,
    pub auto_kill_processes: bool,
    pub retry_failed_quiet: bool,
    pub concurrent: bool,
    pub ignore_protection: bool,
    pub preflight_loading: bool,
    pub preflight: Option<UninstallPreflightResponse>,
    pub result: Option<UninstallBatchResponse>,
    pub junk: Vec<JunkItem>,
    pub selected_junk: HashSet<String>,
    pub clean_mode: JunkCleanMode,
    pub junk_search: String,
    pub reg_focused_path: String,
    pub reg_collapsed: HashSet<String>,
    pub advance_after_files_delete: bool,
    pub finish_after_registry_delete: bool,
    pub pending_delete_ids: Vec<String>,
    pub files_deleted_count: i32,
    pub files_failed: Vec<serde_json::Value>,
    pub registry_deleted_count: i32,
    pub backup_path: Option<String>,
    pub error: Option<String>,
}

pub(crate) enum BgResult {
    AppsLoaded(Result<Vec<AppEntry>, String>),
    StartupLoaded(Result<Vec<StartupEntry>, String>),
    StartupToggled(String, Result<bool, String>),
    StartupDeleted(String, Result<(), String>),
    PreflightLoaded(Result<UninstallPreflightResponse, String>),
    UninstallDone(Result<UninstallBatchResponse, String>),
    JunkScanned(Result<Vec<JunkItem>, String>),
    JunkFilesDeleted(Result<DeleteJunkResponse, String>),
    JunkRegistryDeleted(Result<DeleteJunkResponse, String>),
    RegEntryDeleted(String, Result<(), String>),
    HunterResolved(String, Result<HunterResolvedTarget, String>),
    HunterFilePicked(String),
    ToolsFolderPicked(String),
    ShortcutDeleted(Result<String, String>),
    RestorePointDone(Result<(), String>),
    WinJunkScanned(Result<Vec<WinCleanItem>, String>),
    WinJunkCleaned(Result<CleanResultSummary, String>),
    BrowsersScanned(Result<Vec<BrowserCleanEntry>, String>),
    BrowsersCleaned(Result<CleanResultSummary, String>),
    Toast(String, bool),
}

struct SavedWindowState {
    size: Vec2,
    pos: Option<Pos2>,
    maximized: bool,
}

struct UiAuditRunner {
    out_dir: PathBuf,
    step: usize,
    waiting_shot: bool,
    step_ready_at: Instant,
    pending_name: String,
}

pub(crate) struct D4leteApp {
    pub(crate) bridge: Arc<BcuBridge>,
    pub(crate) bg_tx: Sender<BgResult>,
    bg_rx: Receiver<BgResult>,
    prog_rx: Receiver<ProgressEvent>,

    pub(crate) config: AppConfig,
    is_elevated: bool,
    pub(crate) section: Section,

    // Programs state
    pub(crate) apps: Vec<AppEntry>,
    pub(crate) apps_loading: bool,
    apps_error: Option<String>,
    include_system: bool,
    only_quiet: bool,
    pub(crate) app_filter: AppFilter,
    app_search: String,
    sort_by: SortBy,
    sort_asc: bool,
    pub(crate) selected_apps: HashSet<String>,
    focused_app_id: Option<String>,
    bulk_silent: bool,
    bulk_clean_junk: bool,
    confirm_delete_reg_id: Option<String>,

    // Startup state
    startup_items: Vec<StartupEntry>,
    startup_loading: bool,
    startup_error: Option<String>,
    startup_filter: StartupFilter,
    startup_search: String,
    confirm_delete_startup: Option<String>,
    pub(crate) selected_startup_id: Option<String>,
    pub(crate) startup_collapsed_groups: HashSet<String>,

    // Windows Cleaner state
    pub(crate) win_items: Vec<WinCleanItem>,
    pub(crate) win_selected: HashSet<String>,
    pub(crate) win_scanning: bool,
    pub(crate) win_cleaning: bool,
    pub(crate) win_send_to_recycle: bool,
    pub(crate) win_last_result: Option<CleanResultSummary>,

    // Browser Cleaner state
    pub(crate) browser_items: Vec<BrowserCleanEntry>,
    pub(crate) browser_selected: HashSet<String>,
    pub(crate) browser_scanning: bool,
    pub(crate) browser_cleaning: bool,
    pub(crate) browser_last_result: Option<CleanResultSummary>,

    // Hunter Mode state
    pub(crate) hunter_active: bool,
    pub(crate) hunter_view: HunterViewMode,
    pub(crate) hunter_dragging: bool,
    pub(crate) hunter_last_poll: Instant,
    pub(crate) hunter_target: Option<HunterTargetInfo>,
    pub(crate) hunter_resolved: Option<HunterResolvedTarget>,
    pub(crate) hunter_resolving: bool,
    pub(crate) hunter_last_query_key: String,
    pub(crate) hunter_manual_path: String,
    saved_window: Option<SavedWindowState>,

    // Tools state
    pub(crate) tools_folder_input: String,

    // Settings state
    creating_restore_point: bool,

    // Modal & telemetry
    pub(crate) modal: Option<UninstallModalState>,
    pub(crate) progress: Option<ProgressEvent>,
    toast: Option<(String, bool, Instant)>,

    // Icon texture cache
    app_icon_tex: TextureHandle,
    textures: HashMap<String, TextureHandle>,
    failed_icons: HashSet<String>,
    theme_applied: bool,

    // Optional automated GPU screenshot audit runner
    audit: Option<UiAuditRunner>,
}

impl D4leteApp {
    fn new(cc: &eframe::CreationContext<'_>, audit_dir: Option<PathBuf>) -> Self {
        let (prog_tx, prog_rx) = mpsc::channel();
        let (bg_tx, bg_rx) = mpsc::channel();
        let bridge = BcuBridge::new(prog_tx);
        let config = AppConfig::load();
        let ico = icons::build_app_icon();
        let app_icon_tex = cc.egui_ctx.load_texture(
            "d4lete_brand_icon",
            ColorImage::from_rgba_unmultiplied(
                [ico.width as usize, ico.height as usize],
                &ico.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );

        let audit = audit_dir.map(|out_dir| {
            let _ = std::fs::create_dir_all(&out_dir);
            UiAuditRunner {
                out_dir,
                step: 0,
                waiting_shot: false,
                step_ready_at: Instant::now() + Duration::from_millis(600),
                pending_name: String::new(),
            }
        });

        let mut app = Self {
            bridge,
            bg_tx,
            bg_rx,
            prog_rx,
            include_system: config.show_system_by_default,
            only_quiet: false,
            bulk_silent: config.default_silent,
            bulk_clean_junk: config.default_clean_junk,
            config,
            is_elevated: hunter::is_elevated(),
            section: Section::Programs,
            apps: Vec::new(),
            apps_loading: false,
            apps_error: None,
            app_filter: AppFilter::All,
            app_search: String::new(),
            sort_by: SortBy::Name,
            sort_asc: true,
            selected_apps: HashSet::new(),
            focused_app_id: None,
            confirm_delete_reg_id: None,
            startup_items: Vec::new(),
            startup_loading: false,
            startup_error: None,
            startup_filter: StartupFilter::All,
            startup_search: String::new(),
            confirm_delete_startup: None,
            selected_startup_id: None,
            startup_collapsed_groups: HashSet::new(),
            win_items: Vec::new(),
            win_selected: HashSet::new(),
            win_scanning: false,
            win_cleaning: false,
            win_send_to_recycle: false,
            win_last_result: None,
            browser_items: Vec::new(),
            browser_selected: HashSet::new(),
            browser_scanning: false,
            browser_cleaning: false,
            browser_last_result: None,
            hunter_active: false,
            hunter_view: HunterViewMode::Reticle,
            hunter_dragging: false,
            hunter_last_poll: Instant::now(),
            hunter_target: None,
            hunter_resolved: None,
            hunter_resolving: false,
            hunter_last_query_key: String::new(),
            hunter_manual_path: String::new(),
            saved_window: None,
            tools_folder_input: String::new(),
            creating_restore_point: false,
            modal: None,
            progress: None,
            toast: None,
            app_icon_tex,
            textures: HashMap::new(),
            failed_icons: HashSet::new(),
            theme_applied: false,
            audit,
        };

        app.refresh_apps();
        app.refresh_startup();
        app
    }

    pub(crate) fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now()));
    }

    pub(crate) fn refresh_apps(&mut self) {
        self.apps_loading = true;
        self.apps_error = None;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        let inc = self.include_system;
        let win_feat = self.config.scan_win_features;
        let win_upd = self.config.scan_win_updates;
        std::thread::spawn(move || {
            let res = bridge
                .call(
                    "list_apps",
                    json!({
                        "includeSystem": inc,
                        "includeWinFeatures": win_feat,
                        "includeWinUpdates": win_upd,
                        "scanDrives": false
                    }),
                )
                .and_then(|v| serde_json::from_value::<Vec<AppEntry>>(v).map_err(|e| e.to_string()));
            let _ = tx.send(BgResult::AppsLoaded(res));
        });
    }

    pub(crate) fn refresh_startup(&mut self) {
        self.startup_loading = true;
        self.startup_error = None;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("list_startup", json!({}))
                .and_then(|v| {
                    serde_json::from_value::<Vec<StartupEntry>>(v).map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::StartupLoaded(res));
        });
    }

    pub(crate) fn create_manual_restore_point(&mut self) {
        if self.creating_restore_point {
            return;
        }
        self.creating_restore_point = true;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call(
                    "create_restore_point",
                    json!({ "description": "D4LETE - Ponto de Restauração Manual" }),
                )
                .map(|_| ());
            let _ = tx.send(BgResult::RestorePointDone(res));
        });
    }

    pub(crate) fn open_uninstall_modal(&mut self, apps: Vec<AppEntry>, silent: bool, _clean_junk: bool) {
        if apps.is_empty() {
            return;
        }
        self.modal = Some(UninstallModalState {
            apps,
            stage: UninstallStage::Confirm,
            is_junk_only: false,
            elevated: self.is_elevated,
            title_override: String::new(),
            silent,
            clean_junk: true,
            create_restore_point: self.config.auto_restore_point,
            intelligent_sort: true,
            simulate: false,
            send_to_recycle_bin: self.config.send_to_recycle_bin,
            backup_registry: self.config.backup_registry_by_default,
            auto_kill_processes: self.config.auto_kill_processes,
            retry_failed_quiet: true,
            concurrent: false,
            ignore_protection: false,
            preflight_loading: true,
            preflight: None,
            result: None,
            junk: Vec::new(),
            selected_junk: HashSet::new(),
            clean_mode: self.config.default_clean_mode,
            junk_search: String::new(),
            reg_focused_path: String::new(),
            reg_collapsed: HashSet::new(),
            advance_after_files_delete: false,
            finish_after_registry_delete: false,
            pending_delete_ids: Vec::new(),
            files_deleted_count: 0,
            files_failed: Vec::new(),
            registry_deleted_count: 0,
            backup_path: None,
            error: None,
        });
        self.trigger_preflight_check();
    }

    pub(crate) fn open_junk_only_modal(&mut self, title: &str) {
        self.modal = Some(UninstallModalState {
            apps: Vec::new(),
            stage: UninstallStage::ScanningJunk,
            is_junk_only: true,
            elevated: self.is_elevated,
            title_override: title.to_string(),
            silent: false,
            clean_junk: true,
            create_restore_point: false,
            intelligent_sort: true,
            simulate: false,
            send_to_recycle_bin: self.config.send_to_recycle_bin,
            backup_registry: self.config.backup_registry_by_default,
            auto_kill_processes: true,
            retry_failed_quiet: false,
            concurrent: false,
            ignore_protection: false,
            preflight_loading: false,
            preflight: None,
            result: None,
            junk: Vec::new(),
            selected_junk: HashSet::new(),
            clean_mode: self.config.default_clean_mode,
            junk_search: String::new(),
            reg_focused_path: String::new(),
            reg_collapsed: HashSet::new(),
            advance_after_files_delete: false,
            finish_after_registry_delete: false,
            pending_delete_ids: Vec::new(),
            files_deleted_count: 0,
            files_failed: Vec::new(),
            registry_deleted_count: 0,
            backup_path: None,
            error: None,
        });
    }

    pub(crate) fn trigger_preflight_check(&mut self) {
        let Some(ref mut modal) = self.modal else { return };
        modal.preflight_loading = true;
        let ids: Vec<String> = modal.apps.iter().map(|a| a.id.clone()).collect();
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("check_uninstall_preflight", json!({ "ids": ids }))
                .and_then(|v| {
                    serde_json::from_value::<UninstallPreflightResponse>(v)
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::PreflightLoaded(res));
        });
    }

    pub(crate) fn start_uninstall_job(&mut self) {
        let Some(ref mut modal) = self.modal else { return };
        modal.stage = UninstallStage::Uninstalling;
        let ids: Vec<String> = modal.apps.iter().map(|a| a.id.clone()).collect();
        let silent = modal.silent;
        let simulate = modal.simulate;
        let create_rp = modal.create_restore_point;
        let intelligent_sort = modal.intelligent_sort;
        let auto_kill = modal.auto_kill_processes;
        let retry_quiet = modal.retry_failed_quiet;
        let ignore_prot = modal.ignore_protection;
        let concurrent = modal.concurrent;

        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call(
                    "uninstall_apps",
                    json!({
                        "ids": ids,
                        "silent": silent,
                        "simulate": simulate,
                        "createRestorePoint": create_rp,
                        "intelligentSort": intelligent_sort,
                        "autoKillProcesses": auto_kill,
                        "retryFailedQuiet": retry_quiet,
                        "ignoreProtection": ignore_prot,
                        "concurrent": concurrent
                    }),
                )
                .and_then(|v| {
                    serde_json::from_value::<UninstallBatchResponse>(v).map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::UninstallDone(res));
        });
    }

    pub(crate) fn start_junk_scan(&mut self, ids: Vec<String>) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("scan_junk", json!({ "ids": ids }))
                .and_then(|v| serde_json::from_value::<Vec<JunkItem>>(v).map_err(|e| e.to_string()));
            let _ = tx.send(BgResult::JunkScanned(res));
        });
    }

    pub(crate) fn start_junk_delete(&mut self, ids: Vec<String>, permanent: bool, is_registry: bool) {
        self.start_junk_delete_with(ids, permanent, is_registry, false, false);
    }

    /// Deletes junk with optional preparation for stubborn items: close Steam,
    /// wait for its handles, and clear read-only attributes before a permanent delete.
    pub(crate) fn start_junk_delete_with(
        &mut self,
        ids: Vec<String>,
        permanent: bool,
        is_registry: bool,
        kill_steam: bool,
        clear_readonly: bool,
    ) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        let backup = self
            .modal
            .as_ref()
            .map(|m| m.backup_registry)
            .unwrap_or(self.config.backup_registry_by_default);
        let paths: Vec<String> = if clear_readonly && !is_registry {
            self.modal
                .as_ref()
                .map(|modal| {
                    modal
                        .junk
                        .iter()
                        .filter(|item| ids.iter().any(|id| id == &item.id))
                        .map(|item| item.name.clone())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        if let Some(ref mut modal) = self.modal {
            modal.pending_delete_ids = ids.clone();
            modal.error = None;
            if !is_registry {
                modal.files_failed.clear();
            }
        }

        std::thread::spawn(move || {
            if kill_steam {
                kill_process_by_name("steam.exe");
                kill_process_by_name("steamwebhelper.exe");
                kill_process_by_name("gameoverlayui.exe");
                // Give Steam a moment to release file handles.
                std::thread::sleep(std::time::Duration::from_millis(1200));
            }
            for path in &paths {
                clear_readonly_path(std::path::Path::new(path));
            }
            let res = bridge
                .call(
                    "delete_junk",
                    json!({
                        "ids": ids,
                        "permanent": permanent,
                        "backupRegistry": is_registry && backup
                    }),
                )
                .and_then(|v| {
                    serde_json::from_value::<DeleteJunkResponse>(v).map_err(|e| e.to_string())
                });
            let _ = tx.send(if is_registry {
                BgResult::JunkRegistryDeleted(res)
            } else {
                BgResult::JunkFilesDeleted(res)
            });
        });
    }

    pub(crate) fn enter_hunter_mode(&mut self, ctx: &egui::Context) {
        let vp = ctx.input(|i| i.viewport().clone());
        let cur_size = vp
            .inner_rect
            .map(|r| r.size())
            .unwrap_or(vec2(1220.0, 770.0));
        let cur_pos = vp.outer_rect.map(|r| r.min);
        let cur_max = vp.maximized.unwrap_or(false);
        self.saved_window = Some(SavedWindowState {
            size: cur_size,
            pos: cur_pos,
            maximized: cur_max,
        });

        self.hunter_active = true;
        self.hunter_dragging = false;
        self.switch_hunter_view(ctx, HunterViewMode::Reticle);
    }

    pub(crate) fn switch_hunter_view(&mut self, ctx: &egui::Context, view: HunterViewMode) {
        self.hunter_view = view;
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));

        match view {
            HunterViewMode::Reticle => {
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(120.0, 136.0)));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(128.0, 146.0)));
                let pos = if let Some((px, py)) = hunter::get_cursor_pos() {
                    let ppp = ctx.pixels_per_point().max(1.0);
                    let (ax, ay, aw, ah) = hunter::get_monitor_work_area_at(px, py);
                    let lx = (px as f32 / ppp - 64.0).clamp(ax + 12.0, ax + aw / ppp - 140.0);
                    let ly = (py as f32 / ppp - 54.0).clamp(ay + 12.0, ay + ah / ppp - 160.0);
                    pos2(lx, ly)
                } else {
                    pos2(60.0, 60.0)
                };
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            }
            HunterViewMode::LockedHud => {
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(380.0, 420.0)));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(420.0, 560.0)));
                let (px, py) = hunter::get_cursor_pos().unwrap_or((120, 120));
                let ppp = ctx.pixels_per_point().max(1.0);
                let (ax, ay, aw, ah) = hunter::get_monitor_work_area_at(px, py);
                let max_x = (ax / ppp + aw / ppp - 436.0).max(ax / ppp + 12.0);
                let max_y = (ay / ppp + ah / ppp - 576.0).max(ay / ppp + 12.0);
                let lx = (px as f32 / ppp - 210.0).clamp(ax / ppp + 12.0, max_x);
                let ly = (py as f32 / ppp - 80.0).clamp(ay / ppp + 12.0, max_y);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(lx, ly)));
            }
        }
    }

    pub(crate) fn exit_hunter_mode(&mut self, ctx: &egui::Context) {
        self.hunter_active = false;
        self.hunter_dragging = false;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(960.0, 620.0)));

        if let Some(saved) = self.saved_window.take() {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(saved.size));
            if let Some(p) = saved.pos {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
            }
            if saved.maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
        } else {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1220.0, 770.0)));
        }
    }

    pub(crate) fn get_or_load_icon(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        b64_opt: &Option<String>,
    ) -> Option<TextureHandle> {
        if let Some(tex) = self.textures.get(key) {
            return Some(tex.clone());
        }
        if self.failed_icons.contains(key) {
            return None;
        }
        let b64 = b64_opt.as_ref()?;
        let raw = b64.strip_prefix("data:image/png;base64,").unwrap_or(b64);
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw) else {
            self.failed_icons.insert(key.to_string());
            return None;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            self.failed_icons.insert(key.to_string());
            return None;
        };
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let handle = ctx.load_texture(key, color_img, TextureOptions::LINEAR);
        self.textures.insert(key.to_string(), handle.clone());
        Some(handle)
    }

    fn poll_background(&mut self) {
        while let Ok(p) = self.prog_rx.try_recv() {
            self.progress = Some(p);
        }

        while let Ok(msg) = self.bg_rx.try_recv() {
            match msg {
                BgResult::AppsLoaded(res) => {
                    self.apps_loading = false;
                    self.progress = None;
                    match res {
                        Ok(list) => {
                            let valid_ids: HashSet<&str> = list.iter().map(|a| a.id.as_str()).collect();
                            self.selected_apps.retain(|id| valid_ids.contains(id.as_str()));
                            if self.focused_app_id.is_none()
                                || !list.iter().any(|a| Some(&a.id) == self.focused_app_id.as_ref())
                            {
                                self.focused_app_id = list.first().map(|a| a.id.clone());
                            }
                            self.apps = list;
                        }
                        Err(e) => {
                            self.apps_error = Some(e.clone());
                            self.show_toast(format!("Erro ao carregar programas: {}", e), true);
                        }
                    }
                }
                BgResult::StartupLoaded(res) => {
                    self.startup_loading = false;
                    match res {
                        Ok(list) => self.startup_items = list,
                        Err(e) => {
                            self.startup_error = Some(e.clone());
                            self.show_toast(format!("Erro ao carregar inicialização: {}", e), true);
                        }
                    }
                }
                BgResult::StartupToggled(id, res) => match res {
                    Ok(disabled) => {
                        if let Some(item) = self.startup_items.iter_mut().find(|i| i.id == id) {
                            item.disabled = disabled;
                            let msg = if disabled {
                                format!("\"{}\" desativado na inicialização.", item.program_name)
                            } else {
                                format!("\"{}\" ativado na inicialização.", item.program_name)
                            };
                            self.show_toast(msg, false);
                        }
                    }
                    Err(e) => self.show_toast(e, true),
                },
                BgResult::StartupDeleted(id, res) => match res {
                    Ok(()) => {
                        self.startup_items.retain(|i| i.id != id);
                        if let Some(ref mut r) = self.hunter_resolved {
                            r.startup_entries.retain(|s| s.id != id);
                        }
                        self.confirm_delete_startup = None;
                        self.show_toast("Entrada removida da inicialização.", false);
                    }
                    Err(e) => self.show_toast(e, true),
                },
                BgResult::PreflightLoaded(res) => {
                    if let Some(ref mut modal) = self.modal {
                        modal.preflight_loading = false;
                        if let Ok(p) = res {
                            modal.preflight = Some(p);
                        }
                    }
                }
                BgResult::UninstallDone(res) => {
                    self.progress = None;
                    let mut scan_ids = None;
                    if let Some(ref mut modal) = self.modal {
                        match res {
                            Ok(batch) => {
                                let should_scan = modal.clean_junk
                                    && !modal.simulate
                                    && !batch.succeeded_ids.is_empty();
                                if should_scan {
                                    if !modal.silent || batch.used_interactive {
                                        modal.stage = UninstallStage::WaitingToScan;
                                    } else {
                                        scan_ids = Some(batch.succeeded_ids.clone());
                                        modal.stage = UninstallStage::ScanningJunk;
                                    }
                                } else {
                                    modal.stage = UninstallStage::Done;
                                }
                                modal.result = Some(batch);
                            }
                            Err(e) => {
                                modal.error = Some(e);
                                modal.stage = UninstallStage::Done;
                            }
                        }
                    }
                    if let Some(ids) = scan_ids {
                        self.start_junk_scan(ids);
                    }
                }
                BgResult::JunkScanned(res) => {
                    self.progress = None;
                    if let Some(ref mut modal) = self.modal {
                        match res {
                            Ok(mut items) => {
                                // Cache file dates once so the table can be sorted/shown without
                                // touching the disk on every frame.
                                for item in items.iter_mut() {
                                    if item.kind == "file" || item.kind == "folder" {
                                        item.modified = format_file_modified(&item.name);
                                    }
                                }
                                let mode = modal.clean_mode;
                                modal.selected_junk = items
                                    .iter()
                                    .filter(|j| mode.matches(j))
                                    .map(|j| j.id.clone())
                                    .collect();
                                if items.is_empty() {
                                    modal.stage = UninstallStage::Done;
                                } else {
                                    let has_files = items.iter().any(|j| j.kind != "registry");
                                    modal.junk = items;
                                    modal.stage = if has_files {
                                        UninstallStage::ReviewJunkFiles
                                    } else {
                                        UninstallStage::ReviewJunkRegistry
                                    };
                                }
                            }
                            Err(e) => {
                                modal.error = Some(e);
                                modal.stage = UninstallStage::Done;
                            }
                        }
                    }
                }
                BgResult::JunkFilesDeleted(res) => {
                    if let Some(ref mut modal) = self.modal {
                        let advance = modal.advance_after_files_delete;
                        modal.advance_after_files_delete = false;
                        let pending = std::mem::take(&mut modal.pending_delete_ids);
                        let can_advance = match res {
                            Ok(del) => {
                                let all_failed = failed_junk_ids(&del);
                                // Some deleters throw after moving the item (for example,
                                // when the Recycle Bin moved the folder but a child was
                                // locked). If the path is gone, treat it as removed.
                                let mut disappeared: HashSet<String> = HashSet::new();
                                for id in &all_failed {
                                    if let Some(item) = modal.junk.iter().find(|j| &j.id == id) {
                                        if item.kind != "registry"
                                            && !std::path::Path::new(&item.name).exists()
                                        {
                                            disappeared.insert(id.clone());
                                        }
                                    }
                                }
                                let still_failed: HashSet<String> = all_failed
                                    .difference(&disappeared)
                                    .cloned()
                                    .collect();
                                let succeeded: Vec<String> = pending
                                    .iter()
                                    .filter(|id| !still_failed.contains(*id))
                                    .cloned()
                                    .collect();
                                modal.files_deleted_count +=
                                    del.deleted + disappeared.len() as i32;
                                remove_deleted_junk(modal, &succeeded);
                                modal.files_failed = del
                                    .failed
                                    .into_iter()
                                    .filter(|value| {
                                        let id = value
                                            .get("id")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("");
                                        !disappeared.contains(id)
                                    })
                                    .collect();
                                modal.error = None;
                                still_failed.is_empty()
                            }
                            Err(e) => {
                                modal.error = Some(e);
                                false
                            }
                        };
                        let live: HashSet<String> =
                            modal.junk.iter().map(|j| j.id.clone()).collect();
                        modal.selected_junk.retain(|id| live.contains(id));
                        if advance && can_advance {
                            modal.junk_search.clear();
                            let has_reg = modal.junk.iter().any(|j| j.kind == "registry");
                            modal.stage = if has_reg {
                                UninstallStage::ReviewJunkRegistry
                            } else {
                                UninstallStage::Done
                            };
                        } else {
                            modal.stage = UninstallStage::ReviewJunkFiles;
                        }
                    }
                }
                BgResult::JunkRegistryDeleted(res) => {
                    let elevated = self.is_elevated;
                    if let Some(ref mut modal) = self.modal {
                        let finish = modal.finish_after_registry_delete;
                        modal.finish_after_registry_delete = false;
                        let pending = std::mem::take(&mut modal.pending_delete_ids);
                        let mut failed_ids: HashSet<String> = HashSet::new();
                        match res {
                            Ok(del) => {
                                modal.registry_deleted_count += del.deleted;
                                if del.backup_path.is_some() {
                                    modal.backup_path = del.backup_path.clone();
                                }
                                failed_ids = failed_junk_ids(&del);
                                let succeeded: Vec<String> = pending
                                    .iter()
                                    .filter(|id| !failed_ids.contains(*id))
                                    .cloned()
                                    .collect();
                                remove_deleted_junk(modal, &succeeded);
                                if !failed_ids.is_empty() {
                                    let first_fail = del.failed.first();
                                    let first_name = first_fail
                                        .and_then(|v| v.get("name"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("");
                                    let first_err = first_fail
                                        .and_then(|v| v.get("error"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("");
                                    modal.error = Some(if elevated {
                                        if !first_name.is_empty() && !first_err.is_empty() {
                                            format!(
                                                "{} chave(s)/valor(es) não puderam ser removidos ({}: {}).",
                                                failed_ids.len(),
                                                first_name,
                                                first_err
                                            )
                                        } else if !first_err.is_empty() {
                                            format!(
                                                "{} chave(s)/valor(es) não puderam ser removidos: {}",
                                                failed_ids.len(),
                                                first_err
                                            )
                                        } else {
                                            format!(
                                                "{} chave(s)/valor(es) não puderam ser removidos. Eles continuam na lista.",
                                                failed_ids.len()
                                            )
                                        }
                                    } else {
                                        "Sem permissão de Administrador para alterar o Registro. Abra o D4LETE como Administrador e tente novamente.".to_string()
                                    });
                                }
                            }
                            Err(e) => modal.error = Some(e),
                        }
                        let live: HashSet<String> =
                            modal.junk.iter().map(|j| j.id.clone()).collect();
                        modal.selected_junk.retain(|id| live.contains(id));
                        if finish && failed_ids.is_empty() {
                            modal.stage = UninstallStage::Done;
                        } else {
                            modal.stage = UninstallStage::ReviewJunkRegistry;
                        }
                    }
                }
                BgResult::RegEntryDeleted(id, res) => {
                    self.confirm_delete_reg_id = None;
                    match res {
                        Ok(()) => {
                            self.apps.retain(|a| a.id != id);
                            self.selected_apps.remove(&id);
                            if self.focused_app_id.as_deref() == Some(&id) {
                                self.focused_app_id = self.apps.first().map(|a| a.id.clone());
                            }
                            self.show_toast("Entrada removida do Registro.", false);
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                }
                BgResult::HunterResolved(key, res) => {
                    if key == self.hunter_last_query_key {
                        self.hunter_resolving = false;
                        match res {
                            Ok(resolved) => self.hunter_resolved = Some(resolved),
                            Err(e) => {
                                self.hunter_resolved = None;
                                self.show_toast(e, true);
                            }
                        }
                    }
                }
                BgResult::HunterFilePicked(p) => {
                    self.resolve_hunter_manual_path(&p);
                }
                BgResult::ToolsFolderPicked(p) => {
                    self.tools_folder_input = p.clone();
                    self.trigger_folder_junk_scan(p);
                }
                BgResult::ShortcutDeleted(res) => match res {
                    Ok(path) => {
                        self.show_toast("Atalho enviado para a Lixeira.", false);
                        if let Some(ref mut r) = self.hunter_resolved {
                            if r.shortcut_path == path {
                                r.shortcut_path.clear();
                            }
                        }
                    }
                    Err(e) => self.show_toast(e, true),
                },
                BgResult::RestorePointDone(res) => {
                    self.creating_restore_point = false;
                    match res {
                        Ok(()) => {
                            self.show_toast("Ponto de restauração criado com sucesso!", false)
                        }
                        Err(e) => self.show_toast(e, true),
                    }
                }
                BgResult::WinJunkScanned(res) => {
                    self.win_scanning = false;
                    self.progress = None;
                    match res {
                        Ok(items) => {
                            self.win_selected = items
                                .iter()
                                .filter(|i| i.default_checked)
                                .map(|i| i.id.clone())
                                .collect();
                            self.win_items = items;
                        }
                        Err(e) => self.show_toast(format!("Erro ao analisar Windows: {}", e), true),
                    }
                }
                BgResult::WinJunkCleaned(res) => {
                    self.win_cleaning = false;
                    self.progress = None;
                    match res {
                        Ok(summary) => {
                            self.win_last_result = Some(summary.clone());
                            self.show_toast(
                                format!(
                                    "Windows limpo: {} liberado(s)!",
                                    theme::format_bytes(summary.freed_bytes)
                                ),
                                false,
                            );
                            self.start_win_scan();
                        }
                        Err(e) => self.show_toast(format!("Erro ao limpar Windows: {}", e), true),
                    }
                }
                BgResult::BrowsersScanned(res) => {
                    self.browser_scanning = false;
                    self.progress = None;
                    match res {
                        Ok(items) => {
                            self.browser_selected = items
                                .iter()
                                .flat_map(|b| b.categories.iter())
                                .filter(|c| c.default_checked)
                                .map(|c| c.id.clone())
                                .collect();
                            self.browser_items = items;
                        }
                        Err(e) => {
                            self.show_toast(format!("Erro ao analisar navegadores: {}", e), true)
                        }
                    }
                }
                BgResult::BrowsersCleaned(res) => {
                    self.browser_cleaning = false;
                    self.progress = None;
                    match res {
                        Ok(summary) => {
                            self.browser_last_result = Some(summary.clone());
                            self.show_toast(
                                format!(
                                    "Navegadores limpos: {} liberado(s)!",
                                    theme::format_bytes(summary.freed_bytes)
                                ),
                                false,
                            );
                            self.start_browser_scan();
                        }
                        Err(e) => {
                            self.show_toast(format!("Erro ao limpar navegadores: {}", e), true)
                        }
                    }
                }
                BgResult::Toast(m, err) => self.show_toast(m, err),
            }
        }
    }

    fn filtered_apps(&self) -> Vec<AppEntry> {
        let q = self.app_search.trim().to_lowercase();
        let mut filtered: Vec<AppEntry> = self
            .apps
            .iter()
            .filter(|a| {
                let cat_ok = match self.app_filter {
                    AppFilter::All => true,
                    AppFilter::Desktop => a.category == "desktop" || a.category == "game",
                    AppFilter::Store => a.category == "store",
                    AppFilter::Game => a.category == "game",
                    AppFilter::Orphans => a.is_orphaned || !a.is_valid,
                };
                if !cat_ok {
                    return false;
                }
                if self.only_quiet && !a.quiet_possible {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                a.display_name.to_lowercase().contains(&q)
                    || a.publisher.to_lowercase().contains(&q)
                    || a.uninstaller_kind.to_lowercase().contains(&q)
                    || a.install_location.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        filtered.sort_by(|a, b| {
            let ord = match self.sort_by {
                SortBy::Name => a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()),
                SortBy::Size => a.estimated_size_bytes.cmp(&b.estimated_size_bytes),
                SortBy::Date => a.install_date.cmp(&b.install_date),
            };
            if self.sort_asc {
                ord
            } else {
                ord.reverse()
            }
        });
        filtered
    }

    pub(crate) fn stat_card(ui: &mut egui::Ui, width: f32, title: &str, value: &str, sub: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(width, 72.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().rect(
                rect,
                CornerRadius::same(11),
                theme::BG_PANEL,
                Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                StrokeKind::Inside,
            );
            let inner = rect.shrink2(vec2(13.0, 9.0));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::top_down(Align::Min)),
            );
            child.spacing_mut().item_spacing.y = 2.0;
            child.add(
                Label::new(
                    RichText::new(title)
                        .font(FontId::monospace(9.5))
                        .color(theme::TEXT_MUTED),
                )
                .truncate(),
            );
            child.add(
                Label::new(
                    RichText::new(value)
                        .size(18.5)
                        .strong()
                        .color(Color32::WHITE),
                )
                .truncate(),
            );
            child.add(
                Label::new(RichText::new(sub).size(10.5).color(theme::TEXT_SILVER)).truncate(),
            );
        }
    }

    pub(crate) fn search_box(
        ui: &mut egui::Ui,
        id_salt: &str,
        text: &mut String,
        width: f32,
        hint: &str,
    ) {
        Frame::NONE
            .fill(Color32::from_rgb(16, 16, 21))
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(9, 5))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    icons::draw_search(ui.painter(), icon_rect, theme::TEXT_MUTED);

                    let clear_space = if text.is_empty() { 0.0 } else { 20.0 };
                    let edit_w = (ui.available_width() - clear_space).max(50.0);
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .id_salt(id_salt)
                            .frame(false)
                            .desired_width(edit_w)
                            .hint_text(RichText::new(hint).size(12.0).color(theme::TEXT_MUTED)),
                    );

                    if !text.is_empty() {
                        let (x_rect, x_resp) =
                            ui.allocate_exact_size(vec2(15.0, 15.0), Sense::click());
                        let x_resp = x_resp.on_hover_cursor(CursorIcon::PointingHand);
                        let col = if x_resp.hovered() {
                            Color32::WHITE
                        } else {
                            theme::TEXT_MUTED
                        };
                        icons::draw_close_x(ui.painter(), x_rect, col);
                        if x_resp.clicked() {
                            text.clear();
                        }
                    }
                });
            });
    }

    fn render_storage_map(&mut self, ui: &mut egui::Ui, filtered: &[AppEntry]) {
        let mut ranked: Vec<&AppEntry> = filtered
            .iter()
            .filter(|a| a.estimated_size_bytes > 0)
            .collect();
        if ranked.is_empty() {
            return;
        }
        ranked.sort_by(|a, b| b.estimated_size_bytes.cmp(&a.estimated_size_bytes));
        let total_filtered_bytes: i64 = ranked.iter().map(|a| a.estimated_size_bytes).sum();
        if total_filtered_bytes <= 0 {
            return;
        }

        let palette = [
            Color32::from_rgb(235, 235, 244),
            Color32::from_rgb(52, 211, 153),
            Color32::from_rgb(96, 165, 250),
            Color32::from_rgb(251, 191, 36),
            Color32::from_rgb(167, 139, 250),
            Color32::from_rgb(148, 163, 184),
            Color32::from_rgb(100, 116, 139),
        ];

        let top_n: Vec<&AppEntry> = ranked.iter().copied().take(6).collect();
        let top_sum: i64 = top_n.iter().map(|a| a.estimated_size_bytes).sum();
        let rest_bytes = (total_filtered_bytes - top_sum).max(0);

        let mut clicked_id: Option<String> = None;

        Frame::NONE
            .fill(theme::BG_PANEL)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("MAPA DE ESPAÇO — MAIORES PROGRAMAS")
                                .font(FontId::monospace(9.5))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} visíveis", theme::format_bytes(total_filtered_bytes)))
                                    .font(FontId::monospace(10.0))
                                    .color(theme::TEXT_SILVER),
                            );
                        });
                    });
                    ui.add_space(4.0);

                    let bar_w = ui.available_width();
                    let (bar_rect, _) = ui.allocate_exact_size(vec2(bar_w, 12.0), Sense::hover());
                    ui.painter().rect_filled(bar_rect, CornerRadius::same(4), theme::BG_OBSIDIAN);

                    let mut cur_x = bar_rect.left();
                    for (i, app) in top_n.iter().enumerate() {
                        let frac = (app.estimated_size_bytes as f32 / total_filtered_bytes as f32).max(0.012);
                        let seg_w = (bar_w * frac).min(bar_rect.right() - cur_x);
                        if seg_w < 2.0 {
                            continue;
                        }
                        let seg_rect = Rect::from_min_size(
                            pos2(cur_x, bar_rect.top()),
                            vec2((seg_w - 1.5).max(2.0), 12.0),
                        );
                        let seg_resp = ui
                            .interact(seg_rect, ui.id().with(("treemap_seg", &app.id)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(format!(
                                "{}\n{} ({:.1}%)\nClique para inspecionar",
                                app.display_name,
                                theme::format_bytes(app.estimated_size_bytes),
                                (app.estimated_size_bytes as f64 / total_filtered_bytes as f64) * 100.0
                            ));
                        let col = palette[i % palette.len()];
                        ui.painter().rect_filled(seg_rect, CornerRadius::same(2), col);
                        if seg_resp.clicked() {
                            clicked_id = Some(app.id.clone());
                        }
                        cur_x += seg_w;
                    }

                    if rest_bytes > 0 && cur_x < bar_rect.right() - 2.0 {
                        let rem_rect = Rect::from_min_max(
                            pos2(cur_x, bar_rect.top()),
                            bar_rect.max,
                        );
                        ui.painter().rect_filled(
                            rem_rect,
                            CornerRadius::same(2),
                            Color32::from_rgb(44, 44, 56),
                        );
                    }

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (i, app) in top_n.iter().take(4).enumerate() {
                            let col = palette[i % palette.len()];
                            let (dot, _) = ui.allocate_exact_size(vec2(7.0, 12.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.2, col);
                            let short_name: String = app.display_name.chars().take(18).collect();
                            let lbl_resp = ui
                                .add(
                                    Label::new(
                                        RichText::new(format!(
                                            "{} ({})",
                                            short_name,
                                            theme::format_bytes(app.estimated_size_bytes)
                                        ))
                                        .size(10.0)
                                        .color(theme::TEXT_SILVER),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if lbl_resp.clicked() {
                                clicked_id = Some(app.id.clone());
                            }
                        }
                    });
                });
            });

        if let Some(id) = clicked_id {
            self.focused_app_id = Some(id);
        }
    }

    fn render_titlebar(&mut self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        egui::TopBottomPanel::top("titlebar")
            .exact_height(46.0)
            .frame(
                Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let brand_resp = ui
                        .horizontal(|ui| {
                            ui.image((self.app_icon_tex.id(), vec2(26.0, 26.0)));

                            ui.add_space(2.0);
                            ui.label(
                                RichText::new("D4LETE")
                                    .font(FontId::monospace(14.0))
                                    .strong()
                                    .color(Color32::WHITE),
                            );

                            if self.is_elevated {
                                ui.add_space(6.0);
                                Frame::NONE
                                    .fill(Color32::from_rgba_unmultiplied(52, 211, 153, 22))
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(52, 211, 153, 70),
                                    ))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("ADMIN")
                                                .font(FontId::monospace(9.5))
                                                .strong()
                                                .color(theme::ACCENT_EMERALD),
                                        );
                                    });
                            }
                        })
                        .response
                        .interact(Sense::click_and_drag());

                    if brand_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        if theme::icon_button(ui, vec2(32.0, 28.0), true, |p, r, c| {
                            icons::draw_close_x(p, r, c);
                        })
                        .on_hover_text("Fechar")
                        .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }

                        if theme::icon_button(ui, vec2(32.0, 28.0), false, |p, r, c| {
                            icons::draw_maximize(p, r, c, is_max);
                        })
                        .on_hover_text(if is_max { "Restaurar" } else { "Maximizar" })
                        .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                        }

                        if theme::icon_button(ui, vec2(32.0, 28.0), false, |p, r, c| {
                            icons::draw_minimize(p, r, c);
                        })
                        .on_hover_text("Minimizar")
                        .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        ui.add_space(6.0);

                        let (h_rect, h_resp) =
                            ui.allocate_exact_size(vec2(130.0, 30.0), Sense::click());
                        let h_resp = h_resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Ativa a mirinha flutuante para identificar e desinstalar qualquer app ou atalho na tela.");
                        if ui.is_rect_visible(h_rect) {
                            let bg = if h_resp.hovered() {
                                Color32::from_rgb(32, 32, 42)
                            } else {
                                Color32::from_rgb(20, 20, 26)
                            };
                            let border = if h_resp.hovered() {
                                Color32::WHITE
                            } else {
                                theme::BORDER_STRONG
                            };
                            ui.painter().rect(
                                h_rect,
                                CornerRadius::same(8),
                                bg,
                                Stroke::new(1.0_f32, border),
                                StrokeKind::Inside,
                            );
                            let ic_rect = Rect::from_center_size(
                                pos2(h_rect.left() + 17.0, h_rect.center().y),
                                vec2(14.0, 14.0),
                            );
                            icons::draw_crosshair(ui.painter(), ic_rect, Color32::WHITE);
                            ui.painter().text(
                                pos2(h_rect.left() + 30.0, h_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                "Modo de Caça",
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                        }
                        if h_resp.clicked() {
                            self.enter_hunter_mode(ctx);
                        }

                        let rem = ui.available_rect_before_wrap();
                        if rem.width() > 8.0 {
                            let drag_resp = ui.interact(
                                rem,
                                ui.id().with("titlebar_middle_drag"),
                                Sense::click_and_drag(),
                            );
                            if drag_resp.double_clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                            } else if drag_resp.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        }
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        let sidebar_w = if ctx.screen_rect().width() < 1080.0 {
            204.0
        } else {
            220.0
        };
        egui::SidePanel::left("sidebar")
            .exact_width(sidebar_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("NAVEGAÇÃO")
                            .font(FontId::monospace(9.5))
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(6.0);

                    let active_startups = self
                        .startup_items
                        .iter()
                        .filter(|i| (self.config.show_hidden_startup || i.in_task_manager) && !i.disabled)
                        .count();
                    let orphan_cnt = self
                        .apps
                        .iter()
                        .filter(|a| a.is_orphaned || !a.is_valid)
                        .count();

                    let nav = [
                        (Section::Programs, "Programas", Some(self.apps.len())),
                        (Section::Startup, "Inicialização", Some(active_startups)),
                        (Section::WinCleaner, "Limpar Windows", None),
                        (Section::Browsers, "Navegadores", None),
                        (Section::Hunter, "Modo de Caça", None),
                        (Section::Tools, "Ferramentas", None),
                        (Section::Settings, "Configurações", None),
                    ];

                    for (sec, label, count) in nav {
                        let active = self.section == sec;
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 38.0),
                            Sense::click(),
                        );
                        let nav_tip = match sec {
                            Section::Programs => "Lista todos os aplicativos instalados para desinstalação e limpeza.",
                            Section::Startup => "Gerencia programas, tarefas e serviços que iniciam com o Windows.",
                            Section::WinCleaner => "Limpa arquivos temporários, caches, logs e Lixeira do Windows.",
                            Section::Browsers => "Limpa cache, cookies, histórico e sessões dos navegadores instalados.",
                            Section::Hunter => "Identifica programas por janela, atalho (.lnk) ou caminho manual.",
                            Section::Tools => "Atalhos para utilitários do sistema, restauração e backups.",
                            Section::Settings => "Preferências de visibilidade, segurança e comportamento padrão.",
                        };
                        let resp = resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(nav_tip);

                        if ui.is_rect_visible(rect) {
                            let fill = if active {
                                Color32::from_rgb(28, 28, 36)
                            } else if resp.hovered() {
                                Color32::from_rgb(19, 19, 25)
                            } else {
                                Color32::TRANSPARENT
                            };
                            let stroke = if active {
                                Stroke::new(1.0_f32, theme::BORDER_STRONG)
                            } else {
                                Stroke::NONE
                            };
                            ui.painter().rect(
                                rect,
                                CornerRadius::same(9),
                                fill,
                                stroke,
                                StrokeKind::Inside,
                            );

                            let fg = if active || resp.hovered() {
                                Color32::WHITE
                            } else {
                                theme::TEXT_SILVER
                            };

                            let icon_rect = Rect::from_center_size(
                                pos2(rect.left() + 20.0, rect.center().y),
                                vec2(15.0, 15.0),
                            );
                            match sec {
                                Section::Programs => icons::draw_grid(ui.painter(), icon_rect, fg),
                                Section::Startup => icons::draw_bolt(ui.painter(), icon_rect, fg),
                                Section::WinCleaner => {
                                    icons::draw_spark(ui.painter(), icon_rect, fg)
                                }
                                Section::Browsers => icons::draw_globe(ui.painter(), icon_rect, fg),
                                Section::Hunter => icons::draw_crosshair(ui.painter(), icon_rect, fg),
                                Section::Tools => icons::draw_wrench(ui.painter(), icon_rect, fg),
                                Section::Settings => icons::draw_sliders(ui.painter(), icon_rect, fg),
                            }

                            ui.painter().text(
                                pos2(rect.left() + 36.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(13.0),
                                fg,
                            );

                            if let Some(c) = count {
                                let c_str = c.to_string();
                                let pill_w = (c_str.len() as f32 * 7.0 + 12.0).max(24.0);
                                let pill_rect = Rect::from_center_size(
                                    pos2(rect.right() - 10.0 - pill_w * 0.5, rect.center().y),
                                    vec2(pill_w, 19.0),
                                );
                                ui.painter().rect_filled(
                                    pill_rect,
                                    CornerRadius::same(6),
                                    if active {
                                        Color32::from_rgb(48, 48, 58)
                                    } else {
                                        theme::BG_CARD
                                    },
                                );
                                ui.painter().text(
                                    pill_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    c_str,
                                    FontId::monospace(10.0),
                                    if active { Color32::WHITE } else { theme::TEXT_MUTED },
                                );
                            }
                        }

                        if resp.clicked() {
                            self.section = sec;
                            if sec == Section::WinCleaner
                                && self.win_items.is_empty()
                                && !self.win_scanning
                            {
                                self.start_win_scan();
                            } else if sec == Section::Browsers
                                && self.browser_items.is_empty()
                                && !self.browser_scanning
                            {
                                self.start_browser_scan();
                            }
                        }
                        ui.add_space(2.0);
                    }

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("RESUMO DO SISTEMA")
                            .font(FontId::monospace(9.5))
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(6.0);

                    let total_size: i64 = self.apps.iter().map(|a| a.estimated_size_bytes.max(0)).sum();
                    let quiet_count = self.apps.iter().filter(|a| a.quiet_possible).count();

                    Frame::NONE
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Espaço ocupado")
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                );
                                ui.label(
                                    RichText::new(theme::format_bytes(total_size))
                                        .font(FontId::monospace(14.5))
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.add_space(7.0);
                                ui.separator();
                                ui.add_space(7.0);

                                let kv = [
                                    ("Modo silencioso", format!("{} apps", quiet_count), theme::TEXT_SILVER),
                                    (
                                        "Órfãos / inválidos",
                                        orphan_cnt.to_string(),
                                        if orphan_cnt > 0 { theme::ACCENT_AMBER } else { theme::TEXT_MUTED },
                                    ),
                                    (
                                        "Backup Registro",
                                        if self.config.backup_registry_by_default { "ON" } else { "OFF" }.into(),
                                        if self.config.backup_registry_by_default {
                                            theme::ACCENT_EMERALD
                                        } else {
                                            theme::TEXT_MUTED
                                        },
                                    ),
                                    (
                                        "Restauração auto",
                                        if self.config.auto_restore_point { "ON" } else { "OFF" }.into(),
                                        if self.config.auto_restore_point {
                                            theme::ACCENT_EMERALD
                                        } else {
                                            theme::TEXT_MUTED
                                        },
                                    ),
                                ];

                                for (k, v, c) in kv {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(k).size(10.8).color(theme::TEXT_MUTED));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(
                                                RichText::new(v)
                                                    .font(FontId::monospace(10.5))
                                                    .color(c),
                                            );
                                        });
                                    });
                                    ui.add_space(3.0);
                                }
                            });
                        });
                });

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    Frame::NONE
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("D4LETE")
                                        .font(FontId::monospace(11.0))
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.label(
                                    RichText::new("v2.1.3")
                                        .font(FontId::monospace(10.0))
                                        .color(theme::TEXT_MUTED),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 3.2, theme::ACCENT_EMERALD);
                                });
                            });
                        });
                });
            });
    }

    fn render_bulk_bar(&mut self, ctx: &egui::Context) {
        if self.section != Section::Programs || self.selected_apps.is_empty() {
            return;
        }

        egui::TopBottomPanel::bottom("programs_bulk_bar")
            .exact_height(54.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(13, 13, 17))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ctx, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let cnt_str = self.selected_apps.len().to_string();
                    let pill_w = (cnt_str.len() as f32 * 8.0 + 16.0).max(26.0);
                    let (pill_rect, _) = ui.allocate_exact_size(vec2(pill_w, 23.0), Sense::hover());
                    ui.painter().rect_filled(pill_rect, CornerRadius::same(6), theme::ACCENT_WHITE);
                    ui.painter().text(
                        pill_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        cnt_str,
                        FontId::monospace(11.5),
                        theme::BG_OBSIDIAN,
                    );

                    ui.label(
                        RichText::new("selecionado(s)")
                            .size(12.5)
                            .strong()
                            .color(Color32::WHITE),
                    );

                    ui.add_space(6.0);
                    let (sep_r, _) = ui.allocate_exact_size(vec2(1.0, 20.0), Sense::hover());
                    ui.painter().line_segment(
                        [sep_r.center_top(), sep_r.center_bottom()],
                        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                    );
                    ui.add_space(6.0);

                    theme::labeled_checkbox_tip(
                        ui,
                        &mut self.bulk_silent,
                        "Silencioso",
                        "Executa os desinstaladores em modo silencioso (sem janelas) quando houver suporte.",
                    );
                    ui.add_space(6.0);
                    theme::labeled_checkbox_tip(
                        ui,
                        &mut self.bulk_clean_junk,
                        "Limpar Sobras",
                        "Varre arquivos e registros residuais após desinstalar os itens selecionados.",
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let count = self.selected_apps.len();
                        if theme::primary_button(ui, &format!("Desinstalar ({})", count))
                            .on_hover_text("Abre a fila de desinstalação para todos os programas marcados.")
                            .clicked()
                        {
                            let targets: Vec<AppEntry> = self
                                .apps
                                .iter()
                                .filter(|a| self.selected_apps.contains(&a.id))
                                .cloned()
                                .collect();
                            self.open_uninstall_modal(targets, self.bulk_silent, self.bulk_clean_junk);
                        }
                        if theme::secondary_button(ui, "Sobras")
                            .on_hover_text("Varrer arquivos e registros residuais dos selecionados")
                            .clicked()
                        {
                            let ids: Vec<String> = self.selected_apps.iter().cloned().collect();
                            self.open_junk_only_modal(&format!("{} programa(s)", ids.len()));
                            self.start_junk_scan(ids);
                        }
                        if theme::secondary_button(ui, "Desmarcar")
                            .on_hover_text("Limpa a seleção atual de programas.")
                            .clicked()
                        {
                            self.selected_apps.clear();
                        }
                    });
                });
            });
    }

    fn render_program_inspector(&mut self, ctx: &egui::Context) {
        if self.section != Section::Programs {
            return;
        }

        let focused_app = self
            .focused_app_id
            .as_ref()
            .and_then(|id| self.apps.iter().find(|a| &a.id == id))
            .cloned();

        let inspector_w = if ctx.screen_rect().width() < 1080.0 {
            262.0
        } else {
            300.0
        };
        egui::SidePanel::right("program_inspector_panel")
            .exact_width(inspector_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    if let Some(app) = focused_app {
                        let tex = self.get_or_load_icon(ctx, &app.id, &app.icon_base64);
                        ui.horizontal(|ui| {
                            if let Some(t) = tex {
                                ui.image((t.id(), Vec2::splat(36.0)));
                            } else {
                                Frame::NONE
                                    .fill(theme::BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(8))
                                    .show(ui, |ui| {
                                        let (r, _) =
                                            ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                                        icons::draw_grid(
                                            ui.painter(),
                                            r.shrink(7.0),
                                            theme::TEXT_MUTED,
                                        );
                                    });
                            }
                            ui.vertical(|ui| {
                                ui.set_max_width(inspector_w - 78.0);
                                ui.add(
                                    Label::new(
                                        RichText::new(&app.display_name)
                                            .size(14.5)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .wrap(),
                                );
                                ui.add(
                                    Label::new(
                                        RichText::new(if app.publisher.is_empty() {
                                            "Fabricante desconhecido"
                                        } else {
                                            &app.publisher
                                        })
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                    )
                                    .truncate(),
                                );
                            });
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let arch = if app.is64_bit { "64-BIT" } else { "32-BIT" };
                            let (status_lbl, status_col) = if app.is_protected {
                                ("PROTEGIDO", theme::ACCENT_AMBER)
                            } else if app.is_orphaned || !app.is_valid {
                                ("ÓRFÃO / INVÁLIDO", theme::ACCENT_AMBER)
                            } else {
                                ("VÁLIDO", theme::ACCENT_EMERALD)
                            };
                            for (txt, col) in [(arch, theme::TEXT_SILVER), (status_lbl, status_col)] {
                                Frame::NONE
                                    .fill(theme::BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(txt).font(FontId::monospace(9.0)).color(col));
                                    });
                            }
                        });

                        ui.add_space(10.0);

                        // 2x2 Action Grid
                        ui.columns(2, |cols| {
                            cols[0].vertical_centered_justified(|ui| {
                                if theme::primary_button(ui, "Desinstalar")
                                    .on_hover_text("Abre a janela de desinstalação e limpeza de sobras deste programa.")
                                    .clicked()
                                {
                                    self.open_uninstall_modal(
                                        vec![app.clone()],
                                        self.config.default_silent,
                                        self.config.default_clean_junk,
                                    );
                                }
                                ui.add_space(4.0);
                                if theme::secondary_button(ui, "Varrer Sobras")
                                    .on_hover_text("Procura arquivos e chaves de Registro residuais ligados a este programa.")
                                    .clicked()
                                {
                                    self.open_junk_only_modal(&app.display_name);
                                    self.start_junk_scan(vec![app.id.clone()]);
                                }
                            });
                            cols[1].vertical_centered_justified(|ui| {
                                let quiet_btn = egui::Button::new(
                                    RichText::new("Silencioso").size(12.0).color(if app.quiet_possible {
                                        Color32::WHITE
                                    } else {
                                        theme::TEXT_MUTED
                                    }),
                                )
                                .corner_radius(CornerRadius::same(8));
                                if ui
                                    .add_enabled(app.quiet_possible, quiet_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(if app.quiet_possible {
                                        "Desinstala sem abrir janelas interativas do instalador."
                                    } else {
                                        "Este programa não informa suporte a modo silencioso."
                                    })
                                    .clicked()
                                {
                                    self.open_uninstall_modal(
                                        vec![app.clone()],
                                        true,
                                        self.config.default_clean_junk,
                                    );
                                }
                                ui.add_space(4.0);
                                let mod_btn = egui::Button::new(
                                    RichText::new("Modificar").size(12.0).color(if app.modify_possible {
                                        Color32::WHITE
                                    } else {
                                        theme::TEXT_MUTED
                                    }),
                                )
                                .corner_radius(CornerRadius::same(8));
                                if ui
                                    .add_enabled(app.modify_possible, mod_btn)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(if app.modify_possible {
                                        "Abre o assistente de reparo ou alteração de recursos do programa."
                                    } else {
                                        "Este programa não oferece opção de modificar/reparar."
                                    })
                                    .clicked()
                                {
                                    let b = Arc::clone(&self.bridge);
                                    let tx = self.bg_tx.clone();
                                    let id = app.id.clone();
                                    std::thread::spawn(move || {
                                        if let Err(e) = b.call("modify_app", json!({ "id": id })) {
                                            let _ = tx.send(BgResult::Toast(e, true));
                                        }
                                    });
                                }
                            });
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ScrollArea::vertical()
                            .id_salt("inspector_scroll_rich_v2")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    let installer_label = match app.uninstaller_kind.as_str() {
                                        "Unknown" | "" => "Padrão".to_string(),
                                        "Msiexec" => "MSI (Windows)".to_string(),
                                        "StoreApp" => "Microsoft Store".to_string(),
                                        "InnoSetup" => "Inno Setup".to_string(),
                                        other => other.to_string(),
                                    };
                                    let fields = [
                                        ("TAMANHO", theme::format_bytes(app.estimated_size_bytes)),
                                        ("INSTALADOR", installer_label),
                                        (
                                            "VERSÃO",
                                            if app.version.is_empty() {
                                                "—".into()
                                            } else {
                                                app.version.clone()
                                            },
                                        ),
                                        (
                                            "INSTALADO EM",
                                            app.install_date.clone().unwrap_or_else(|| "—".into()),
                                        ),
                                        (
                                            "INICIALIZAÇÃO",
                                            format!("{} entrada(s)", app.startup_count),
                                        ),
                                    ];

                                    for (k, v) in fields {
                                        Frame::NONE
                                            .fill(theme::BG_CARD)
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(10, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(k)
                                                            .font(FontId::monospace(9.5))
                                                            .color(theme::TEXT_MUTED),
                                                    );
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.set_max_width(150.0);
                                                            ui.add(
                                                                Label::new(
                                                                    RichText::new(&v)
                                                                        .font(FontId::monospace(10.8))
                                                                        .color(theme::TEXT_PRIMARY),
                                                                )
                                                                .truncate(),
                                                            )
                                                            .on_hover_text(v);
                                                        },
                                                    );
                                                });
                                            });
                                        ui.add_space(3.0);
                                    }

                                    // Interactive technical sections
                                    if !app.install_location.is_empty() {
                                        ui.add_space(7.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("LOCAL DE INSTALAÇÃO")
                                                    .font(FontId::monospace(9.5))
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                                    icons::draw_copy(p, r, c);
                                                })
                                                .on_hover_text("Copiar caminho")
                                                .clicked()
                                                {
                                                    ctx.copy_text(app.install_location.clone());
                                                    self.show_toast("Pasta copiada.", false);
                                                }
                                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                                    icons::draw_folder(p, r, c);
                                                })
                                                .on_hover_text("Abrir no Explorer")
                                                .clicked()
                                                {
                                                    let b = Arc::clone(&self.bridge);
                                                    let tx = self.bg_tx.clone();
                                                    let id = app.id.clone();
                                                    std::thread::spawn(move || {
                                                        if let Err(e) = b.call("open_install_location", json!({ "id": id })) {
                                                            let _ = tx.send(BgResult::Toast(e, true));
                                                        }
                                                    });
                                                }
                                            });
                                        });
                                        Frame::NONE
                                            .fill(theme::BG_OBSIDIAN)
                                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::same(7))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(&app.install_location)
                                                            .font(FontId::monospace(10.0))
                                                            .color(theme::TEXT_SILVER),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                    }

                                    if !app.registry_path.is_empty() {
                                        ui.add_space(7.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("CHAVE DO REGISTRO")
                                                    .font(FontId::monospace(9.5))
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                                    icons::draw_copy(p, r, c);
                                                })
                                                .on_hover_text("Copiar chave")
                                                .clicked()
                                                {
                                                    ctx.copy_text(app.registry_path.clone());
                                                    self.show_toast("Chave de registro copiada.", false);
                                                }
                                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                                    icons::draw_registry(p, r, c);
                                                })
                                                .on_hover_text("Abrir no Editor de Registro")
                                                .clicked()
                                                {
                                                    let b = Arc::clone(&self.bridge);
                                                    let tx = self.bg_tx.clone();
                                                    let id = app.id.clone();
                                                    std::thread::spawn(move || {
                                                        if let Err(e) = b.call("open_reg_key", json!({ "id": id })) {
                                                            let _ = tx.send(BgResult::Toast(e, true));
                                                        }
                                                    });
                                                }
                                            });
                                        });
                                        Frame::NONE
                                            .fill(theme::BG_OBSIDIAN)
                                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::same(7))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(&app.registry_path)
                                                            .font(FontId::monospace(9.8))
                                                            .color(theme::TEXT_SILVER),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                    }

                                    if !app.uninstall_string.is_empty() {
                                        ui.add_space(7.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("COMANDO DE DESINSTALAÇÃO")
                                                    .font(FontId::monospace(9.5))
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                                    icons::draw_copy(p, r, c);
                                                })
                                                .on_hover_text("Copiar comando")
                                                .clicked()
                                                {
                                                    ctx.copy_text(app.uninstall_string.clone());
                                                    self.show_toast("Comando copiado.", false);
                                                }
                                            });
                                        });
                                        Frame::NONE
                                            .fill(theme::BG_OBSIDIAN)
                                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::same(7))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(&app.uninstall_string)
                                                            .font(FontId::monospace(9.8))
                                                            .color(theme::TEXT_MUTED),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                    }

                                    // Maintenance: delete broken/orphan registry entry
                                    if !app.registry_path.is_empty() {
                                        ui.add_space(10.0);
                                        let confirming = self.confirm_delete_reg_id.as_deref() == Some(&app.id);
                                        if confirming {
                                            ui.horizontal(|ui| {
                                                if theme::danger_button(ui, "Confirmar Remoção da Chave")
                                                    .on_hover_text("Apaga definitivamente esta entrada da lista de programas do Registro.")
                                                    .clicked()
                                                {
                                                    let b = Arc::clone(&self.bridge);
                                                    let tx = self.bg_tx.clone();
                                                    let id = app.id.clone();
                                                    std::thread::spawn(move || {
                                                        let r = b.call("delete_reg_entry", json!({ "id": id })).map(|_| ());
                                                        let _ = tx.send(BgResult::RegEntryDeleted(id, r));
                                                    });
                                                }
                                                if theme::secondary_button(ui, "Cancelar")
                                                    .on_hover_text("Cancela a remoção da chave do Registro.")
                                                    .clicked()
                                                {
                                                    self.confirm_delete_reg_id = None;
                                                }
                                            });
                                        } else if theme::danger_button(ui, "Remover Entrada do Registro")
                                            .on_hover_text("Remove apenas o registro do desinstalador (útil para entradas órfãs).")
                                            .clicked()
                                        {
                                            self.confirm_delete_reg_id = Some(app.id.clone());
                                        }
                                    }
                                });
                            });
                    } else {
                        ui.label(
                            RichText::new("DETALHES DO PROGRAMA")
                                .font(FontId::monospace(10.0))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(
                                "Clique em qualquer programa da lista para inspecionar tamanho, pasta, chave no Registro e ações avançadas.",
                            )
                            .size(12.0)
                            .color(theme::TEXT_SILVER),
                        );
                    }
                });
            });
    }

    fn render_programs(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let total_size: i64 = self.apps.iter().map(|a| a.estimated_size_bytes.max(0)).sum();
        let desktop_cnt = self.apps.iter().filter(|a| a.category == "desktop").count();
        let store_cnt = self.apps.iter().filter(|a| a.category == "store").count();
        let game_cnt = self.apps.iter().filter(|a| a.category == "game").count();
        let normal_cnt = desktop_cnt + game_cnt;
        let orphan_cnt = self.apps.iter().filter(|a| a.is_orphaned || !a.is_valid).count();
        let visible_startups_total = self
            .startup_items
            .iter()
            .filter(|i| self.config.show_hidden_startup || i.in_task_manager)
            .count();
        let active_startups = self
            .startup_items
            .iter()
            .filter(|i| (self.config.show_hidden_startup || i.in_task_manager) && !i.disabled)
            .count();

        let filtered = self.filtered_apps();

        if self.modal.is_none() && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::A)) {
                for a in &filtered {
                    self.selected_apps.insert(a.id.clone());
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.selected_apps.clear();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F5)) && !self.apps_loading {
                self.refresh_apps();
            }
        }

        // Top 4 KPI Cards
        let avail_w = ui.available_width();
        let gap = 8.0_f32;
        let card_w = ((avail_w - gap * 3.0) / 4.0).max(110.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            Self::stat_card(
                ui,
                card_w,
                "PROGRAMAS",
                &self.apps.len().to_string(),
                &format!("{} normais • {} Windows", normal_cnt, store_cnt),
            );
            Self::stat_card(
                ui,
                card_w,
                "ESPAÇO OCUPADO",
                &theme::format_bytes(total_size),
                "Estimativa total",
            );
            Self::stat_card(
                ui,
                card_w,
                "LOJA & JOGOS",
                &(store_cnt + game_cnt).to_string(),
                &format!("{} Store • {} Jogos", store_cnt, game_cnt),
            );
            Self::stat_card(
                ui,
                card_w,
                "INICIALIZAÇÃO",
                &active_startups.to_string(),
                &format!("ativas de {}", visible_startups_total),
            );
        });

        ui.add_space(8.0);

        // Visual Space Map bar (fills top area with real interactive density!)
        self.render_storage_map(ui, &filtered);

        ui.add_space(8.0);

        // Responsive Filter Toolbar
        let narrow_center = avail_w < 600.0;
        let compact_toolbar = avail_w < 860.0;
        let show_date_col = avail_w >= 540.0;
        Frame::NONE
            .fill(theme::BG_PANEL)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let filters = [
                            (AppFilter::All, "Todos"),
                            (AppFilter::Desktop, "Desktop"),
                            (AppFilter::Store, "Windows"),
                            (AppFilter::Game, "Jogos"),
                            (AppFilter::Orphans, "Órfãos"),
                        ];
                        for (f, label) in filters {
                            let active = self.app_filter == f;
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .size(11.5)
                                    .strong()
                                    .color(if active {
                                        theme::BG_OBSIDIAN
                                    } else {
                                        theme::TEXT_SILVER
                                    }),
                            )
                            .fill(if active {
                                theme::ACCENT_WHITE
                            } else {
                                theme::BG_CARD
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active {
                                    Color32::WHITE
                                } else {
                                    theme::BORDER_SUBTLE
                                },
                            ))
                            .corner_radius(CornerRadius::same(7));
                            let f_tip = match f {
                                AppFilter::All => "Mostra todos os programas detectados.",
                                AppFilter::Desktop => "Filtra apenas programas tradicionais instalados no computador.",
                                AppFilter::Store => "Filtra apenas aplicativos do Windows / Microsoft Store.",
                                AppFilter::Game => "Filtra apenas jogos detectados (Steam, Epic, Xbox, etc.).",
                                AppFilter::Orphans => "Mostra apenas registros órfãos ou com instalador ausente.",
                            };
                            if ui
                                .add(btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(f_tip)
                                .clicked()
                            {
                                self.app_filter = f;
                            }
                        }

                        if !narrow_center {
                            ui.separator();

                            let mut sys = self.include_system;
                            if theme::labeled_checkbox_tip(
                                ui,
                                &mut sys,
                                "Sistema",
                                "Exibe também componentes internos e atualizações do Windows na lista.",
                            ) {
                                self.include_system = sys;
                                self.refresh_apps();
                            }
                            theme::labeled_checkbox_tip(
                                ui,
                                &mut self.only_quiet,
                                "Silenciosos",
                                "Filtra para mostrar apenas aplicativos que suportam desinstalação silenciosa.",
                            );
                        }

                        if !compact_toolbar {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                Self::render_programs_sort_and_search(self, ui, 165.0);
                            });
                        }
                    });

                    if narrow_center {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let mut sys = self.include_system;
                            if theme::labeled_checkbox_tip(
                                ui,
                                &mut sys,
                                "Sistema",
                                "Exibe também componentes internos e atualizações do Windows na lista.",
                            ) {
                                self.include_system = sys;
                                self.refresh_apps();
                            }
                            ui.add_space(8.0);
                            theme::labeled_checkbox_tip(
                                ui,
                                &mut self.only_quiet,
                                "Silenciosos",
                                "Filtra para mostrar apenas aplicativos que suportam desinstalação silenciosa.",
                            );
                        });
                    }

                    if compact_toolbar {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let search_w = (ui.available_width() - 270.0).clamp(80.0, 270.0);
                            Self::search_box(
                                ui,
                                "app_search_compact",
                                &mut self.app_search,
                                search_w,
                                "Buscar programa...",
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                Self::render_programs_sort_buttons(self, ui);
                            });
                        });
                    }
                });
            });

        ui.add_space(8.0);

        let visible_selected_count = filtered
            .iter()
            .filter(|a| self.selected_apps.contains(&a.id))
            .count();
        let all_visible_selected = !filtered.is_empty() && visible_selected_count == filtered.len();
        let select_all_state = if all_visible_selected {
            theme::CheckState::Checked
        } else if visible_selected_count > 0 {
            theme::CheckState::Indeterminate
        } else {
            theme::CheckState::Unchecked
        };

        // Program Table Panel
        Frame::NONE
            .fill(theme::BG_PANEL)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());

                ui.vertical(|ui| {
                    // Header bar with Select All + Invert + Columns
                    Frame::NONE
                        .fill(theme::BG_CARD)
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let tri_resp = theme::tri_checkbox(ui, select_all_state);
                                let toggle_all_lbl = if all_visible_selected {
                                    "Desmarcar Tudo"
                                } else {
                                    "Selecionar Tudo"
                                };
                                let lbl_resp = ui
                                    .add(
                                        Label::new(
                                            RichText::new(toggle_all_lbl)
                                                .size(11.5)
                                                .strong()
                                                .color(if visible_selected_count > 0 {
                                                    Color32::WHITE
                                                } else {
                                                    theme::TEXT_SILVER
                                                }),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);

                                if (tri_resp.clicked() || lbl_resp.clicked()) && !filtered.is_empty()
                                {
                                    if all_visible_selected {
                                        for a in &filtered {
                                            self.selected_apps.remove(&a.id);
                                        }
                                    } else {
                                        for a in &filtered {
                                            self.selected_apps.insert(a.id.clone());
                                        }
                                    }
                                }

                                let inv_resp = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Inverter")
                                                .size(10.5)
                                                .color(theme::TEXT_SILVER),
                                        )
                                        .fill(Color32::from_rgb(24, 24, 32))
                                        .corner_radius(CornerRadius::same(5)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if inv_resp.clicked() && !filtered.is_empty() {
                                    for a in &filtered {
                                        if self.selected_apps.contains(&a.id) {
                                            self.selected_apps.remove(&a.id);
                                        } else {
                                            self.selected_apps.insert(a.id.clone());
                                        }
                                    }
                                }

                                ui.label(
                                    RichText::new(format!("• {} itens", filtered.len()))
                                        .font(FontId::monospace(10.0))
                                        .color(theme::TEXT_MUTED),
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.add_space(54.0);
                                    ui.allocate_ui_with_layout(
                                        vec2(64.0, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new("TAMANHO")
                                                    .font(FontId::monospace(9.5))
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        vec2(44.0, 16.0),
                                        Layout::centered_and_justified(egui::Direction::LeftToRight),
                                        |ui| {
                                            ui.label(
                                                RichText::new("TIPO")
                                                    .font(FontId::monospace(9.5))
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        },
                                    );
                                    if show_date_col {
                                        ui.allocate_ui_with_layout(
                                            vec2(72.0, 16.0),
                                            Layout::centered_and_justified(egui::Direction::LeftToRight),
                                            |ui| {
                                                ui.label(
                                                    RichText::new("INSTALADO")
                                                        .font(FontId::monospace(9.5))
                                                        .color(theme::TEXT_MUTED),
                                                );
                                            },
                                        );
                                    }
                                });
                            });
                        });

                    ui.add_space(4.0);

                    if self.apps_loading && self.apps.is_empty() {
                        ui.add_space(80.0);
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.add_space(10.0);
                            let msg = self
                                .progress
                                .as_ref()
                                .map(|p| p.message.as_str())
                                .unwrap_or("Escaneando programas instalados...");
                            ui.label(RichText::new(msg).size(13.0).color(theme::TEXT_SILVER));
                        });
                    } else if let Some(ref err) = self.apps_error.clone() {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Falha ao listar programas")
                                    .strong()
                                    .color(theme::ACCENT_RED),
                            );
                            ui.add_space(4.0);
                            ui.label(RichText::new(err).size(11.5).color(theme::TEXT_SILVER));
                            ui.add_space(10.0);
                            if theme::primary_button(ui, "Tentar Novamente").clicked() {
                                self.refresh_apps();
                            }
                        });
                    } else if filtered.is_empty() {
                        ui.add_space(80.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Nenhum programa encontrado para este filtro.")
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                    } else {
                        let mut quick_uninstall: Option<(AppEntry, bool)> = None;
                        let mut quick_scan_junk: Option<AppEntry> = None;
                        let mut quick_modify: Option<String> = None;
                        let mut quick_open_loc: Option<String> = None;
                        let mut quick_open_reg: Option<String> = None;
                        let mut quick_del_reg: Option<String> = None;
                        let mut quick_copy: Option<(String, &'static str)> = None;
                        let mut newly_focused: Option<String> = None;

                        ScrollArea::vertical()
                            .id_salt("programs_scroll_v5")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;

                                    for (idx, app) in filtered.iter().enumerate() {
                                        let is_checked = self.selected_apps.contains(&app.id);
                                        let is_focused =
                                            self.focused_app_id.as_deref() == Some(&app.id);
                                        let row_bg = if is_checked {
                                            Color32::from_rgb(26, 26, 35)
                                        } else if is_focused {
                                            theme::BG_SELECTED
                                        } else if idx % 2 == 1 {
                                            Color32::from_rgb(13, 13, 17)
                                        } else {
                                            Color32::TRANSPARENT
                                        };

                                        let tex =
                                            self.get_or_load_icon(ctx, &app.id, &app.icon_base64);

                                        Frame::NONE
                                            .fill(row_bg)
                                            .stroke(if is_checked {
                                                Stroke::new(1.0_f32, Color32::from_rgb(92, 92, 110))
                                            } else if is_focused {
                                                Stroke::new(1.0_f32, theme::BORDER_STRONG)
                                            } else {
                                                Stroke::NONE
                                            })
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(10, 6))
                                            .show(ui, |ui| {
                                                let row_w = ui.available_width();
                                                ui.allocate_ui_with_layout(
                                                    vec2(row_w, 34.0),
                                                    Layout::left_to_right(Align::Center),
                                                    |ui| {
                                                        // 1. Checkbox
                                                        let mut chk = is_checked;
                                                        if theme::checkbox(ui, &mut chk) {
                                                            if chk {
                                                                self.selected_apps
                                                                    .insert(app.id.clone());
                                                            } else {
                                                                self.selected_apps.remove(&app.id);
                                                            }
                                                        }

                                                        // 2. Clickable Icon + Name + Publisher + Context Menu
                                                        let right_cols_reserve = if show_date_col { 294.0_f32 } else { 216.0_f32 };
                                                        let mid_w = (ui.available_width()
                                                            - right_cols_reserve)
                                                            .max(85.0);

                                                        let (mid_rect, mid_resp) = ui
                                                            .allocate_exact_size(
                                                                vec2(mid_w, 34.0),
                                                                Sense::click(),
                                                            );
                                                        let mid_resp = mid_resp.on_hover_cursor(
                                                            CursorIcon::PointingHand,
                                                        );

                                                        if ui.is_rect_visible(mid_rect) {
                                                            let icon_rect = Rect::from_center_size(
                                                                pos2(
                                                                    mid_rect.left() + 12.0,
                                                                    mid_rect.center().y,
                                                                ),
                                                                vec2(22.0, 22.0),
                                                            );
                                                            if let Some(t) = tex {
                                                                ui.painter().image(
                                                                    t.id(),
                                                                    icon_rect,
                                                                    Rect::from_min_max(
                                                                        pos2(0.0, 0.0),
                                                                        pos2(1.0, 1.0),
                                                                    ),
                                                                    Color32::WHITE,
                                                                );
                                                            } else {
                                                                ui.painter().rect(
                                                                    icon_rect,
                                                                    CornerRadius::same(5),
                                                                    theme::BG_CARD,
                                                                    Stroke::new(
                                                                        1.0_f32,
                                                                        theme::BORDER_SUBTLE,
                                                                    ),
                                                                    StrokeKind::Inside,
                                                                );
                                                                icons::draw_grid(
                                                                    ui.painter(),
                                                                    icon_rect.shrink(4.5),
                                                                    theme::TEXT_MUTED,
                                                                );
                                                            }

                                                            let text_rect = Rect::from_min_max(
                                                                pos2(
                                                                    mid_rect.left() + 31.0,
                                                                    mid_rect.top(),
                                                                ),
                                                                mid_rect.max,
                                                            );
                                                            let mut text_ui = ui.new_child(
                                                                egui::UiBuilder::new()
                                                                    .max_rect(text_rect)
                                                                    .layout(Layout::top_down(
                                                                        Align::Min,
                                                                    )),
                                                            );
                                                            text_ui.spacing_mut().item_spacing.y =
                                                                1.0;

                                                            let title_str = if app.version.is_empty()
                                                                || app
                                                                    .display_name
                                                                    .contains(&app.version)
                                                            {
                                                                app.display_name.clone()
                                                            } else {
                                                                format!(
                                                                    "{}  v{}",
                                                                    app.display_name, app.version
                                                                )
                                                            };
                                                            text_ui.add(
                                                                Label::new(
                                                                    RichText::new(title_str)
                                                                        .size(12.5)
                                                                        .strong()
                                                                        .color(Color32::WHITE),
                                                                )
                                                                .truncate(),
                                                            );

                                                            let pub_name = if app.publisher.is_empty() {
                                                                "Fabricante desconhecido"
                                                            } else {
                                                                &app.publisher
                                                            };
                                                            let arch_tag = if app.is64_bit { "64-bit" } else { "32-bit" };
                                                            let mut sub_line = format!("{} • {}", pub_name, arch_tag);
                                                            if app.is_orphaned || !app.is_valid {
                                                                sub_line.push_str(" • ÓRFÃO");
                                                            }
                                                            text_ui.add(
                                                                Label::new(
                                                                    RichText::new(sub_line)
                                                                        .size(10.5)
                                                                        .color(if app.is_orphaned || !app.is_valid {
                                                                            theme::ACCENT_AMBER
                                                                        } else {
                                                                            theme::TEXT_MUTED
                                                                        }),
                                                                )
                                                                .truncate(),
                                                            );
                                                        }

                                                        if mid_resp.double_clicked() {
                                                            newly_focused = Some(app.id.clone());
                                                            quick_uninstall = Some((app.clone(), self.config.default_silent));
                                                        } else if mid_resp.clicked() {
                                                            newly_focused = Some(app.id.clone());
                                                        }

                                                        mid_resp.context_menu(|ui| {
                                                            if ui.button("Desinstalar...").clicked() {
                                                                quick_uninstall = Some((app.clone(), self.config.default_silent));
                                                                ui.close_menu();
                                                            }
                                                            if app.quiet_possible
                                                                && ui.button("Desinstalar Silencioso").clicked()
                                                            {
                                                                quick_uninstall = Some((app.clone(), true));
                                                                ui.close_menu();
                                                            }
                                                            if app.modify_possible
                                                                && ui.button("Modificar / Reparar").clicked()
                                                            {
                                                                quick_modify = Some(app.id.clone());
                                                                ui.close_menu();
                                                            }
                                                            if ui.button("Varrer Sobras (Arquivos e Registro)").clicked() {
                                                                quick_scan_junk = Some(app.clone());
                                                                ui.close_menu();
                                                            }
                                                            ui.separator();
                                                            if !app.install_location.is_empty()
                                                                && ui.button("Abrir Pasta no Explorer").clicked()
                                                            {
                                                                quick_open_loc = Some(app.id.clone());
                                                                ui.close_menu();
                                                            }
                                                            if !app.registry_path.is_empty()
                                                                && ui.button("Abrir no Editor de Registro").clicked()
                                                            {
                                                                quick_open_reg = Some(app.id.clone());
                                                                ui.close_menu();
                                                            }
                                                            if !app.uninstall_string.is_empty()
                                                                && ui.button("Copiar Comando de Desinstalação").clicked()
                                                            {
                                                                quick_copy = Some((app.uninstall_string.clone(), "Comando copiado."));
                                                                ui.close_menu();
                                                            }
                                                            if !app.registry_path.is_empty() {
                                                                ui.separator();
                                                                if ui.button("Remover Entrada do Registro").clicked() {
                                                                    quick_del_reg = Some(app.id.clone());
                                                                    ui.close_menu();
                                                                }
                                                            }
                                                        });

                                                        // 3. Right columns: Trash, Scan Junk, Size, Type badge, Date, Quiet bolt
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                ui.spacing_mut().item_spacing.x = 5.0;

                                                                if theme::icon_button(
                                                                    ui,
                                                                    vec2(24.0, 24.0),
                                                                    true,
                                                                    |p, r, c| {
                                                                        icons::draw_trash(
                                                                            p,
                                                                            r,
                                                                            if c == Color32::WHITE {
                                                                                Color32::WHITE
                                                                            } else {
                                                                                theme::ACCENT_RED
                                                                            },
                                                                        );
                                                                    },
                                                                )
                                                                .on_hover_text("Desinstalar")
                                                                .clicked()
                                                                {
                                                                    quick_uninstall = Some((
                                                                        app.clone(),
                                                                        self.config.default_silent,
                                                                    ));
                                                                }

                                                                if theme::icon_button(
                                                                    ui,
                                                                    vec2(24.0, 24.0),
                                                                    false,
                                                                    |p, r, c| icons::draw_spark(p, r, c),
                                                                )
                                                                .on_hover_text("Varrer sobras deste programa")
                                                                .clicked()
                                                                {
                                                                    quick_scan_junk = Some(app.clone());
                                                                }

                                                                ui.allocate_ui_with_layout(
                                                                    vec2(64.0, 22.0),
                                                                    Layout::right_to_left(
                                                                        Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.label(
                                                                            RichText::new(
                                                                                theme::format_bytes(
                                                                                    app.estimated_size_bytes,
                                                                                ),
                                                                            )
                                                                            .font(FontId::monospace(
                                                                                10.8,
                                                                            ))
                                                                            .color(theme::TEXT_SILVER),
                                                                        );
                                                                    },
                                                                );

                                                                let badge = match app.category.as_str() {
                                                                    "store" => "STORE",
                                                                    "game" => "JOGO",
                                                                    "system" => "SIS",
                                                                    _ => "APP",
                                                                };
                                                                let (b_pill, _) = ui.allocate_exact_size(
                                                                    vec2(44.0, 19.0),
                                                                    Sense::hover(),
                                                                );
                                                                ui.painter().rect(
                                                                    b_pill,
                                                                    CornerRadius::same(5),
                                                                    theme::BG_CARD,
                                                                    Stroke::new(
                                                                        1.0_f32,
                                                                        theme::BORDER_SUBTLE,
                                                                    ),
                                                                    StrokeKind::Inside,
                                                                );
                                                                ui.painter().text(
                                                                    b_pill.center(),
                                                                    egui::Align2::CENTER_CENTER,
                                                                    badge,
                                                                    FontId::monospace(9.0),
                                                                    theme::TEXT_SILVER,
                                                                );

                                                                if show_date_col {
                                                                    ui.allocate_ui_with_layout(
                                                                        vec2(72.0, 20.0),
                                                                        Layout::centered_and_justified(
                                                                            egui::Direction::LeftToRight,
                                                                        ),
                                                                        |ui| {
                                                                            ui.label(
                                                                                RichText::new(
                                                                                    app.install_date
                                                                                        .as_deref()
                                                                                        .unwrap_or("—"),
                                                                                )
                                                                                .font(FontId::monospace(10.0))
                                                                                .color(theme::TEXT_MUTED),
                                                                            );
                                                                        },
                                                                    );
                                                                }

                                                                if app.quiet_possible {
                                                                    let (b_rect, b_resp) = ui
                                                                        .allocate_exact_size(
                                                                            vec2(14.0, 14.0),
                                                                            Sense::hover(),
                                                                        );
                                                                    icons::draw_bolt(
                                                                        ui.painter(),
                                                                        b_rect,
                                                                        theme::TEXT_SILVER,
                                                                    );
                                                                    b_resp.on_hover_text(
                                                                        "Suporta modo silencioso",
                                                                    );
                                                                }
                                                            },
                                                        );
                                                    },
                                                );
                                            });
                                    }
                                });
                            });

                        if let Some(fid) = newly_focused {
                            self.focused_app_id = Some(fid);
                            self.confirm_delete_reg_id = None;
                        }
                        if let Some((target, silent)) = quick_uninstall {
                            self.open_uninstall_modal(
                                vec![target],
                                silent,
                                self.config.default_clean_junk,
                            );
                        }
                        if let Some(target) = quick_scan_junk {
                            self.open_junk_only_modal(&target.display_name);
                            self.start_junk_scan(vec![target.id]);
                        }
                        if let Some(id) = quick_modify {
                            let b = Arc::clone(&self.bridge);
                            let tx = self.bg_tx.clone();
                            std::thread::spawn(move || {
                                if let Err(e) = b.call("modify_app", json!({ "id": id })) {
                                    let _ = tx.send(BgResult::Toast(e, true));
                                }
                            });
                        }
                        if let Some(id) = quick_open_loc {
                            let b = Arc::clone(&self.bridge);
                            let tx = self.bg_tx.clone();
                            std::thread::spawn(move || {
                                if let Err(e) = b.call("open_install_location", json!({ "id": id })) {
                                    let _ = tx.send(BgResult::Toast(e, true));
                                }
                            });
                        }
                        if let Some(id) = quick_open_reg {
                            let b = Arc::clone(&self.bridge);
                            let tx = self.bg_tx.clone();
                            std::thread::spawn(move || {
                                if let Err(e) = b.call("open_reg_key", json!({ "id": id })) {
                                    let _ = tx.send(BgResult::Toast(e, true));
                                }
                            });
                        }
                        if let Some(id) = quick_del_reg {
                            let b = Arc::clone(&self.bridge);
                            let tx = self.bg_tx.clone();
                            std::thread::spawn(move || {
                                let r = b.call("delete_reg_entry", json!({ "id": id })).map(|_| ());
                                let _ = tx.send(BgResult::RegEntryDeleted(id, r));
                            });
                        }
                        if let Some((txt, msg)) = quick_copy {
                            ctx.copy_text(txt);
                            self.show_toast(msg, false);
                        }
                    }
                });
            });
    }

    fn render_programs_sort_buttons(&mut self, ui: &mut egui::Ui) {
        let refresh_resp = theme::icon_button(ui, vec2(28.0, 28.0), false, |p, r, c| {
            icons::draw_refresh(p, r, c);
        })
        .on_hover_text("Atualizar lista (F5)");
        if refresh_resp.clicked() && !self.apps_loading {
            self.refresh_apps();
        }

        for (s, label) in [
            (SortBy::Date, "Data"),
            (SortBy::Size, "Tamanho"),
            (SortBy::Name, "Nome"),
        ] {
            let active = self.sort_by == s;
            let arrow = if active {
                if self.sort_asc {
                    " ^"
                } else {
                    " v"
                }
            } else {
                ""
            };
            let text = format!("{}{}", label, arrow);
            if ui
                .selectable_label(active, RichText::new(text).size(11.5))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                if self.sort_by == s {
                    self.sort_asc = !self.sort_asc;
                } else {
                    self.sort_by = s;
                    self.sort_asc = s == SortBy::Name;
                }
            }
        }
    }

    fn render_programs_sort_and_search(&mut self, ui: &mut egui::Ui, search_w: f32) {
        self.render_programs_sort_buttons(ui);
        ui.add_space(4.0);
        Self::search_box(
            ui,
            "app_search_wide",
            &mut self.app_search,
            search_w,
            "Buscar programa...",
        );
    }

    fn settings_toggle_row(
        ui: &mut egui::Ui,
        desc_w: f32,
        title: &str,
        desc: &str,
        val: &mut bool,
        changed: &mut bool,
    ) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(desc_w);
                ui.label(RichText::new(title).size(13.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(desc).size(11.5).color(theme::TEXT_MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::toggle_switch(ui, *val).on_hover_text(desc).clicked() {
                    *val = !*val;
                    *changed = true;
                }
            });
        });
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.label(RichText::new("Configurações").size(20.0).strong().color(Color32::WHITE));
            ui.label(
                RichText::new(
                    "Personalize segurança, limpeza em 2 etapas, restauração do sistema e escopo da lista.",
                )
                .size(12.0)
                .color(theme::TEXT_MUTED),
            );
            ui.add_space(10.0);

            ScrollArea::vertical()
                .id_salt("settings_scroll_v3")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        let mut changed = false;

                        ui.label(
                            RichText::new("INICIALIZAÇÃO DO WINDOWS")
                                .font(FontId::monospace(10.0))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);

                        Frame::NONE
                            .fill(theme::BG_PANEL)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let desc_w = (ui.available_width() - 90.0).max(200.0);
                                Self::settings_toggle_row(
                                    ui,
                                    desc_w,
                                    "Mostrar itens ocultos na Inicialização (fora do Gerenciador de Tarefas)",
                                    "Por padrão, exibe apenas os aplicativos da aba 'Aplicativos de inicialização' do Gerenciador de Tarefas. Ative para ver também Tarefas Agendadas e Serviços em segundo plano.",
                                    &mut self.config.show_hidden_startup,
                                    &mut changed,
                                );
                            });

                        ui.add_space(12.0);

                        ui.label(
                            RichText::new("SEGURANÇA E RESTAURAÇÃO")
                                .font(FontId::monospace(10.0))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);

                        Frame::NONE
                            .fill(theme::BG_PANEL)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let desc_w = (ui.available_width() - 160.0).max(200.0);
                                ui.vertical(|ui| {
                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Ponto de Restauração Automático",
                                        "Opcional: cria um ponto de restauração do Windows automaticamente antes de desinstalar (requer Administrador).",
                                        &mut self.config.auto_restore_point,
                                        &mut changed,
                                    );
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Backup automático do Registro (.reg)",
                                        "Exporta chaves do Registro para Documentos\\D4LETE Backups antes de remover entradas residuais.",
                                        &mut self.config.backup_registry_by_default,
                                        &mut changed,
                                    );
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Enviar arquivos removidos para a Lixeira",
                                        "Envia arquivos e pastas limpos na Etapa 1 para a Lixeira em vez de excluir permanentemente.",
                                        &mut self.config.send_to_recycle_bin,
                                        &mut changed,
                                    );
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_max_width(desc_w);
                                            ui.label(
                                                RichText::new("Criar Ponto de Restauração Manual")
                                                    .size(13.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            );
                                            ui.label(
                                                RichText::new("Salva o estado atual do sistema agora mesmo.")
                                                    .size(11.5)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if self.creating_restore_point {
                                                ui.spinner();
                                            } else if theme::primary_button(ui, "Criar Ponto Agora")
                                                .on_hover_text("Cria imediatamente um Ponto de Restauração do Windows para segurança.")
                                                .clicked()
                                            {
                                                self.create_manual_restore_point();
                                            }
                                        });
                                    });
                                });
                            });

                        ui.add_space(12.0);

                        ui.label(
                            RichText::new("PADRÕES DE DESINSTALAÇÃO E LIMPEZA")
                                .font(FontId::monospace(10.0))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);

                        Frame::NONE
                            .fill(theme::BG_PANEL)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let desc_w = (ui.available_width() - 90.0).max(200.0);
                                ui.vertical(|ui| {
                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Varrer e limpar sobras em 2 etapas por padrão",
                                        "Procura arquivos restantes (Etapa 1) e entradas do Registro (Etapa 2) após desinstalar.",
                                        &mut self.config.default_clean_junk,
                                        &mut changed,
                                    );
                                    if changed {
                                        self.bulk_clean_junk = self.config.default_clean_junk;
                                    }

                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    let before_silent = self.config.default_silent;
                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Modo Silencioso por padrão",
                                        "Prefere desinstalação automática sem janelas quando suportada.",
                                        &mut self.config.default_silent,
                                        &mut changed,
                                    );
                                    if self.config.default_silent != before_silent {
                                        self.bulk_silent = self.config.default_silent;
                                    }

                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Ordenação inteligente na fila de remoção",
                                        "Executa desinstaladores complexos antes de limpezas simples e prioriza pacotes MSI.",
                                        &mut self.config.intelligent_sort_by_default,
                                        &mut changed,
                                    );

                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Tentar modo normal se silencioso falhar",
                                        "Abre automaticamente o desinstalador interativo caso o comando silencioso falhe.",
                                        &mut self.config.retry_failed_quiet,
                                        &mut changed,
                                    );

                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_max_width(desc_w);
                                            ui.label(
                                                RichText::new("Modo de limpeza padrão")
                                                    .size(13.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            );
                                            ui.label(
                                                RichText::new(
                                                    "Define quais sobras aparecem e vêm marcadas após a desinstalação.",
                                                )
                                                .size(11.5)
                                                .color(theme::TEXT_MUTED),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            for mode in [
                                                JunkCleanMode::Avancado,
                                                JunkCleanMode::Moderado,
                                                JunkCleanMode::Seguro,
                                            ] {
                                                if theme::labeled_radio(
                                                    ui,
                                                    self.config.default_clean_mode == mode,
                                                    mode.accent(),
                                                    mode.label(),
                                                )
                                                .on_hover_text(mode.long_desc())
                                                .clicked()
                                                {
                                                    self.config.default_clean_mode = mode;
                                                    changed = true;
                                                }
                                            }
                                        });
                                    });
                                });
                            });

                        ui.add_space(12.0);

                        ui.label(
                            RichText::new("ESCOPO DA LISTA DE PROGRAMAS")
                                .font(FontId::monospace(10.0))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);

                        Frame::NONE
                            .fill(theme::BG_PANEL)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let desc_w = (ui.available_width() - 90.0).max(200.0);
                                let mut scope_changed = false;
                                ui.vertical(|ui| {
                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Exibir componentes do sistema ao abrir",
                                        "Inclui componentes internos na lista principal.",
                                        &mut self.config.show_system_by_default,
                                        &mut scope_changed,
                                    );
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);
                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Incluir Recursos do Windows",
                                        "Lista recursos opcionais do sistema na aba Programas.",
                                        &mut self.config.scan_win_features,
                                        &mut scope_changed,
                                    );
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(10.0);
                                    Self::settings_toggle_row(
                                        ui,
                                        desc_w,
                                        "Incluir Atualizações do Windows",
                                        "Lista pacotes KB e atualizações instaladas.",
                                        &mut self.config.scan_win_updates,
                                        &mut scope_changed,
                                    );
                                });
                                if scope_changed {
                                    self.include_system = self.config.show_system_by_default;
                                    changed = true;
                                    self.refresh_apps();
                                }
                            });

                        ui.add_space(12.0);

                        ui.label(
                            RichText::new("ATALHOS DE TECLADO")
                                .font(FontId::monospace(10.0))
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);

                        Frame::NONE
                            .fill(theme::BG_PANEL)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let shortcuts = [
                                    ("Ctrl + A", "Selecionar todos os programas visíveis"),
                                    ("Esc", "Limpar seleção atual / sair do Modo de Caça"),
                                    ("F5", "Atualizar lista de programas"),
                                    ("Arrastar Mira", "Aponte sobre janela ou atalho e solte para analisar"),
                                ];
                                ui.vertical(|ui| {
                                    for (k, desc) in shortcuts {
                                        ui.horizontal(|ui| {
                                            Frame::NONE
                                                .fill(theme::BG_CARD)
                                                .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                                                .corner_radius(CornerRadius::same(5))
                                                .inner_margin(Margin::symmetric(8, 3))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(92.0);
                                                    ui.label(
                                                        RichText::new(k)
                                                            .font(FontId::monospace(10.5))
                                                            .strong()
                                                            .color(Color32::WHITE),
                                                    );
                                                });
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new(desc)
                                                    .size(12.0)
                                                    .color(theme::TEXT_SILVER),
                                            );
                                        });
                                        ui.add_space(4.0);
                                    }
                                });
                            });

                        if changed {
                            self.config.save();
                            self.show_toast("Configurações salvas.", false);
                        }
                    });
                });
        });
    }

    fn request_audit_shot(&mut self, ctx: &egui::Context, filename: &str) {
        if let Some(ref mut a) = self.audit {
            a.pending_name = filename.to_string();
            a.waiting_shot = true;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
    }

    fn advance_audit_step(&mut self, delay_ms: u64) {
        if let Some(ref mut a) = self.audit {
            a.step += 1;
            a.step_ready_at = Instant::now() + Duration::from_millis(delay_ms);
        }
    }

    fn seed_audit_junk(&mut self) {
        if let Some(ref mut m) = self.modal {
            m.junk = vec![
                JunkItem {
                    id: "f1".into(),
                    name: r"C:\Program Files\ExampleApplication\Cache\ShaderCache".into(),
                    category: "Pasta de Instalação".into(),
                    kind: "folder".into(),
                    sub_kind: "folder".into(),
                    confidence: "VeryGood".into(),
                    confidence_raw: 8,
                    confidence_reasons: vec!["+4: Conexão explícita".into(), "+4: Nome corresponde".into()],
                    size_bytes: 145_200_000,
                    modified: "04/12/2026 18:42".into(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "f2".into(),
                    name: r"C:\Users\Daniel\AppData\Roaming\ExampleApplication\settings.json".into(),
                    category: "AppData".into(),
                    kind: "file".into(),
                    sub_kind: "file".into(),
                    confidence: "Good".into(),
                    confidence_raw: 4,
                    confidence_reasons: vec!["+4: Criador correspondente".into()],
                    size_bytes: 28_400,
                    modified: "08/12/2026 11:07".into(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "f3".into(),
                    name: r"C:\ProgramData\SharedPublisherData\telemetry.db".into(),
                    category: "ProgramData".into(),
                    kind: "file".into(),
                    sub_kind: "file".into(),
                    confidence: "Questionable".into(),
                    confidence_raw: 1,
                    confidence_reasons: vec!["+1: Pasta compartilhada".into()],
                    size_bytes: 4_120_000,
                    modified: "24/11/2026 09:31".into(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: false,
                },
                JunkItem {
                    id: "f4".into(),
                    name: r"C:\Users\Daniel\Documents\SharedProjects\legacy_cache.dat".into(),
                    category: "Documentos".into(),
                    kind: "file".into(),
                    sub_kind: "file".into(),
                    confidence: "Bad".into(),
                    confidence_raw: -3,
                    confidence_reasons: vec!["-3: Pasta pessoal compartilhada".into()],
                    size_bytes: 1_240_000,
                    modified: "02/10/2026 21:18".into(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: false,
                },
                JunkItem {
                    id: "f5".into(),
                    name: r"C:\Users\Daniel\AppData\Local\ExampleApplication\Crashpad\reports".into(),
                    category: "AppData Local".into(),
                    kind: "folder".into(),
                    sub_kind: "folder".into(),
                    confidence: "Good".into(),
                    confidence_raw: 3,
                    confidence_reasons: vec!["+3: Pasta de dados do produto".into()],
                    size_bytes: 18_940_000,
                    modified: "10/12/2026 15:55".into(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "r1".into(),
                    name: r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{A92DAB39-4E2C-4304-9AB6-BC44E68B55E2}".into(),
                    category: "Chave de Desinstalador".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_key".into(),
                    confidence: "VeryGood".into(),
                    confidence_raw: 12,
                    confidence_reasons: vec!["+12: Chave do desinstalador".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "r2".into(),
                    name: r"HKEY_CURRENT_USER\Software\ExampleApplication => LastSession".into(),
                    category: "Software (HKCU)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_value".into(),
                    confidence: "Good".into(),
                    confidence_raw: 5,
                    confidence_reasons: vec!["+5: Produto correspondente".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "r3".into(),
                    name: r"HKEY_CURRENT_USER\Software\ExampleApplication\Settings".into(),
                    category: "Software (HKCU)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_key".into(),
                    confidence: "VeryGood".into(),
                    confidence_raw: 9,
                    confidence_reasons: vec!["+9: Chave do produto".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "r4".into(),
                    name: r"HKEY_CURRENT_USER\Software\ExampleApplication\Settings => Theme".into(),
                    category: "Software (HKCU)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_value".into(),
                    confidence: "Questionable".into(),
                    confidence_raw: 2,
                    confidence_reasons: vec!["+2: Valor de configuração".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: false,
                },
                JunkItem {
                    id: "r5".into(),
                    name: r"HKEY_LOCAL_MACHINE\SOFTWARE\ExampleApplication".into(),
                    category: "Software (HKLM)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_key".into(),
                    confidence: "Good".into(),
                    confidence_raw: 6,
                    confidence_reasons: vec!["+6: Fabricante corresponde".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "r6".into(),
                    name: r"HKEY_LOCAL_MACHINE\SOFTWARE\ExampleApplication => InstallPath".into(),
                    category: "Software (HKLM)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_value".into(),
                    confidence: "Bad".into(),
                    confidence_raw: -2,
                    confidence_reasons: vec!["-2: Valor compartilhado".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: false,
                },
                JunkItem {
                    id: "r7".into(),
                    name: r"HKEY_CURRENT_USER\Software\ExampleApplication\Cache".into(),
                    category: "Software (HKCU)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_key".into(),
                    confidence: "VeryGood".into(),
                    confidence_raw: 8,
                    confidence_reasons: vec!["+8: Pasta de cache do produto".into()],
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: true,
                },
                JunkItem {
                    id: "r8".into(),
                    name: r"HKEY_CURRENT_USER\Software\ExampleApplication\Cache => Version".into(),
                    category: "Software (HKCU)".into(),
                    kind: "registry".into(),
                    sub_kind: "reg_value".into(),
                    confidence: "Unknown".into(),
                    confidence_raw: 0,
                    confidence_reasons: Vec::new(),
                    size_bytes: 0,
                    modified: String::new(),
                    app_name: "Exemplo App".into(),
                    details: String::new(),
                    recommended: false,
                },
            ];
            m.selected_junk = ["f1", "f2", "f5", "r1", "r2", "r3", "r5", "r7"]
                .into_iter()
                .map(|s| s.to_string())
                .collect();
            m.reg_focused_path =
                r"HKEY_CURRENT_USER\Software\ExampleApplication\Settings".into();
        }
    }

    fn seed_audit_hunter_resolved(&mut self) {
        let sample_app = self.apps.first().cloned();
        self.hunter_manual_path = r"C:\Users\Public\Desktop\Discord.lnk".into();
        self.hunter_target = Some(HunterTargetInfo {
            kind: HunterRawKind::DesktopIcon,
            pid: 0,
            process_name: "Atalho da Área de Trabalho".into(),
            exe_path: String::new(),
            window_title: "Discord".into(),
            desktop_icon_name: Some("Discord".into()),
            is_critical_system: false,
        });
        self.hunter_resolved = Some(HunterResolvedTarget {
            display_title: "Discord".into(),
            origin_kind: "shortcut_lnk".into(),
            origin_label: "Atalho (.lnk)".into(),
            shortcut_path: r"C:\Users\Public\Desktop\Discord.lnk".into(),
            shortcut_location_label: "Área de Trabalho (Pública)".into(),
            target_path: r"C:\Users\Daniel\AppData\Local\Discord\Update.exe".into(),
            arguments: "--processStart Discord.exe".into(),
            working_directory: r"C:\Users\Daniel\AppData\Local\Discord\app-1.0.9163".into(),
            url_target: String::new(),
            install_dir: r"C:\Users\Daniel\AppData\Local\Discord".into(),
            can_clean_folder: true,
            company_name: "Discord Inc.".into(),
            product_name: "Discord".into(),
            file_description: "Discord".into(),
            file_version: "1.0.9163".into(),
            icon_base64: sample_app.as_ref().and_then(|a| a.icon_base64.clone()),
            matched_app: sample_app,
            startup_entries: Vec::new(),
            running_processes: vec![crate::bridge::RunningProcessInfo {
                pid: 18420,
                name: "Discord".into(),
                exe_path: r"C:\Users\Daniel\AppData\Local\Discord\app-1.0.9163\Discord.exe".into(),
            }],
        });
    }

    fn drive_ui_audit(&mut self, ctx: &egui::Context) {
        if self.audit.is_none() {
            return;
        }

        let mut received_shot: Option<Arc<ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    received_shot = Some(Arc::clone(image));
                }
            }
        });

        ctx.request_repaint_after(Duration::from_millis(50));

        if let Some(img) = received_shot {
            if let Some(ref mut audit) = self.audit {
                if audit.waiting_shot {
                    let path = audit.out_dir.join(&audit.pending_name);
                    let w = img.width() as u32;
                    let h = img.height() as u32;
                    let mut raw = Vec::with_capacity((w * h * 4) as usize);
                    for px in &img.pixels {
                        raw.extend_from_slice(&px.to_array());
                    }
                    if let Some(buf) = image::RgbaImage::from_raw(w, h, raw) {
                        let _ = buf.save(&path);
                    }
                    audit.waiting_shot = false;
                    audit.step += 1;
                    audit.step_ready_at = Instant::now() + Duration::from_millis(300);
                }
            }
        }

        let (waiting_shot, ready_at, step) = {
            let a = self.audit.as_ref().unwrap();
            (a.waiting_shot, a.step_ready_at, a.step)
        };

        if waiting_shot {
            return;
        }

        if self.apps_loading || self.startup_loading || self.win_scanning || self.browser_scanning
        {
            if let Some(ref mut a) = self.audit {
                a.step_ready_at = Instant::now() + Duration::from_millis(350);
            }
            return;
        }

        if Instant::now() < ready_at {
            return;
        }

        match step {
            0 => self.request_audit_shot(ctx, "01_programs_rich.png"),
            1 => {
                self.selected_apps.clear();
                for a in self.apps.iter().take(3) {
                    self.selected_apps.insert(a.id.clone());
                }
                self.advance_audit_step(250);
            }
            2 => self.request_audit_shot(ctx, "02_programs_bulk_selected.png"),
            3 => {
                self.selected_apps.clear();
                self.app_search = "Adobe".into();
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(960.0, 620.0)));
                self.advance_audit_step(450);
            }
            4 => self.request_audit_shot(ctx, "03_programs_minsize_960x620.png"),
            5 => {
                self.app_search.clear();
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1220.0, 770.0)));
                let targets: Vec<AppEntry> = self.apps.iter().take(2).cloned().collect();
                self.open_uninstall_modal(targets, true, true);
                if let Some(ref mut m) = self.modal {
                    m.preflight_loading = false;
                    m.preflight = Some(UninstallPreflightResponse {
                        related_apps: self.apps.get(2).cloned().into_iter().collect(),
                        running_processes: vec![crate::bridge::RunningProcessInfo {
                            pid: 9240,
                            name: "AdobeIPCBroker".into(),
                            exe_path: String::new(),
                        }],
                    });
                }
                self.advance_audit_step(420);
            }
            6 => self.request_audit_shot(ctx, "04_modal_confirm_bcu.png"),
            7 => {
                self.seed_audit_junk();
                if let Some(ref mut m) = self.modal {
                    m.stage = UninstallStage::ReviewJunkFiles;
                }
                self.advance_audit_step(250);
            }
            8 => self.request_audit_shot(ctx, "05_modal_junk_step1_files.png"),
            9 => {
                if let Some(ref mut m) = self.modal {
                    m.files_deleted_count = 2;
                    m.stage = UninstallStage::ReviewJunkRegistry;
                }
                self.advance_audit_step(250);
            }
            10 => self.request_audit_shot(ctx, "06_modal_junk_step2_registry.png"),
            11 => {
                self.modal = None;
                self.section = Section::Tools;
                self.advance_audit_step(250);
            }
            12 => self.request_audit_shot(ctx, "07_tools_hub.png"),
            13 => {
                self.section = Section::Startup;
                if let Some(first) = self
                    .startup_items
                    .iter()
                    .find(|i| self.config.show_hidden_startup || i.in_task_manager)
                {
                    self.selected_startup_id = Some(first.id.clone());
                }
                self.advance_audit_step(250);
            }
            14 => self.request_audit_shot(ctx, "08_startup_manager.png"),
            15 => {
                self.section = Section::WinCleaner;
                self.start_win_scan();
                self.advance_audit_step(400);
            }
            16 => self.request_audit_shot(ctx, "08b_win_cleaner.png"),
            17 => {
                self.section = Section::Browsers;
                self.start_browser_scan();
                self.advance_audit_step(400);
            }
            18 => self.request_audit_shot(ctx, "08c_browser_cleaner.png"),
            19 => {
                self.confirm_delete_startup = None;
                self.section = Section::Hunter;
                self.seed_audit_hunter_resolved();
                self.advance_audit_step(250);
            }
            20 => self.request_audit_shot(ctx, "09_hunter_command_center.png"),
            21 => {
                self.section = Section::Settings;
                self.advance_audit_step(250);
            }
            22 => self.request_audit_shot(ctx, "10_settings_tab.png"),
            23 => {
                self.hunter_resolved = None;
                self.hunter_resolving = false;
                self.enter_hunter_mode(ctx);
                self.hunter_dragging = true;
                self.hunter_target = Some(HunterTargetInfo {
                    kind: HunterRawKind::DesktopIcon,
                    pid: 0,
                    process_name: "Atalho da Área de Trabalho".into(),
                    exe_path: String::new(),
                    window_title: "Discord".into(),
                    desktop_icon_name: Some("Discord.lnk".into()),
                    is_critical_system: false,
                });
                self.advance_audit_step(450);
            }
            24 => self.request_audit_shot(ctx, "11_hunter_reticle_compact.png"),
            25 => {
                self.hunter_dragging = false;
                self.switch_hunter_view(ctx, HunterViewMode::LockedHud);
                self.seed_audit_hunter_resolved();
                self.advance_audit_step(450);
            }
            26 => self.request_audit_shot(ctx, "12_hunter_locked_shortcut_hud.png"),
            _ => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for D4leteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            theme::apply_obsidian_theme(ctx);
            self.theme_applied = true;
        }

        self.poll_background();

        if self.apps_loading
            || self.startup_loading
            || self.modal.is_some()
            || self.creating_restore_point
            || self.hunter_resolving
            || self.audit.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        if self.hunter_active {
            theme::handle_frameless_resize(ctx, false);
            self.render_hunter_hud(ctx);
            if self.audit.is_some() {
                self.drive_ui_audit(ctx);
            }
            return;
        }

        theme::handle_frameless_resize(ctx, self.modal.is_none());

        self.render_titlebar(ctx);
        self.render_sidebar(ctx);
        self.render_program_inspector(ctx);
        self.render_bulk_bar(ctx);

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(theme::BG_OBSIDIAN).inner_margin(Margin::same(16)))
            .show(ctx, |ui| match self.section {
                Section::Programs => self.render_programs(ctx, ui),
                Section::Startup => self.render_startup(ctx, ui),
                Section::WinCleaner => self.render_win_cleaner(ctx, ui),
                Section::Browsers => self.render_browser_cleaner(ctx, ui),
                Section::Hunter => self.render_hunter_launchpad(ctx, ui),
                Section::Tools => self.render_tools(ui),
                Section::Settings => self.render_settings(ui),
            });

        self.render_uninstall_modal(ctx);

        // Toast overlay
        if let Some((msg, is_err, when)) = &self.toast {
            if when.elapsed() < Duration::from_secs(4) {
                egui::Area::new(Id::new("toast_area"))
                    .order(Order::Foreground)
                    .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-18.0, -18.0))
                    .show(ctx, |ui| {
                        Frame::NONE
                            .fill(if *is_err {
                                Color32::from_rgb(45, 14, 18)
                            } else {
                                Color32::from_rgb(20, 20, 26)
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if *is_err {
                                    theme::ACCENT_RED
                                } else {
                                    theme::BORDER_STRONG
                                },
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(12.0).color(Color32::WHITE));
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(200));
            } else {
                self.toast = None;
            }
        }

        if self.audit.is_some() {
            self.drive_ui_audit(ctx);
        }
    }
}

#[cfg(windows)]
pub(crate) fn relaunch_elevated() -> bool {
    use std::os::windows::ffi::OsStrExt;

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|arg| arg != "--no-elevate")
        .collect();
    let params = args
        .iter()
        .map(|arg| {
            if arg.contains(' ') || arg.contains('"') {
                format!("\"{}\"", arg.replace('"', "\\\""))
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params_w: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();

    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params_w.as_ptr(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    (result as isize) > 32
}

#[cfg(not(windows))]
pub(crate) fn relaunch_elevated() -> bool {
    false
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let mut audit_dir: Option<PathBuf> = None;
    for i in 0..args.len() {
        if args[i] == "--ui-audit" {
            if let Some(dir) = args.get(i + 1) {
                audit_dir = Some(PathBuf::from(dir));
            }
        } else if args[i] == "--test-hunter" {
            if let Some(out_file) = args.get(i + 1) {
                let info = hunter::inspect_window_at_cursor();
                let _ = std::fs::write(out_file, format!("{:#?}", info));
                return Ok(());
            }
        }
    }

    // Registry leftovers in HKEY_LOCAL_MACHINE can only be removed with an
    // elevated token. Ask for elevation once, instead of silently failing later.
    let automated = args.iter().any(|arg| arg == "--ui-audit" || arg == "--test-hunter");
    let no_elevate = args.iter().any(|arg| arg == "--no-elevate");
    if !automated && !no_elevate && !hunter::is_elevated() {
        if let Some(pos) = args.iter().position(|arg| arg == "--elevation-report") {
            if let Some(report) = args.get(pos + 1) {
                if relaunch_elevated() {
                    return Ok(());
                }
                let _ = std::fs::write(report, "false");
                return Ok(());
            }
        }
        if relaunch_elevated() {
            return Ok(());
        }
    } else if let Some(pos) = args.iter().position(|arg| arg == "--elevation-report") {
        if let Some(report) = args.get(pos + 1) {
            let _ = std::fs::write(report, if hunter::is_elevated() { "true" } else { "false" });
            return Ok(());
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("D4LETE")
            .with_icon(Arc::new(icons::build_app_icon()))
            .with_inner_size([1220.0, 770.0])
            .with_min_inner_size([960.0, 620.0])
            .with_decorations(false)
            .with_resizable(true),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "D4LETE",
        options,
        Box::new(move |cc| Ok(Box::new(D4leteApp::new(cc, audit_dir)))),
    )
}
