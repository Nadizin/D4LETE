#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod enrichment;
mod hunter;
mod icons;
mod state;
mod theme;
mod ui_chrome;
mod ui_cleaner;
mod ui_hunter;
mod ui_inspector;
mod ui_sidebar;
mod ui_startup;
mod ui_table;
mod ui_tools;
mod ui_treemap;
mod ui_uninstall;
mod ui_widgets;

use base64::Engine;
use bridge::{
    AppEntry, BcuBridge, BrowserCleanEntry, CleanResultSummary, DeleteJunkResponse,
    HunterResolvedTarget, JunkItem, ProgressEvent, StartupEntry, UninstallBatchResponse,
    UninstallPreflightResponse, WinCleanItem,
};
use egui::{
    pos2, vec2, Align, Color32, ColorImage, CornerRadius, FontId, Frame, Id, Label,
    Layout, Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2, ViewportCommand,
};
use hunter::{HunterRawKind, HunterTargetInfo};
use serde::{Deserialize, Serialize};
use serde_json::json;
use state::{
    build_flat_rows, compile_search, effective_size, force_uninstall_eligible, matches_search,
    AppMetaStore, AppSourceKind, CertStatus, ColumnVisibility, FlatRow, GroupBy, HistoryEntry,
    HoverSync, RbulPreset, SidebarFilters, SortKey, TreemapScale, UninstallHistoryStore,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::ThemeMode;
use ui_inspector::InspectorAction;
use ui_table::TableAction;
use ui_treemap::TreemapAction;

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
    // v3.0 RBU-inspired workstation preferences
    pub theme_mode: ThemeMode,
    pub sidebar_width: f32,
    pub sidebar_collapsed: bool,
    pub treemap_height: f32,
    pub treemap_collapsed: bool,
    pub treemap_scale: TreemapScale,
    pub treemap_hide_games: bool,
    pub group_by: GroupBy,
    pub columns: ColumnVisibility,
    pub classic_row_tint: bool,
    pub portable_folders: Vec<String>,
    pub completion_sound: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_restore_point: false,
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
            show_hidden_startup: false,
            theme_mode: ThemeMode::Obsidian,
            sidebar_width: ui_sidebar::SIDEBAR_WIDTH_DEFAULT,
            sidebar_collapsed: false,
            treemap_height: ui_treemap::TREEMAP_DEFAULT_HEIGHT,
            treemap_collapsed: false,
            treemap_scale: TreemapScale::Balanced,
            treemap_hide_games: false,
            group_by: GroupBy::None,
            columns: ColumnVisibility::default(),
            classic_row_tint: false,
            portable_folders: Vec::new(),
            completion_sound: true,
        }
    }
}

impl AppConfig {
    fn config_path() -> PathBuf {
        state::d4lete_data_dir().join("d4lete_config.json")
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
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = state::atomic_write(&path, json.as_bytes());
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

fn path_is_child_of(child: &str, parent: &str) -> bool {
    let child = child.trim_end_matches(['\\', '/']).to_lowercase();
    let parent = parent.trim_end_matches(['\\', '/']).to_lowercase();
    if parent.is_empty() || child.len() <= parent.len() || !child.starts_with(&parent) {
        return false;
    }
    matches!(child.as_bytes()[parent.len()], b'\\' | b'/')
}

fn registry_key_part(name: &str) -> (&str, bool) {
    match name.rsplit_once(" => ") {
        Some((key, _value)) => (key, true),
        None => (name, false),
    }
}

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
    Hidden,
    Tools,
    Settings,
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
    ActionMenu,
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
    SignaturesBatch(Vec<(String, CertStatus)>),
    SignaturesDone,
    SizesBatch(Vec<(String, i64)>),
    SizesDone,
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
    PortableFolderPicked(String),
    PresetLoaded(Result<RbulPreset, String>),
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
    pub(crate) app_meta: AppMetaStore,
    pub(crate) history: UninstallHistoryStore,
    pub(crate) history_modal_open: bool,
    is_elevated: bool,
    pub(crate) section: Section,

    // Programs state
    pub(crate) apps: Vec<AppEntry>,
    pub(crate) sources: HashMap<String, AppSourceKind>,
    pub(crate) certs: HashMap<String, CertStatus>,
    pub(crate) extra_sizes: HashMap<String, i64>,
    pub(crate) enriching_signatures: bool,
    pub(crate) enriching_sizes: bool,
    pub(crate) apps_loading: bool,
    apps_error: Option<String>,
    pub(crate) filters: SidebarFilters,
    sort_key: SortKey,
    sort_asc: bool,
    pub(crate) collapsed_groups: BTreeSet<String>,
    pub(crate) selected_apps: HashSet<String>,
    last_selected_id: Option<String>,
    selected_popover_open: bool,
    selected_popover_anchor: Option<Rect>,
    focused_app_id: Option<String>,
    scroll_to_app_id: Option<String>,
    focus_search: bool,
    confirm_delete_reg_id: Option<String>,
    hover_sync: HoverSync,
    treemap_cache: ui_treemap::TreemapCache,
    inspector_draft: ui_inspector::InspectorDraft,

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

    // Hunter Mode state (compact Revo-style floating crosshair + popup menu)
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

    // Tools & settings state
    pub(crate) tools_folder_input: String,
    creating_restore_point: bool,

    // Modal & telemetry
    pub(crate) modal: Option<UninstallModalState>,
    pub(crate) progress: Option<ProgressEvent>,
    toast: Option<(String, bool, Instant)>,

    // Icon texture cache
    pub(crate) brand_icon: Option<TextureHandle>,
    textures: HashMap<String, TextureHandle>,
    failed_icons: HashSet<String>,
    theme_applied: bool,

    // Optional automated GPU screenshot audit runner
    audit: Option<UiAuditRunner>,
}

impl D4leteApp {
    fn new(cc: &eframe::CreationContext<'_>, audit_dir: Option<PathBuf>) -> Self {
        theme::configure_fonts(&cc.egui_ctx);
        let config = AppConfig::load();
        theme::apply_theme(&cc.egui_ctx, config.theme_mode);

        let (prog_tx, prog_rx) = mpsc::channel();
        let (bg_tx, bg_rx) = mpsc::channel();
        let bridge = BcuBridge::new(prog_tx);
        let ico = icons::build_app_icon();
        let brand_tex = cc.egui_ctx.load_texture(
            "d4lete_brand_icon",
            ColorImage::from_rgba_unmultiplied([ico.width as usize, ico.height as usize], &ico.rgba),
            TextureOptions::LINEAR,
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

        let filters = SidebarFilters::new(config.show_system_by_default);

        let mut app = Self {
            bridge,
            bg_tx,
            bg_rx,
            prog_rx,
            app_meta: AppMetaStore::load(),
            history: UninstallHistoryStore::load(),
            history_modal_open: false,
            is_elevated: hunter::is_elevated(),
            section: Section::Programs,
            apps: Vec::new(),
            sources: HashMap::new(),
            certs: HashMap::new(),
            extra_sizes: HashMap::new(),
            enriching_signatures: false,
            enriching_sizes: false,
            apps_loading: false,
            apps_error: None,
            filters,
            sort_key: SortKey::Name,
            sort_asc: true,
            collapsed_groups: BTreeSet::new(),
            selected_apps: HashSet::new(),
            last_selected_id: None,
            selected_popover_open: false,
            selected_popover_anchor: None,
            focused_app_id: None,
            scroll_to_app_id: None,
            focus_search: false,
            confirm_delete_reg_id: None,
            hover_sync: HoverSync::default(),
            treemap_cache: ui_treemap::TreemapCache::default(),
            inspector_draft: ui_inspector::InspectorDraft::default(),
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
            win_send_to_recycle: true,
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
            brand_icon: Some(brand_tex),
            textures: HashMap::new(),
            failed_icons: HashSet::new(),
            theme_applied: true,
            config,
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
        let inc = !self.filters.hide_system;
        let win_feat = self.config.scan_win_features;
        let win_upd = self.config.scan_win_updates;
        let portable_folders = self.config.portable_folders.clone();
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
                .and_then(|v| serde_json::from_value::<Vec<AppEntry>>(v).map_err(|e| e.to_string()))
                .map(|mut list| {
                    let extras = enrichment::discover_extra_apps(&list, &portable_folders);
                    list.extend(extras);
                    list
                });
            let _ = tx.send(BgResult::AppsLoaded(res));
        });
    }

    fn spawn_background_enrichment(&mut self) {
        // 1. Background Authenticode signature verification
        let sig_targets: Vec<(String, PathBuf)> = self
            .apps
            .iter()
            .filter(|a| !self.certs.contains_key(&a.id))
            .filter_map(|a| enrichment::resolve_primary_exe(a).map(|p| (a.id.clone(), p)))
            .collect();
        if !sig_targets.is_empty() {
            self.enriching_signatures = true;
            let tx = self.bg_tx.clone();
            std::thread::spawn(move || {
                let mut batch = Vec::with_capacity(12);
                for (id, path) in sig_targets {
                    let status = enrichment::verify_authenticode(&path);
                    batch.push((id, status));
                    if batch.len() >= 12 {
                        let _ = tx.send(BgResult::SignaturesBatch(std::mem::take(&mut batch)));
                    }
                }
                if !batch.is_empty() {
                    let _ = tx.send(BgResult::SignaturesBatch(batch));
                }
                let _ = tx.send(BgResult::SignaturesDone);
            });
        }

        // 2. Background bounded folder size estimation for apps missing size
        let size_targets: Vec<(String, String)> = self
            .apps
            .iter()
            .filter(|a| a.estimated_size_bytes <= 0 && !self.extra_sizes.contains_key(&a.id))
            .filter(|a| !a.install_location.trim().is_empty())
            .map(|a| (a.id.clone(), a.install_location.clone()))
            .collect();
        if !size_targets.is_empty() {
            self.enriching_sizes = true;
            let tx = self.bg_tx.clone();
            std::thread::spawn(move || {
                let mut batch = Vec::with_capacity(12);
                for (id, loc) in size_targets {
                    let bytes = enrichment::estimate_dir_size(&loc);
                    if bytes > 0 {
                        batch.push((id, bytes));
                    }
                    if batch.len() >= 12 {
                        let _ = tx.send(BgResult::SizesBatch(std::mem::take(&mut batch)));
                    }
                }
                if !batch.is_empty() {
                    let _ = tx.send(BgResult::SizesBatch(batch));
                }
                let _ = tx.send(BgResult::SizesDone);
            });
        }
    }

    fn verify_single_signature(&mut self, app_id: String) {
        let Some(app) = self.apps.iter().find(|a| a.id == app_id) else {
            return;
        };
        let Some(path) = enrichment::resolve_primary_exe(app) else {
            self.show_toast("Executável não encontrado para verificar assinatura.", true);
            return;
        };
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let status = enrichment::verify_authenticode(&path);
            let label = status.label().to_string();
            let _ = tx.send(BgResult::SignaturesBatch(vec![(app_id, status)]));
            let _ = tx.send(BgResult::Toast(format!("Certificado: {}", label), false));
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
                .and_then(|v| serde_json::from_value::<Vec<StartupEntry>>(v).map_err(|e| e.to_string()));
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
            intelligent_sort: self.config.intelligent_sort_by_default,
            simulate: false,
            send_to_recycle_bin: self.config.send_to_recycle_bin,
            backup_registry: self.config.backup_registry_by_default,
            auto_kill_processes: self.config.auto_kill_processes,
            retry_failed_quiet: self.config.retry_failed_quiet,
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

    pub(crate) fn open_force_uninstall(&mut self, app: AppEntry) {
        let protected = self.app_meta.is_protected(&app.id);
        if let Err(reason) = force_uninstall_eligible(&app, protected) {
            self.show_toast(reason, true);
            return;
        }
        self.open_junk_only_modal(&format!("Remoção Forçada: {}", app.display_name));
        if let Some(ref mut m) = self.modal {
            m.backup_registry = true; // Mandatory .reg backup for Force Uninstall
            m.apps = vec![app.clone()];
        }
        if !app.install_location.trim().is_empty() {
            let folder = app.install_location.clone();
            let bridge = Arc::clone(&self.bridge);
            let tx = self.bg_tx.clone();
            std::thread::spawn(move || {
                let res = bridge
                    .call("scan_folder_junk", json!({ "folderPath": folder }))
                    .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
                let _ = tx.send(BgResult::JunkScanned(res));
            });
        } else {
            self.start_junk_scan(vec![app.id]);
        }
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
                .and_then(|v| serde_json::from_value::<UninstallPreflightResponse>(v).map_err(|e| e.to_string()));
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
                .and_then(|v| serde_json::from_value::<UninstallBatchResponse>(v).map_err(|e| e.to_string()));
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
                .and_then(|v| serde_json::from_value::<DeleteJunkResponse>(v).map_err(|e| e.to_string()));
            let _ = tx.send(if is_registry {
                BgResult::JunkRegistryDeleted(res)
            } else {
                BgResult::JunkFilesDeleted(res)
            });
        });
    }

    pub(crate) fn enter_hunter_mode(&mut self, ctx: &egui::Context) {
        let vp = ctx.input(|i| i.viewport().clone());
        let cur_size = vp.inner_rect.map(|r| r.size()).unwrap_or(vec2(1240.0, 780.0));
        let cur_pos = vp.outer_rect.map(|r| r.min);
        let cur_max = vp.maximized.unwrap_or(false);
        self.saved_window = Some(SavedWindowState {
            size: cur_size,
            pos: cur_pos,
            maximized: cur_max,
        });

        self.hunter_active = true;
        self.hunter_dragging = false;
        self.hunter_target = None;
        self.hunter_resolved = None;
        self.switch_hunter_view(ctx, HunterViewMode::Reticle);
    }

    pub(crate) fn switch_hunter_view(&mut self, ctx: &egui::Context, view: HunterViewMode) {
        self.hunter_view = view;
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));

        let ppp = ctx.pixels_per_point().max(1.0);
        let (px, py) = hunter::get_cursor_pos().unwrap_or((160, 160));
        let (ax, ay, aw, ah) = hunter::get_monitor_work_area_at(px, py);

        match view {
            HunterViewMode::Reticle => {
                let sz = vec2(ui_hunter::RETICLE_SIZE, ui_hunter::RETICLE_SIZE);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(sz));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
                let lx = (px as f32 / ppp - sz.x * 0.5).clamp(ax / ppp + 8.0, (ax + aw) / ppp - sz.x - 8.0);
                let ly = (py as f32 / ppp - sz.y * 0.5).clamp(ay / ppp + 8.0, (ay + ah) / ppp - sz.y - 8.0);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(lx, ly)));
            }
            HunterViewMode::ActionMenu => {
                let sz = vec2(ui_hunter::ACTION_MENU_W, ui_hunter::ACTION_MENU_H);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(240.0, 200.0)));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
                let max_x = ((ax + aw) / ppp - sz.x - 10.0).max(ax / ppp + 10.0);
                let max_y = ((ay + ah) / ppp - sz.y - 10.0).max(ay / ppp + 10.0);
                let lx = (px as f32 / ppp + 14.0).clamp(ax / ppp + 10.0, max_x);
                let ly = (py as f32 / ppp - 24.0).clamp(ay / ppp + 10.0, max_y);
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
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1240.0, 780.0)));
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
                            if let Some(ref fid) = self.focused_app_id {
                                if !valid_ids.contains(fid.as_str()) {
                                    self.focused_app_id = None;
                                }
                            }
                            self.sources = enrichment::classify_all(&list);
                            self.apps = list;
                            if self.audit.is_none() {
                                self.spawn_background_enrichment();
                            }
                        }
                        Err(e) => {
                            self.apps_error = Some(e.clone());
                            self.show_toast(format!("Erro ao carregar programas: {}", e), true);
                        }
                    }
                }
                BgResult::SignaturesBatch(items) => {
                    for (id, status) in items {
                        self.certs.insert(id, status);
                    }
                }
                BgResult::SignaturesDone => {
                    self.enriching_signatures = false;
                }
                BgResult::SizesBatch(items) => {
                    for (id, bytes) in items {
                        self.extra_sizes.insert(id, bytes);
                    }
                }
                BgResult::SizesDone => {
                    self.enriching_sizes = false;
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
                    let mut log_entries = Vec::new();
                    if let Some(ref mut modal) = self.modal {
                        let mode_lbl = if modal.silent { "Silencioso" } else { "Normal" };
                        match res {
                            Ok(batch) => {
                                if !modal.simulate {
                                    for item in &batch.results {
                                        let app_ref = modal.apps.iter().find(|a| a.id == item.id);
                                        let sz = app_ref
                                            .map(|a| effective_size(a, &self.extra_sizes))
                                            .unwrap_or(0);
                                        let pub_name = app_ref.map(|a| a.publisher.clone()).unwrap_or_default();
                                        let src_lbl = self
                                            .sources
                                            .get(&item.id)
                                            .map(|s| s.label().to_string())
                                            .unwrap_or_else(|| "Registro".into());
                                        log_entries.push(HistoryEntry {
                                            timestamp: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
                                            app_name: item.name.clone(),
                                            publisher: pub_name,
                                            source: src_lbl,
                                            size_bytes: sz,
                                            mode: mode_lbl.to_string(),
                                            success: item.success,
                                            junk_deleted: 0,
                                        });
                                    }
                                }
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
                    for entry in log_entries {
                        self.history.push(entry);
                    }
                    if self.audit.is_none() {
                        enrichment::notify_completion(self.config.completion_sound);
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
                                let mut disappeared: HashSet<String> = HashSet::new();
                                for id in &all_failed {
                                    if let Some(item) = modal.junk.iter().find(|j| &j.id == id) {
                                        if item.kind != "registry" && !std::path::Path::new(&item.name).exists() {
                                            disappeared.insert(id.clone());
                                        }
                                    }
                                }
                                let still_failed: HashSet<String> = all_failed.difference(&disappeared).cloned().collect();
                                let succeeded: Vec<String> = pending
                                    .iter()
                                    .filter(|id| !still_failed.contains(*id))
                                    .cloned()
                                    .collect();
                                modal.files_deleted_count += del.deleted + disappeared.len() as i32;
                                remove_deleted_junk(modal, &succeeded);
                                modal.files_failed = del
                                    .failed
                                    .into_iter()
                                    .filter(|v| {
                                        let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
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
                        let live: HashSet<String> = modal.junk.iter().map(|j| j.id.clone()).collect();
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
                                                "{} chave(s)/valor(es) não puderam ser removidos.",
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
                        let live: HashSet<String> = modal.junk.iter().map(|j| j.id.clone()).collect();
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
                                self.focused_app_id = None;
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
                            Ok(resolved) => {
                                // If we're on the main window (drag-drop / file picker), jump straight to the app!
                                if !self.hunter_active {
                                    if let Some(ref matched) = resolved.matched_app {
                                        self.focused_app_id = Some(matched.id.clone());
                                        self.scroll_to_app_id = Some(matched.id.clone());
                                        self.section = Section::Programs;
                                        self.show_toast(format!("Encontrado: {}", matched.display_name), false);
                                    } else if resolved.can_clean_folder && !resolved.install_dir.is_empty() {
                                        self.tools_folder_input = resolved.install_dir.clone();
                                        self.trigger_folder_junk_scan(resolved.install_dir.clone());
                                    } else {
                                        self.show_toast(
                                            format!("Alvo identificado ({}) sem instalador registrado.", resolved.display_title),
                                            false,
                                        );
                                    }
                                }
                                self.hunter_resolved = Some(resolved);
                            }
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
                BgResult::PortableFolderPicked(p) => {
                    if !self.config.portable_folders.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
                        self.config.portable_folders.push(p);
                        self.config.save();
                        self.refresh_apps();
                        self.show_toast("Pasta portátil adicionada. Atualizando lista...", false);
                    }
                }
                BgResult::PresetLoaded(res) => match res {
                    Ok(preset) => {
                        let (ids, missing) = preset.resolve_ids(&self.apps);
                        self.selected_apps.clear();
                        for id in &ids {
                            self.selected_apps.insert(id.clone());
                        }
                        self.section = Section::Programs;
                        self.selected_popover_open = !ids.is_empty();
                        self.show_toast(
                            format!(
                                "Preset '{}' carregado: {} encontrado(s), {} ausente(s).",
                                preset.name,
                                ids.len(),
                                missing
                            ),
                            false,
                        );
                    }
                    Err(e) => self.show_toast(e, true),
                },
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
                        Ok(()) => self.show_toast("Ponto de restauração criado com sucesso!", false),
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
                            self.show_toast(
                                format!("Limpeza concluída: {} liberados.", theme::format_bytes(summary.freed_bytes)),
                                false,
                            );
                            self.win_last_result = Some(summary);
                            self.start_win_scan();
                        }
                        Err(e) => self.show_toast(format!("Erro ao limpar Windows: {}", e), true),
                    }
                }
                BgResult::BrowsersScanned(res) => {
                    self.browser_scanning = false;
                    self.progress = None;
                    match res {
                        Ok(list) => {
                            self.browser_selected.clear();
                            for b in &list {
                                for c in &b.categories {
                                    if c.default_checked {
                                        self.browser_selected.insert(c.id.clone());
                                    }
                                }
                            }
                            self.browser_items = list;
                        }
                        Err(e) => self.show_toast(format!("Erro ao analisar navegadores: {}", e), true),
                    }
                }
                BgResult::BrowsersCleaned(res) => {
                    self.browser_cleaning = false;
                    self.progress = None;
                    match res {
                        Ok(summary) => {
                            self.show_toast(
                                format!("Navegadores limpos: {} liberados.", theme::format_bytes(summary.freed_bytes)),
                                false,
                            );
                            self.browser_last_result = Some(summary);
                            self.start_browser_scan();
                        }
                        Err(e) => self.show_toast(format!("Erro ao limpar navegadores: {}", e), true),
                    }
                }
                BgResult::Toast(msg, is_err) => self.show_toast(msg, is_err),
            }
        }
    }

    fn compute_filtered_indices(&self, show_hidden_tab: bool) -> (Vec<usize>, bool) {
        let (re, regex_invalid) = compile_search(&self.filters.query, self.filters.mode);

        let mut indices: Vec<usize> = self
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                if self.app_meta.is_hidden(&a.id) != show_hidden_tab {
                    return false;
                }
                if !show_hidden_tab {
                    if self.filters.hide_system && a.is_system_component {
                        return false;
                    }
                    let src = self.sources.get(&a.id).copied().unwrap_or(AppSourceKind::Registry);
                    if !self.filters.show_store && src == AppSourceKind::Store {
                        return false;
                    }
                    if !self.filters.show_orphaned && (a.is_orphaned || !a.is_valid) {
                        return false;
                    }
                    if self.filters.only_invalid && a.is_valid && !a.is_orphaned {
                        return false;
                    }
                    if self.filters.only_unsigned && !matches!(self.certs.get(&a.id), Some(CertStatus::Unsigned)) {
                        return false;
                    }
                    if self.filters.only_protected && !self.app_meta.is_protected(&a.id) {
                        return false;
                    }
                    if self.filters.only_quiet && !a.quiet_possible {
                        return false;
                    }
                    if self.filters.only_selected && !self.selected_apps.contains(&a.id) {
                        return false;
                    }
                    if !self.filters.active_tags.is_empty()
                        && !self.filters.active_tags.iter().any(|t| self.app_meta.has_tag(&a.id, *t))
                    {
                        return false;
                    }
                    if !self.filters.active_sources.is_empty() && !self.filters.active_sources.contains(&src) {
                        return false;
                    }
                }
                if self.filters.mode == state::SearchMode::Regex && regex_invalid {
                    return false;
                }
                matches_search(
                    a,
                    &self.filters.query,
                    self.filters.field,
                    self.filters.mode,
                    self.filters.invert,
                    re.as_ref(),
                )
            })
            .map(|(i, _)| i)
            .collect();

        let sort_key = self.sort_key;
        let sort_asc = self.sort_asc;
        indices.sort_by(|&ai, &bi| {
            let a = &self.apps[ai];
            let b = &self.apps[bi];
            let ord = match sort_key {
                SortKey::Name => a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()),
                SortKey::Publisher => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
                SortKey::Version => a.version.cmp(&b.version),
                SortKey::Size => effective_size(a, &self.extra_sizes).cmp(&effective_size(b, &self.extra_sizes)),
                SortKey::InstallDate => a.install_date.as_deref().unwrap_or("").cmp(b.install_date.as_deref().unwrap_or("")),
                SortKey::Source => {
                    let sa = self.sources.get(&a.id).map(|s| s.label()).unwrap_or("");
                    let sb = self.sources.get(&b.id).map(|s| s.label()).unwrap_or("");
                    sa.cmp(sb)
                }
                SortKey::Certificate => {
                    let ca = self.certs.get(&a.id).map(|c| c.sort_rank()).unwrap_or(1);
                    let cb = self.certs.get(&b.id).map(|c| c.sort_rank()).unwrap_or(1);
                    ca.cmp(&cb)
                }
                SortKey::Quiet => a.quiet_possible.cmp(&b.quiet_possible),
                SortKey::Boot => a.startup_count.cmp(&b.startup_count),
            };
            if sort_asc { ord } else { ord.reverse() }
        });

        (indices, regex_invalid)
    }

    pub(crate) fn stat_card(ui: &mut egui::Ui, width: f32, title: &str, value: &str, sub: &str) {
        let t = theme::tokens(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 66.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().rect(rect, CornerRadius::same(8), t.surface, Stroke::new(1.0, t.border), StrokeKind::Inside);
            let inner = rect.shrink2(vec2(12.0, 8.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
            child.spacing_mut().item_spacing.y = 2.0;
            child.add(Label::new(RichText::new(title).font(FontId::new(9.5, theme::semibold_family())).color(t.text_faint)).truncate());
            child.add(Label::new(RichText::new(value).font(FontId::new(17.5, theme::semibold_family())).color(t.text)).truncate());
            child.add(Label::new(RichText::new(sub).size(10.5).color(t.text_muted)).truncate());
        }
    }

    pub(crate) fn search_box(ui: &mut egui::Ui, id_salt: &str, text: &mut String, width: f32, hint: &str) {
        let _ = ui_widgets::search_field(ui, Id::new(id_salt), text, hint, width, None, false);
    }

    fn settings_toggle_row(
        ui: &mut egui::Ui,
        desc_w: f32,
        title: &str,
        desc: &str,
        val: &mut bool,
        changed: &mut bool,
    ) {
        let t = theme::tokens(ui);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(desc_w);
                ui.label(RichText::new(title).font(FontId::new(12.5, theme::semibold_family())).color(t.text));
                ui.add(Label::new(RichText::new(desc).size(11.5).color(t.text_muted)).wrap());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::toggle_switch(ui, *val).clicked() {
                    *val = !*val;
                    *changed = true;
                }
            });
        });
    }

    fn render_programs_workstation(&mut self, ctx: &egui::Context, show_hidden_tab: bool) {
        let (filtered_indices, regex_invalid) = self.compute_filtered_indices(show_hidden_tab);
        let shown_bytes: i64 = filtered_indices
            .iter()
            .map(|&i| effective_size(&self.apps[i], &self.extra_sizes).max(0))
            .sum();

        // Keyboard shortcuts (Ctrl+F, F5, Ctrl+A, Up/Down, Space, Delete, Esc)
        if self.modal.is_none() && !self.history_modal_open && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
                self.focus_search = true;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F5)) && !self.apps_loading {
                self.refresh_apps();
            }
            if !show_hidden_tab && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::A)) {
                for &idx in &filtered_indices {
                    let id = &self.apps[idx].id;
                    if !self.app_meta.is_protected(id) {
                        self.selected_apps.insert(id.clone());
                    }
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.selected_popover_open {
                    self.selected_popover_open = false;
                } else if self.focused_app_id.is_some() {
                    self.focused_app_id = None;
                } else {
                    self.selected_apps.clear();
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !filtered_indices.is_empty() {
                let cur_pos = self
                    .focused_app_id
                    .as_deref()
                    .and_then(|fid| filtered_indices.iter().position(|&i| self.apps[i].id == fid));
                let next_pos = cur_pos.map_or(0, |p| (p + 1).min(filtered_indices.len() - 1));
                let nid = self.apps[filtered_indices[next_pos]].id.clone();
                self.focused_app_id = Some(nid.clone());
                self.scroll_to_app_id = Some(nid);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !filtered_indices.is_empty() {
                let cur_pos = self
                    .focused_app_id
                    .as_deref()
                    .and_then(|fid| filtered_indices.iter().position(|&i| self.apps[i].id == fid));
                let prev_pos = cur_pos.map_or(0, |p| p.saturating_sub(1));
                let pid = self.apps[filtered_indices[prev_pos]].id.clone();
                self.focused_app_id = Some(pid.clone());
                self.scroll_to_app_id = Some(pid);
            }
            if !show_hidden_tab && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                if let Some(fid) = self.focused_app_id.clone() {
                    if !self.app_meta.is_protected(&fid) {
                        if !self.selected_apps.remove(&fid) {
                            self.selected_apps.insert(fid);
                        }
                    }
                }
            }
            if !show_hidden_tab && ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !self.selected_apps.is_empty() {
                let chosen: Vec<AppEntry> = self
                    .apps
                    .iter()
                    .filter(|a| self.selected_apps.contains(&a.id))
                    .cloned()
                    .collect();
                self.open_uninstall_modal(chosen, self.config.default_silent, self.config.default_clean_junk);
            }
        }

        // Zone 1: Status bar (bottom)
        self.render_status_bar(ctx, filtered_indices.len(), shown_bytes);

        // Zone 2: Collapsible filter sidebar (left)
        let sb_out = ui_sidebar::show_sidebar(
            ctx,
            &mut self.filters,
            &mut self.config.group_by,
            Id::new("d4_main_search"),
            &mut self.focus_search,
            regex_invalid,
            &self.apps,
            &self.sources,
            &self.app_meta,
            show_hidden_tab,
            &mut self.config.sidebar_width,
            self.config.sidebar_collapsed,
        );
        if sb_out.layout_changed {
            self.config.save();
        }

        // Zone 3: Animated slide-over Inspector (right, only when an app is focused)
        let focused_app = self
            .focused_app_id
            .as_deref()
            .and_then(|id| self.apps.iter().find(|a| a.id == id))
            .cloned();
        let focused_tex = focused_app.as_ref().and_then(|a| {
            self.get_or_load_icon(ctx, &a.id, &a.icon_base64)
        });
        let insp_actions = ui_inspector::show_inspector(
            ctx,
            focused_app.as_ref(),
            &self.sources,
            &self.certs,
            &self.extra_sizes,
            &self.app_meta,
            &mut self.inspector_draft,
            focused_tex.as_ref(),
            self.confirm_delete_reg_id.as_deref(),
        );
        self.handle_inspector_actions(ctx, insp_actions);

        // Zone 4: Central Toolbar + Virtualized Table + Resizable Treemap
        let t = theme::tokens_ctx(ctx);
        let flat_rows: Vec<FlatRow> = build_flat_rows(
            &self.apps,
            &filtered_indices,
            &self.sources,
            &self.certs,
            &self.extra_sizes,
            self.config.group_by,
            &self.collapsed_groups,
        );
        let startup_names: HashSet<String> = self
            .startup_items
            .iter()
            .map(|s| s.program_name.to_lowercase())
            .collect();

        let sel_count = self.selected_apps.len();
        let sel_bytes: i64 = self
            .apps
            .iter()
            .filter(|a| self.selected_apps.contains(&a.id))
            .map(|a| effective_size(a, &self.extra_sizes).max(0))
            .sum();
        let force_any = self.apps.iter().any(|a| {
            self.selected_apps.contains(&a.id)
                && force_uninstall_eligible(a, self.app_meta.is_protected(&a.id)).is_ok()
        });

        let mut table_actions = Vec::new();
        let mut request_icons = Vec::new();

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(t.canvas).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                // Compact D4LETE counts for toolbar strip
                let store_cnt = self
                    .apps
                    .iter()
                    .filter(|a| matches!(self.sources.get(&a.id), Some(AppSourceKind::Store)))
                    .count();
                let game_cnt = self
                    .apps
                    .iter()
                    .filter(|a| self.sources.get(&a.id).is_some_and(|s| s.is_game()))
                    .count();

                // Toolbar
                let anchor = ui_table::show_toolbar(
                    ui,
                    self.config.sidebar_collapsed,
                    sel_count,
                    sel_bytes,
                    self.selected_popover_open,
                    self.filters.has_active_narrowing(),
                    self.apps_loading,
                    force_any,
                    show_hidden_tab,
                    filtered_indices.len(),
                    shown_bytes,
                    store_cnt,
                    game_cnt,
                    &mut table_actions,
                );
                if let Some(a) = anchor {
                    self.selected_popover_anchor = Some(a);
                }

                // Bottom Disk Footprint Treemap (only in Programs tab)
                let treemap_reserve = if !show_hidden_tab {
                    if self.config.treemap_collapsed {
                        ui_treemap::TREEMAP_HEADER_HEIGHT + 12.0
                    } else {
                        self.config.treemap_height + ui_treemap::TREEMAP_HEADER_HEIGHT + 44.0
                    }
                } else {
                    0.0
                };

                let table_h = (ui.available_height() - treemap_reserve).max(120.0);
                ui.allocate_ui(vec2(ui.available_width(), table_h), |ui| {
                    if self.apps_loading && self.apps.is_empty() {
                        ui.centered_and_justified(|ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Carregando programas instalados...").color(t.text_muted));
                            });
                        });
                    } else if let Some(err) = self.apps_error.clone() {
                        if self.apps.is_empty() {
                            ui.centered_and_justified(|ui| {
                                Frame::NONE
                                    .fill(t.surface)
                                    .stroke(Stroke::new(1.0, t.danger_border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::same(20))
                                    .show(ui, |ui| {
                                        ui.set_max_width(420.0);
                                        ui.vertical_centered(|ui| {
                                            ui.label(
                                                RichText::new("Falha ao carregar programas")
                                                    .font(FontId::new(14.0, theme::semibold_family()))
                                                    .color(t.danger),
                                            );
                                            ui.add_space(6.0);
                                            ui.label(RichText::new(&err).size(11.5).color(t.text_muted));
                                            ui.add_space(12.0);
                                            if theme::primary_button(ui, "Tentar novamente").clicked() {
                                                self.refresh_apps();
                                            }
                                        });
                                    });
                            });
                        }
                    } else {
                        ui_table::show_table(
                            ui,
                            &self.apps,
                            &flat_rows,
                            &filtered_indices,
                            &self.sources,
                            &self.certs,
                            &self.extra_sizes,
                            &self.app_meta,
                            &self.selected_apps,
                            self.focused_app_id.as_deref(),
                            self.sort_key,
                            self.sort_asc,
                            self.config.columns,
                            self.config.classic_row_tint,
                            &mut self.hover_sync,
                            self.scroll_to_app_id.as_deref(),
                            &startup_names,
                            self.config.group_by,
                            &self.collapsed_groups,
                            show_hidden_tab,
                            &self.textures,
                            &mut request_icons,
                            &mut table_actions,
                        );
                        self.scroll_to_app_id = None;
                    }
                });

                // Disk Footprint Treemap strip
                if !show_hidden_tab {
                    let tm_out = ui_treemap::show_treemap(
                        ui,
                        &mut self.treemap_cache,
                        &self.apps,
                        &filtered_indices,
                        &self.sources,
                        &self.extra_sizes,
                        self.focused_app_id.as_deref(),
                        &mut self.hover_sync,
                        &mut self.config.treemap_height,
                        &mut self.config.treemap_collapsed,
                        &mut self.config.treemap_scale,
                        &mut self.config.treemap_hide_games,
                    );
                    if tm_out.changed {
                        self.config.save();
                    }
                    if let Some(act) = tm_out.action {
                        match act {
                            TreemapAction::Focus(id) => {
                                self.focused_app_id = Some(id.clone());
                                self.scroll_to_app_id = Some(id);
                            }
                            TreemapAction::Toggle(id) => {
                                if !self.app_meta.is_protected(&id) {
                                    if !self.selected_apps.remove(&id) {
                                        self.selected_apps.insert(id);
                                    }
                                }
                            }
                        }
                    }
                }
            });

        // Lazy decode icons requested for visible rows (capped per frame for smoothness)
        for id in request_icons.into_iter().take(6) {
            let b64 = self.apps.iter().find(|a| a.id == id).and_then(|a| a.icon_base64.clone());
            if b64.is_some() {
                let _ = self.get_or_load_icon(ctx, &id, &b64);
            }
        }

        // Selected Apps Popover
        if self.selected_popover_open {
            if let Some(anchor) = self.selected_popover_anchor {
                self.render_selected_popover(ctx, anchor);
            }
        }

        self.handle_table_actions(ctx, table_actions, &filtered_indices);
    }

    fn handle_table_actions(
        &mut self,
        ctx: &egui::Context,
        actions: Vec<TableAction>,
        filtered_indices: &[usize],
    ) {
        for act in actions {
            match act {
                TableAction::ToggleSidebar => {
                    self.config.sidebar_collapsed = !self.config.sidebar_collapsed;
                    self.config.save();
                }
                TableAction::ToggleSelectedPopover => {
                    self.selected_popover_open = !self.selected_popover_open;
                }
                TableAction::ClearFilters => {
                    self.filters.reset_narrowing();
                }
                TableAction::Rescan => {
                    self.refresh_apps();
                }
                TableAction::UninstallSelected => {
                    let chosen: Vec<AppEntry> = self
                        .apps
                        .iter()
                        .filter(|a| self.selected_apps.contains(&a.id))
                        .cloned()
                        .collect();
                    self.open_uninstall_modal(chosen, self.config.default_silent, self.config.default_clean_junk);
                }
                TableAction::UninstallSelectedQuietly => {
                    let chosen: Vec<AppEntry> = self
                        .apps
                        .iter()
                        .filter(|a| self.selected_apps.contains(&a.id))
                        .cloned()
                        .collect();
                    self.open_uninstall_modal(chosen, true, self.config.default_clean_junk);
                }
                TableAction::ForceUninstallSelected => {
                    if let Some(app) = self
                        .apps
                        .iter()
                        .find(|a| {
                            self.selected_apps.contains(&a.id)
                                && force_uninstall_eligible(a, self.app_meta.is_protected(&a.id)).is_ok()
                        })
                        .cloned()
                    {
                        self.open_force_uninstall(app);
                    }
                }
                TableAction::ToggleSelection { id, extend } => {
                    if extend {
                        if let (Some(prev), Some(p1)) = (
                            self.last_selected_id.as_deref(),
                            filtered_indices.iter().position(|&i| self.apps[i].id == id),
                        ) {
                            if let Some(p0) = filtered_indices.iter().position(|&i| self.apps[i].id == prev) {
                                let (lo, hi) = if p0 <= p1 { (p0, p1) } else { (p1, p0) };
                                for &idx in &filtered_indices[lo..=hi] {
                                    let rid = &self.apps[idx].id;
                                    if !self.app_meta.is_protected(rid) {
                                        self.selected_apps.insert(rid.clone());
                                    }
                                }
                            }
                        }
                    } else if !self.selected_apps.remove(&id) {
                        self.selected_apps.insert(id.clone());
                    }
                    self.last_selected_id = Some(id);
                }
                TableAction::SelectAllFiltered => {
                    for &idx in filtered_indices {
                        let id = &self.apps[idx].id;
                        if !self.app_meta.is_protected(id) {
                            self.selected_apps.insert(id.clone());
                        }
                    }
                }
                TableAction::DeselectVisible => {
                    for &idx in filtered_indices {
                        self.selected_apps.remove(&self.apps[idx].id);
                    }
                }
                TableAction::Focus(id) => {
                    self.focused_app_id = Some(id);
                }
                TableAction::ToggleGroup(key) => {
                    if !self.collapsed_groups.remove(&key) {
                        self.collapsed_groups.insert(key);
                    }
                }
                TableAction::Sort(key) => {
                    if self.sort_key == key {
                        self.sort_asc = !self.sort_asc;
                    } else {
                        self.sort_key = key;
                        self.sort_asc = !matches!(key, SortKey::Size | SortKey::InstallDate);
                    }
                }
                TableAction::SetColumns(cols) => {
                    self.config.columns = cols;
                    self.config.save();
                }
                TableAction::UninstallOne(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_uninstall_modal(vec![a], false, self.config.default_clean_junk);
                    }
                }
                TableAction::UninstallOneQuietly(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_uninstall_modal(vec![a], true, self.config.default_clean_junk);
                    }
                }
                TableAction::ForceUninstallOne(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_force_uninstall(a);
                    }
                }
                TableAction::ScanJunk(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_junk_only_modal(&a.display_name);
                        self.start_junk_scan(vec![a.id]);
                    }
                }
                TableAction::OpenFolder(path) => {
                    let _ = hunter::open_in_explorer(&path);
                }
                TableAction::OpenRegedit(key) => {
                    let bridge = Arc::clone(&self.bridge);
                    let tx = self.bg_tx.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = bridge.call("open_reg_key", json!({ "path": key })) {
                            let _ = tx.send(BgResult::Toast(e, true));
                        }
                    });
                }
                TableAction::VerifySignature(id) => {
                    self.verify_single_signature(id);
                }
                TableAction::SearchWeb(q) => {
                    enrichment::open_web_search(&q);
                }
                TableAction::ToggleProtect(id) => {
                    let m = self.app_meta.get_mut(&id);
                    m.protected = !m.protected;
                    if m.protected {
                        self.selected_apps.remove(&id);
                    }
                    let msg = if m.protected { "App protegido." } else { "Proteção removida." };
                    self.app_meta.save();
                    self.show_toast(msg, false);
                }
                TableAction::ToggleHide(id) => {
                    let m = self.app_meta.get_mut(&id);
                    m.hidden = !m.hidden;
                    if m.hidden {
                        self.selected_apps.remove(&id);
                        if self.focused_app_id.as_deref() == Some(&id) {
                            self.focused_app_id = None;
                        }
                    }
                    let msg = if m.hidden { "Movido para a aba Ocultos." } else { "App reexibido em Programas." };
                    self.app_meta.save();
                    self.show_toast(msg, false);
                }
                TableAction::Copy(txt) => {
                    ctx.copy_text(txt);
                    self.show_toast("Copiado para a área de transferência.", false);
                }
            }
        }
    }

    fn handle_inspector_actions(&mut self, ctx: &egui::Context, actions: Vec<InspectorAction>) {
        for act in actions {
            match act {
                InspectorAction::Close => self.focused_app_id = None,
                InspectorAction::Uninstall(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_uninstall_modal(vec![a], false, self.config.default_clean_junk);
                    }
                }
                InspectorAction::UninstallQuietly(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_uninstall_modal(vec![a], true, self.config.default_clean_junk);
                    }
                }
                InspectorAction::ForceUninstall(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_force_uninstall(a);
                    }
                }
                InspectorAction::ScanJunk(id) => {
                    if let Some(a) = self.apps.iter().find(|x| x.id == id).cloned() {
                        self.open_junk_only_modal(&a.display_name);
                        self.start_junk_scan(vec![a.id]);
                    }
                }
                InspectorAction::Modify(id) => {
                    let bridge = Arc::clone(&self.bridge);
                    let tx = self.bg_tx.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = bridge.call("modify_app", json!({ "id": id })) {
                            let _ = tx.send(BgResult::Toast(e, true));
                        }
                    });
                }
                InspectorAction::OpenFolder(p) => {
                    let _ = hunter::open_in_explorer(&p);
                }
                InspectorAction::OpenRegedit(k) => {
                    let bridge = Arc::clone(&self.bridge);
                    let tx = self.bg_tx.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = bridge.call("open_reg_key", json!({ "path": k })) {
                            let _ = tx.send(BgResult::Toast(e, true));
                        }
                    });
                }
                InspectorAction::DeleteRegEntry(id) => {
                    if self.confirm_delete_reg_id.as_deref() == Some(&id) {
                        let bridge = Arc::clone(&self.bridge);
                        let tx = self.bg_tx.clone();
                        std::thread::spawn(move || {
                            let res = bridge.call("delete_reg_entry", json!({ "id": id })).map(|_| ());
                            let _ = tx.send(BgResult::RegEntryDeleted(id, res));
                        });
                    } else {
                        self.confirm_delete_reg_id = Some(id);
                    }
                }
                InspectorAction::VerifySignature(id) => {
                    self.verify_single_signature(id);
                }
                InspectorAction::SearchWeb(q) => {
                    enrichment::open_web_search(&q);
                }
                InspectorAction::Copy(txt) => {
                    ctx.copy_text(txt);
                    self.show_toast("Copiado para a área de transferência.", false);
                }
                InspectorAction::ToggleProtect(id) => {
                    let m = self.app_meta.get_mut(&id);
                    m.protected = !m.protected;
                    if m.protected {
                        self.selected_apps.remove(&id);
                    }
                    self.app_meta.save();
                }
                InspectorAction::ToggleHide(id) => {
                    let m = self.app_meta.get_mut(&id);
                    m.hidden = !m.hidden;
                    if m.hidden {
                        self.selected_apps.remove(&id);
                        self.focused_app_id = None;
                    }
                    self.app_meta.save();
                }
                InspectorAction::ToggleTag(id, tag) => {
                    let m = self.app_meta.get_mut(&id);
                    if !m.tags.remove(&tag) {
                        m.tags.insert(tag);
                    }
                    self.app_meta.save();
                }
                InspectorAction::SaveNote(id, note) => {
                    self.app_meta.get_mut(&id).note = note;
                    self.app_meta.save();
                }
                InspectorAction::SaveQuietOverride(id, text) => {
                    self.app_meta.get_mut(&id).quiet_override = text;
                    self.app_meta.save();
                    self.show_toast("Flags silenciosas salvas.", false);
                }
            }
        }
    }

    fn render_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let t = theme::tokens(ui);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Configurações")
                    .font(FontId::new(18.0, theme::semibold_family()))
                    .color(t.text),
            );
            ui.label(
                RichText::new("Aparência, pastas portáteis, segurança, restauração e limpeza em 2 etapas.")
                    .size(12.0)
                    .color(t.text_muted),
            );
            ui.add_space(10.0);

            ScrollArea::vertical()
                .id_salt("settings_scroll_v4")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut changed = false;

                    // Aparência
                    ui_widgets::section_label(ui, "APARÊNCIA");
                    ui.add_space(4.0);
                    Frame::NONE
                        .fill(t.surface)
                        .stroke(Stroke::new(1.0, t.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let desc_w = (ui.available_width() - 220.0).max(180.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width(desc_w);
                                    ui.label(RichText::new("Tema da Interface").font(FontId::new(12.5, theme::semibold_family())).color(t.text));
                                    ui.label(RichText::new("Escolha entre Obsidian Black (D4LETE), Graphite & Emerald, Silver Light ou seguir o Windows.").size(11.5).color(t.text_muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    egui::ComboBox::from_id_salt("settings_theme_combo")
                                        .width(190.0)
                                        .selected_text(self.config.theme_mode.full_label())
                                        .show_ui(ui, |ui| {
                                            for mode in [
                                                ThemeMode::Obsidian,
                                                ThemeMode::Graphite,
                                                ThemeMode::SilverLight,
                                                ThemeMode::System,
                                            ] {
                                                if ui.selectable_value(&mut self.config.theme_mode, mode, mode.full_label()).changed() {
                                                    theme::apply_theme(ctx, mode);
                                                    changed = true;
                                                }
                                            }
                                        });
                                });
                            });
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Coloração clássica de linhas (estilo BCU)",
                                "Aplica fundo colorido suave em toda a linha de acordo com o status (assinado, órfão, inválido, protegido).",
                                &mut self.config.classic_row_tint,
                                &mut changed,
                            );
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Som ao concluir fila de desinstalação",
                                "Toca um alerta discreto do Windows e pisca a barra de tarefas ao finalizar.",
                                &mut self.config.completion_sound,
                                &mut changed,
                            );
                        });

                    ui.add_space(12.0);
                    ui_widgets::section_label(ui, "PASTAS DE APLICATIVOS PORTÁTEIS");
                    ui.add_space(4.0);
                    Frame::NONE
                        .fill(t.surface)
                        .stroke(Stroke::new(1.0, t.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let mut remove_idx: Option<usize> = None;
                            if self.config.portable_folders.is_empty() {
                                ui.label(RichText::new("Nenhuma pasta portátil configurada.").size(11.5).color(t.text_muted));
                            } else {
                                for (i, folder) in self.config.portable_folders.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(folder).monospace().size(11.5).color(t.text));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if theme::danger_button(ui, "Remover").clicked() {
                                                remove_idx = Some(i);
                                            }
                                        });
                                    });
                                }
                            }
                            if let Some(i) = remove_idx {
                                self.config.portable_folders.remove(i);
                                changed = true;
                                self.refresh_apps();
                            }
                            ui.add_space(6.0);
                            if theme::secondary_button(ui, "Adicionar Pasta Portátil...").clicked() {
                                let bridge = Arc::clone(&self.bridge);
                                let tx = self.bg_tx.clone();
                                std::thread::spawn(move || {
                                    if let Ok(v) = bridge.call("pick_folder", json!({ "title": "Selecionar pasta com apps portáteis" })) {
                                        if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                                            if !p.is_empty() {
                                                let _ = tx.send(BgResult::PortableFolderPicked(p.to_string()));
                                            }
                                        }
                                    }
                                });
                            }
                        });

                    ui.add_space(12.0);
                    ui_widgets::section_label(ui, "SEGURANÇA E RESTAURAÇÃO");
                    ui.add_space(4.0);
                    Frame::NONE
                        .fill(t.surface)
                        .stroke(Stroke::new(1.0, t.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let desc_w = (ui.available_width() - 160.0).max(200.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Ponto de Restauração Automático",
                                "Cria um ponto de restauração antes de desinstalar (requer Admin).",
                                &mut self.config.auto_restore_point,
                                &mut changed,
                            );
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Backup automático do Registro (.reg)",
                                "Exporta chaves antes de remover sobras residuais.",
                                &mut self.config.backup_registry_by_default,
                                &mut changed,
                            );
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Enviar arquivos removidos para a Lixeira",
                                "Move arquivos limpos para a Lixeira em vez de excluir permanentemente.",
                                &mut self.config.send_to_recycle_bin,
                                &mut changed,
                            );
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Mostrar itens ocultos na Inicialização",
                                "Exibe Tarefas Agendadas e Serviços além dos itens do Gerenciador de Tarefas.",
                                &mut self.config.show_hidden_startup,
                                &mut changed,
                            );
                        });

                    ui.add_space(12.0);
                    ui_widgets::section_label(ui, "PADRÕES DE LIMPEZA");
                    ui.add_space(4.0);
                    Frame::NONE
                        .fill(t.surface)
                        .stroke(Stroke::new(1.0, t.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let desc_w = (ui.available_width() - 160.0).max(200.0);
                            Self::settings_toggle_row(
                                ui, desc_w,
                                "Modo Silencioso por padrão",
                                "Prefere desinstalação automática sem janelas quando suportada.",
                                &mut self.config.default_silent,
                                &mut changed,
                            );
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width(desc_w);
                                    ui.label(RichText::new("Nível de limpeza padrão").font(FontId::new(12.5, theme::semibold_family())).color(t.text));
                                    ui.label(RichText::new("Define quais sobras vêm marcadas após desinstalar.").size(11.5).color(t.text_muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    for mode in [JunkCleanMode::Avancado, JunkCleanMode::Moderado, JunkCleanMode::Seguro] {
                                        if theme::labeled_radio(ui, self.config.default_clean_mode == mode, mode.accent(), mode.label()).clicked() {
                                            self.config.default_clean_mode = mode;
                                            changed = true;
                                        }
                                    }
                                });
                            });
                        });

                    if changed {
                        self.config.save();
                        self.show_toast("Configurações salvas.", false);
                    }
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

    fn seed_audit_hunter_resolved(&mut self) {
        let matched = self.apps.iter().find(|a| a.display_name.to_lowercase().contains("chrome")).cloned().or_else(|| self.apps.first().cloned());
        let company = matched.as_ref().map(|a| a.publisher.clone()).unwrap_or_else(|| "Google LLC".into());
        let title = matched.as_ref().map(|a| a.display_name.clone()).unwrap_or_else(|| "Google Chrome".into());
        self.hunter_resolved = Some(HunterResolvedTarget {
            display_title: title.clone(),
            origin_kind: "window".into(),
            origin_label: "Janela ativa".into(),
            shortcut_path: String::new(),
            shortcut_location_label: String::new(),
            target_path: r"C:\Program Files\Google\Chrome\Application\chrome.exe".into(),
            arguments: String::new(),
            working_directory: String::new(),
            url_target: String::new(),
            install_dir: r"C:\Program Files\Google\Chrome\Application".into(),
            can_clean_folder: true,
            company_name: company,
            product_name: title,
            file_description: String::new(),
            file_version: "131.0".into(),
            icon_base64: matched.as_ref().and_then(|a| a.icon_base64.clone()),
            matched_app: matched,
            startup_entries: Vec::new(),
            running_processes: vec![bridge::RunningProcessInfo {
                pid: 4820,
                name: "chrome".into(),
                exe_path: String::new(),
            }],
        });
    }

    fn drive_ui_audit(&mut self, ctx: &egui::Context) {
        let shot_event = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot_event {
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
                    audit.step_ready_at = Instant::now() + Duration::from_millis(280);
                }
            }
        }

        let (waiting_shot, ready_at, step) = {
            let a = self.audit.as_ref().unwrap();
            (a.waiting_shot, a.step_ready_at, a.step)
        };
        if waiting_shot || self.apps_loading || self.startup_loading || self.win_scanning || Instant::now() < ready_at {
            return;
        }

        match step {
            0 => {
                // Seed realistic cert statuses for visual preview
                for (i, a) in self.apps.iter().enumerate() {
                    self.certs.insert(
                        a.id.clone(),
                        if i % 5 == 0 { CertStatus::Unsigned } else { CertStatus::Signed(None) },
                    );
                }
                self.focused_app_id = self.apps.get(1).map(|a| a.id.clone());
                self.config.theme_mode = ThemeMode::Obsidian;
                theme::apply_theme(ctx, ThemeMode::Obsidian);
                self.advance_audit_step(350);
            }
            1 => self.request_audit_shot(ctx, "01_programs_obsidian.png"),
            2 => {
                self.config.theme_mode = ThemeMode::Graphite;
                theme::apply_theme(ctx, ThemeMode::Graphite);
                self.advance_audit_step(300);
            }
            3 => self.request_audit_shot(ctx, "02_programs_graphite.png"),
            4 => {
                self.config.theme_mode = ThemeMode::SilverLight;
                theme::apply_theme(ctx, ThemeMode::SilverLight);
                self.advance_audit_step(300);
            }
            5 => self.request_audit_shot(ctx, "03_programs_silver_light.png"),
            6 => {
                self.config.theme_mode = ThemeMode::Obsidian;
                theme::apply_theme(ctx, ThemeMode::Obsidian);
                self.config.group_by = GroupBy::Source;
                self.focused_app_id = None;
                for a in self.apps.iter().take(3) {
                    self.selected_apps.insert(a.id.clone());
                }
                self.selected_popover_open = true;
                self.advance_audit_step(350);
            }
            7 => self.request_audit_shot(ctx, "04_programs_grouped_selected.png"),
            8 => {
                self.selected_popover_open = false;
                self.config.group_by = GroupBy::None;
                self.section = Section::Startup;
                self.advance_audit_step(300);
            }
            9 => self.request_audit_shot(ctx, "05_startup_manager.png"),
            10 => {
                self.section = Section::WinCleaner;
                self.start_win_scan();
                self.advance_audit_step(450);
            }
            11 => self.request_audit_shot(ctx, "06_win_cleaner.png"),
            12 => {
                self.section = Section::Tools;
                self.advance_audit_step(250);
            }
            13 => self.request_audit_shot(ctx, "07_tools_hub.png"),
            14 => {
                self.section = Section::Settings;
                self.advance_audit_step(250);
            }
            15 => self.request_audit_shot(ctx, "08_settings.png"),
            16 => {
                self.enter_hunter_mode(ctx);
                self.hunter_dragging = true;
                self.hunter_target = Some(HunterTargetInfo {
                    kind: HunterRawKind::Window,
                    pid: 4820,
                    process_name: "chrome".into(),
                    exe_path: r"C:\Program Files\Google\Chrome\Application\chrome.exe".into(),
                    window_title: "Google Chrome".into(),
                    desktop_icon_name: None,
                    is_critical_system: false,
                });
                self.advance_audit_step(450);
            }
            17 => self.request_audit_shot(ctx, "09_hunter_reticle_pill.png"),
            18 => {
                self.hunter_dragging = false;
                self.switch_hunter_view(ctx, HunterViewMode::ActionMenu);
                self.seed_audit_hunter_resolved();
                self.advance_audit_step(450);
            }
            19 => self.request_audit_shot(ctx, "10_hunter_action_menu.png"),
            _ => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for D4leteApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.hunter_active {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let c = theme::current().canvas;
            [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            theme::apply_theme(ctx, self.config.theme_mode);
            self.theme_applied = true;
        }

        self.poll_background();

        if self.apps_loading
            || self.startup_loading
            || self.enriching_signatures
            || self.enriching_sizes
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

        // Global drag-and-drop onto the main window (.lnk / .exe / folder matching)
        if self.modal.is_none() {
            let dropped: Option<String> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .first()
                    .and_then(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
            });
            if let Some(dp) = dropped {
                self.resolve_hunter_manual_path(&dp);
            }
        }

        theme::handle_frameless_resize(ctx, self.modal.is_none() && !self.history_modal_open);

        self.render_titlebar(ctx);

        let t = theme::tokens_ctx(ctx);
        match self.section {
            Section::Programs => self.render_programs_workstation(ctx, false),
            Section::Hidden => self.render_programs_workstation(ctx, true),
            other => {
                let total_bytes: i64 = self.apps.iter().map(|a| effective_size(a, &self.extra_sizes).max(0)).sum();
                self.render_status_bar(ctx, self.apps.len(), total_bytes);
                egui::CentralPanel::default()
                    .frame(Frame::NONE.fill(t.canvas).inner_margin(Margin::same(16)))
                    .show(ctx, |ui| match other {
                        Section::Startup => self.render_startup(ctx, ui),
                        Section::WinCleaner => self.render_win_cleaner(ctx, ui),
                        Section::Browsers => self.render_browser_cleaner(ctx, ui),
                        Section::Tools => self.render_tools(ui),
                        Section::Settings => self.render_settings(ctx, ui),
                        Section::Programs | Section::Hidden => unreachable!(),
                    });
            }
        }

        self.render_uninstall_modal(ctx);
        self.render_history_modal(ctx);

        // Toast overlay
        if let Some((msg, is_err, when)) = &self.toast {
            if when.elapsed() < Duration::from_secs(4) {
                egui::Area::new(Id::new("d4_toast_area"))
                    .order(Order::Foreground)
                    .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -34.0))
                    .show(ctx, |ui| {
                        Frame::NONE
                            .fill(if *is_err { t.danger_soft } else { t.raised })
                            .stroke(Stroke::new(1.0, if *is_err { t.danger_border } else { t.border_strong }))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(12.0).color(if *is_err { t.danger } else { t.text }));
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
    let Ok(exe) = std::env::current_exe() else { return false };
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--no-elevate").collect();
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
    let file: Vec<u16> = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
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

    let automated = args.iter().any(|a| a == "--ui-audit" || a == "--test-hunter");
    let no_elevate = args.iter().any(|a| a == "--no-elevate");
    if !automated && !no_elevate && !hunter::is_elevated() {
        if relaunch_elevated() {
            return Ok(());
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("D4LETE")
            .with_icon(Arc::new(icons::build_app_icon()))
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([960.0, 620.0])
            .with_decorations(false)
            .with_transparent(true)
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
