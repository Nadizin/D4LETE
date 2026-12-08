use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HunterTargetInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub process_name: String,
    pub exe_path: String,
    pub window_title: String,
    pub cursor_x: i32,
    pub cursor_y: i32,
}

#[cfg(windows)]
pub fn inspect_window_at_cursor() -> Result<Option<HunterTargetInfo>, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetCursorPos, GetWindow, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, WindowFromPoint, GA_ROOT, GW_HWNDNEXT,
    };

    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return Err("Falha ao obter posição do cursor.".to_string());
        }

        let self_pid = GetCurrentProcessId();
        let mut hwnd: HWND = WindowFromPoint(pt);
        if !hwnd.is_null() {
            hwnd = GetAncestor(hwnd, GA_ROOT);
        }

        // If cursor is currently over our own hunter overlay, walk down the Z-order to find the window underneath!
        if !hwnd.is_null() {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == self_pid {
                let mut next = GetWindow(hwnd, GW_HWNDNEXT);
                let mut found: HWND = std::ptr::null_mut();
                while !next.is_null() {
                    if IsWindowVisible(next) != 0 {
                        let mut npid: u32 = 0;
                        GetWindowThreadProcessId(next, &mut npid);
                        if npid != self_pid && npid != 0 {
                            let mut rect = RECT {
                                left: 0,
                                top: 0,
                                right: 0,
                                bottom: 0,
                            };
                            if GetWindowRect(next, &mut rect) != 0
                                && pt.x >= rect.left
                                && pt.x <= rect.right
                                && pt.y >= rect.top
                                && pt.y <= rect.bottom
                            {
                                // Skip zero-size / desktop shell overlays if there's something real
                                let mut title_buf = [0u16; 256];
                                let len = GetWindowTextW(next, title_buf.as_mut_ptr(), title_buf.len() as i32);
                                if len > 0 {
                                    found = next;
                                    break;
                                }
                            }
                        }
                    }
                    next = GetWindow(next, GW_HWNDNEXT);
                }
                hwnd = found;
            }
        }

        if hwnd.is_null() {
            return Ok(None);
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == self_pid {
            return Ok(None);
        }

        let mut title_buf = [0u16; 512];
        let title_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let window_title = if title_len > 0 {
            OsString::from_wide(&title_buf[..title_len as usize])
                .to_string_lossy()
                .to_string()
        } else {
            String::new()
        };

        let mut exe_path = String::new();
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !hproc.is_null() {
            let mut path_buf = [0u16; 1024];
            let mut size = path_buf.len() as u32;
            if QueryFullProcessImageNameW(hproc, 0, path_buf.as_mut_ptr(), &mut size) != 0 {
                exe_path = OsString::from_wide(&path_buf[..size as usize])
                    .to_string_lossy()
                    .to_string();
            }
            CloseHandle(hproc);
        }

        let process_name = Path::new(&exe_path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("PID {}", pid));

        Ok(Some(HunterTargetInfo {
            hwnd: hwnd as isize,
            pid,
            process_name,
            exe_path,
            window_title,
            cursor_x: pt.x,
            cursor_y: pt.y,
        }))
    }
}

#[cfg(not(windows))]
pub fn inspect_window_at_cursor() -> Result<Option<HunterTargetInfo>, String> {
    Ok(None)
}

#[cfg(windows)]
pub fn kill_process(pid: u32) -> Result<(), String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    unsafe {
        let hproc = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if hproc.is_null() {
            return Err("Não foi possível abrir o processo (tente executar como Administrador).".to_string());
        }
        let ok = TerminateProcess(hproc, 1);
        CloseHandle(hproc);
        if ok == 0 {
            return Err("Falha ao encerrar o processo.".to_string());
        }
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn kill_process(_pid: u32) -> Result<(), String> {
    Err("Suportado apenas no Windows.".to_string())
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Caminho vazio.".to_string());
    }
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path))
        .spawn()
        .map_err(|e| format!("Falha ao abrir Explorer: {}", e))?;
    Ok(())
}

pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        std::process::Command::new("net")
            .args(["session"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}
