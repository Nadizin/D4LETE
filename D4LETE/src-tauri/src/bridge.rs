use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x08000000;

struct BridgeProcess {
    _child: Child,
    stdin: ChildStdin,
}

pub struct BcuBridge {
    proc: Mutex<Option<BridgeProcess>>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<Result<Value, String>>>>>,
}

impl BcuBridge {
    pub fn new() -> Self {
        Self {
            proc: Mutex::new(None),
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn find_bridge_exe() -> Result<PathBuf, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("BcuBridge").join("BcuBridge.exe"));
                candidates.push(dir.join("BcuBridge.exe"));
                // Dev mode: target/debug/d4lete.exe -> ../../../BcuBridge/out/BcuBridge.exe
                candidates.push(dir.join("..").join("..").join("..").join("BcuBridge").join("out").join("BcuBridge.exe"));
            }
        }

        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("BcuBridge").join("out").join("BcuBridge.exe"));
            candidates.push(cwd.join("..").join("BcuBridge").join("out").join("BcuBridge.exe"));
        }

        candidates.push(PathBuf::from(r"d:\Daniel\Desktop\Desinstalador\D4LETE\BcuBridge\out\BcuBridge.exe"));

        for path in candidates {
            if path.exists() {
                return Ok(path);
            }
        }

        Err("BcuBridge.exe não encontrado. Compile o projeto BcuBridge primeiro.".to_string())
    }

    fn ensure_started(&self, app: &AppHandle) -> Result<(), String> {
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

        // Ensure .NET 8 runtime in %USERPROFILE%\.dotnet is discoverable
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
            .map_err(|e| format!("Falha ao iniciar BcuBridge: {}", e))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Falha ao abrir stdin do BcuBridge".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Falha ao abrir stdout do BcuBridge".to_string())?;

        let pending_clone = Arc::clone(&self.pending);
        let app_clone = app.clone();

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
                        let _ = app_clone.emit("bcu-progress", val.get("data").cloned().unwrap_or(json!({})));
                    }
                    continue;
                }

                if let Some(id) = val.get("id").and_then(|v| v.as_str()) {
                    let tx = pending_clone
                        .lock()
                        .ok()
                        .and_then(|mut map| map.remove(id));

                    if let Some(sender) = tx {
                        let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                        if ok {
                            let data = val.get("data").cloned().unwrap_or(Value::Null);
                            let _ = sender.send(Ok(data));
                        } else {
                            let err = val
                                .get("error")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Erro desconhecido no BcuBridge")
                                .to_string();
                            let _ = sender.send(Err(err));
                        }
                    }
                }
            }

            // If bridge exits, fail any pending calls
            if let Ok(mut map) = pending_clone.lock() {
                for (_, sender) in map.drain() {
                    let _ = sender.send(Err("Conexão com o motor BCU encerrada.".to_string()));
                }
            }
        });

        *guard = Some(BridgeProcess {
            _child: child,
            stdin,
        });

        Ok(())
    }

    pub async fn call(&self, app: &AppHandle, cmd: &str, payload: Value) -> Result<Value, String> {
        self.ensure_started(app)?;

        let id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();

        {
            let mut map = self.pending.lock().map_err(|e| e.to_string())?;
            map.insert(id.clone(), tx);
        }

        let req = json!({
            "id": id,
            "cmd": cmd,
            "payload": payload
        });
        let line = format!("{}\n", req);

        {
            let mut guard = self.proc.lock().map_err(|e| e.to_string())?;
            if let Some(ref mut bp) = *guard {
                if let Err(e) = bp.stdin.write_all(line.as_bytes()).and_then(|_| bp.stdin.flush()) {
                    *guard = None;
                    if let Ok(mut map) = self.pending.lock() {
                        map.remove(&id);
                    }
                    return Err(format!("Erro ao enviar comando ao BcuBridge: {}", e));
                }
            } else {
                return Err("BcuBridge não está em execução.".to_string());
            }
        }

        rx.await
            .map_err(|_| "Resposta do motor BCU cancelada.".to_string())?
    }
}
