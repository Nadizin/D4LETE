use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub install_date: Option<String>,
    #[serde(default)]
    pub estimated_size_bytes: i64,
    #[serde(default)]
    pub install_location: String,
    #[serde(default)]
    pub uninstaller_location: String,
    #[serde(default)]
    pub uninstall_string: String,
    #[serde(default)]
    pub quiet_uninstall_string: String,
    #[serde(default)]
    pub modify_path: String,
    #[serde(default)]
    pub modify_possible: bool,
    #[serde(default)]
    pub quiet_possible: bool,
    #[serde(default)]
    pub uninstall_possible: bool,
    #[serde(default = "default_true")]
    pub is_valid: bool,
    #[serde(default)]
    pub has_msi_guid: bool,
    #[serde(default)]
    pub msi_guid: String,
    #[serde(default)]
    pub uninstaller_kind: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub is_system_component: bool,
    #[serde(default)]
    pub is_protected: bool,
    #[serde(default)]
    pub is64_bit: bool,
    #[serde(default)]
    pub is_orphaned: bool,
    #[serde(default)]
    pub is_update: bool,
    #[serde(default)]
    pub registry_path: String,
    #[serde(default)]
    pub about_url: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub startup_count: i32,
    #[serde(default)]
    pub icon_base64: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallResultItem {
    pub id: String,
    pub name: String,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallBatchResponse {
    pub results: Vec<UninstallResultItem>,
    pub succeeded_ids: Vec<String>,
    #[serde(default)]
    pub restore_point_created: bool,
    #[serde(default)]
    pub restore_point_error: Option<String>,
    #[serde(default)]
    pub used_interactive: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningProcessInfo {
    pub pid: u32,
    pub name: String,
    #[serde(default)]
    pub exe_path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallPreflightResponse {
    #[serde(default)]
    pub related_apps: Vec<AppEntry>,
    #[serde(default)]
    pub running_processes: Vec<RunningProcessInfo>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JunkItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub kind: String,
    #[serde(default)]
    pub sub_kind: String,
    pub confidence: String,
    #[serde(default)]
    pub confidence_raw: i32,
    #[serde(default)]
    pub confidence_reasons: Vec<String>,
    #[serde(default)]
    pub size_bytes: i64,
    #[serde(default)]
    pub modified: String,
    #[serde(default)]
    pub app_name: String,
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub recommended: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteJunkResponse {
    pub deleted: i32,
    #[serde(default)]
    pub failed: Vec<Value>,
    #[serde(default)]
    pub backup_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub program_name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub command_file_path: String,
    #[serde(default)]
    pub parent_short_name: String,
    #[serde(default)]
    pub full_long_name: String,
    #[serde(default)]
    pub location_group: String,
    pub disabled: bool,
    #[serde(default)]
    pub is_running: bool,
    #[serde(default)]
    pub is_invalid: bool,
    pub kind: String,
    #[serde(default)]
    pub in_task_manager: bool,
    #[serde(default)]
    pub icon_base64: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WinCleanItem {
    pub id: String,
    pub name: String,
    pub group: String,
    pub description: String,
    pub safety: String,
    pub default_checked: bool,
    pub size_bytes: i64,
    pub file_count: i32,
    #[serde(default)]
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanResultSummary {
    pub freed_bytes: i64,
    pub deleted_count: i32,
    pub skipped_count: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCategoryItem {
    pub id: String,
    pub category_id: String,
    pub name: String,
    pub safety: String,
    pub default_checked: bool,
    pub size_bytes: i64,
    pub file_count: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCleanEntry {
    pub id: String,
    pub name: String,
    pub process_name: String,
    pub is_running: bool,
    pub profile_count: i32,
    pub total_size_bytes: i64,
    #[serde(default)]
    pub categories: Vec<BrowserCategoryItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchedStartup {
    pub id: String,
    pub program_name: String,
    pub disabled: bool,
    pub command: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HunterResolvedTarget {
    #[serde(default)]
    pub display_title: String,
    #[serde(default)]
    pub origin_kind: String,
    #[serde(default)]
    pub origin_label: String,
    #[serde(default)]
    pub shortcut_path: String,
    #[serde(default)]
    pub shortcut_location_label: String,
    #[serde(default)]
    pub target_path: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub working_directory: String,
    #[serde(default)]
    pub url_target: String,
    #[serde(default)]
    pub install_dir: String,
    #[serde(default)]
    pub can_clean_folder: bool,
    #[serde(default)]
    pub company_name: String,
    #[serde(default)]
    pub product_name: String,
    #[serde(default)]
    pub file_description: String,
    #[serde(default)]
    pub file_version: String,
    #[serde(default)]
    pub icon_base64: Option<String>,
    #[serde(default)]
    pub matched_app: Option<AppEntry>,
    #[serde(default)]
    pub startup_entries: Vec<MatchedStartup>,
    #[serde(default)]
    pub running_processes: Vec<RunningProcessInfo>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub stage: String,
    pub current: i32,
    pub total: i32,
    pub message: String,
}

struct BridgeProc {
    child: Child,
    stdin: ChildStdin,
}

impl Drop for BridgeProc {
    fn drop(&mut self) {
        let _ = self
            .stdin
            .write_all(b"{\"id\":\"exit\",\"cmd\":\"exit\",\"payload\":{}}\n");
        let _ = self.stdin.flush();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct BcuBridge {
    proc: Mutex<Option<BridgeProc>>,
    pending: Arc<Mutex<HashMap<String, Sender<Result<Value, String>>>>>,
    progress_tx: Arc<Mutex<Option<Sender<ProgressEvent>>>>,
    counter: AtomicU64,
}

impl BcuBridge {
    pub fn new(progress_tx: Sender<ProgressEvent>) -> Arc<Self> {
        Arc::new(Self {
            proc: Mutex::new(None),
            pending: Arc::new(Mutex::new(HashMap::new())),
            progress_tx: Arc::new(Mutex::new(Some(progress_tx))),
            counter: AtomicU64::new(1),
        })
    }

    fn find_bridge_exe() -> Result<PathBuf, String> {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("BcuBridge").join("BcuBridge.exe"));
                candidates.push(dir.join("BcuBridge.exe"));
                candidates.push(
                    dir.join("..")
                        .join("..")
                        .join("..")
                        .join("D4LETE")
                        .join("BcuBridge")
                        .join("out")
                        .join("BcuBridge.exe"),
                );
            }
        }

        for p in candidates {
            if p.exists() {
                return Ok(p);
            }
        }
        Err("Motor auxiliar não encontrado ao lado do executável.".to_string())
    }

    fn ensure_started(&self) -> Result<(), String> {
        let mut guard = self.proc.lock().map_err(|e| e.to_string())?;
        if guard.is_some() {
            return Ok(());
        }

        let exe_path = Self::find_bridge_exe()?;
        let mut cmd = Command::new(&exe_path);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        if let Some(parent) = exe_path.parent() {
            cmd.current_dir(parent);
        }

        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            let local_dotnet = PathBuf::from(&userprofile).join(".dotnet");
            if local_dotnet.exists() {
                cmd.env("DOTNET_ROOT", &local_dotnet);
            }
        }

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar serviço auxiliar: {}", e))?;

        let stdin = child.stdin.take().ok_or("Falha ao abrir canal stdin")?;
        let stdout = child.stdout.take().ok_or("Falha ao abrir canal stdout")?;

        let pending_clone = Arc::clone(&self.pending);
        let prog_clone = Arc::clone(&self.progress_tx);

        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(text) = line else { break };
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };

                if let Some(ev) = val.get("event").and_then(|v| v.as_str()) {
                    if ev == "progress" {
                        if let Some(data) = val.get("data") {
                            if let Ok(p) = serde_json::from_value::<ProgressEvent>(data.clone()) {
                                if let Ok(tx_guard) = prog_clone.lock() {
                                    if let Some(ref tx) = *tx_guard {
                                        let _ = tx.send(p);
                                    }
                                }
                            }
                        }
                    }
                    continue;
                }

                if let Some(id) = val.get("id").and_then(|v| v.as_str()) {
                    let tx = pending_clone.lock().ok().and_then(|mut m| m.remove(id));
                    if let Some(sender) = tx {
                        let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                        if ok {
                            let _ = sender.send(Ok(val.get("data").cloned().unwrap_or(Value::Null)));
                        } else {
                            let err = val
                                .get("error")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Erro interno no serviço auxiliar")
                                .to_string();
                            let _ = sender.send(Err(err));
                        }
                    }
                }
            }
        });

        *guard = Some(BridgeProc { child, stdin });
        Ok(())
    }

    pub fn call(&self, cmd: &str, payload: Value) -> Result<Value, String> {
        self.ensure_started()?;

        let id = format!("req_{}", self.counter.fetch_add(1, Ordering::Relaxed));
        let (tx, rx): (Sender<Result<Value, String>>, Receiver<Result<Value, String>>) =
            mpsc::channel();

        {
            let mut map = self.pending.lock().map_err(|e| e.to_string())?;
            map.insert(id.clone(), tx);
        }

        let line = format!("{}\n", json!({ "id": id, "cmd": cmd, "payload": payload }));
        {
            let mut guard = self.proc.lock().map_err(|e| e.to_string())?;
            if let Some(ref mut bp) = *guard {
                if let Err(e) = bp.stdin.write_all(line.as_bytes()).and_then(|_| bp.stdin.flush()) {
                    *guard = None;
                    if let Ok(mut map) = self.pending.lock() {
                        map.remove(&id);
                    }
                    return Err(format!("Erro de comunicação com o serviço: {}", e));
                }
            }
        }

        rx.recv()
            .map_err(|_| "Conexão com serviço auxiliar interrompida.".to_string())?
    }
}
