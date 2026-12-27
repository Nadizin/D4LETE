#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HunterRawKind {
    Window,
    DesktopIcon,
}

#[derive(Debug, Clone)]
pub struct HunterTargetInfo {
    pub kind: HunterRawKind,
    pub pid: u32,
    pub process_name: String,
    pub exe_path: String,
    pub window_title: String,
    pub desktop_icon_name: Option<String>,
    pub is_critical_system: bool,
}

fn check_critical_process(process_name: &str) -> bool {
    matches!(
        process_name.to_ascii_lowercase().as_str(),
        "explorer"
            | "dwm"
            | "csrss"
            | "winlogon"
            | "wininit"
            | "services"
            | "lsass"
            | "svchost"
            | "smss"
            | "sihost"
            | "taskhostw"
    )
}

/// Returns true for GPU driver overlays (NVIDIA, AMD, Intel) and background HUD/OSD daemons
/// that sit above desktop windows and must be ignored by Hunter Mode.
fn is_overlay_process_or_window(
    process_name: &str,
    exe_path: &str,
    class_name: &str,
    window_title: &str,
    is_topmost: bool,
    is_layered: bool,
    covers_monitor: bool,
) -> bool {
    let pname = process_name.trim().to_ascii_lowercase();
    let cname = class_name.trim().to_ascii_lowercase();
    let title = window_title.trim().to_ascii_lowercase();
    let path = exe_path.trim().to_ascii_lowercase();

    // Known GPU / Gaming / System overlay window classes (exact or prefix/substring)
    if matches!(
        cname.as_str(),
        "cef-osc-widget"
            | "nvidia geforce overlay"
            | "amdoverlay"
            | "rsoverlayclass"
            | "radeonoverlay"
            | "amd:ccc-aemcapturingwindow"
            | "edgeuiinputtopwndclass"
            | "edgeuiinputwndclass"
            | "shell_traywnd"
            | "shell_secondarytraywnd"
            | "dummydwmlistenerwindow"
            | "foregroundstaging"
            | "narratorhelperwindow"
            | "windows.ui.core.corewindow"
    ) || cname.starts_with("nvcontainerwindowclass")
        || cname.contains("nvidia")
        || cname.contains("amdoverlay")
        || cname.contains("radeonoverlay")
    {
        return true;
    }

    // Known GPU / Screen overlay window titles
    if matches!(
        title.as_str(),
        "nvidia geforce overlay"
            | "nvidia overlay"
            | "amd radeon overlay"
            | "radeon software host application"
    ) || title.contains("nvidia geforce overlay")
        || title.contains("nvidia overlay")
        || title.contains("radeon overlay")
    {
        return true;
    }

    // Dedicated GPU driver overlay & telemetry processes (NVIDIA, AMD, Intel, Game Bar, RTSS, EOS)
    if matches!(
        pname.as_str(),
        "nvidia overlay"
            | "nvidia share"
            | "nvsphelper64"
            | "nvsphelper"
            | "nvcontainer"
            | "nvdisplay.container"
            | "nvoawrappercache"
            | "nvidia web helper"
            | "amdow"
            | "amdrsserv"
            | "amdrssrcext"
            | "atieclxx"
            | "atiesrxx"
            | "cncmd"
            | "igfxemn"
            | "igfxext"
            | "presentmon"
            | "gamebar"
            | "gamebarftserver"
            | "rtss"
            | "rtsshooksloader64"
            | "eosoverlayrenderer-win64-shipping"
            | "eosoverlayrenderer-win32-shipping"
    ) {
        return true;
    }

    // RadeonSoftware / ArcControl when acting as a topmost overlay
    if is_topmost && matches!(pname.as_str(), "radeonsoftware" | "arccontrol" | "intelgraphicssoftware") {
        return true;
    }

    // Any topmost layered or fullscreen window owned by NVIDIA / AMD / Intel driver directories
    if is_topmost && (is_layered || covers_monitor) {
        if path.contains("\\nvidia corporation\\")
            || path.contains("\\amd\\")
            || path.contains("\\ati technologies\\")
            || path.contains("\\intel\\")
        {
            return true;
        }
    }

    false
}

#[cfg(windows)]
pub fn is_left_mouse_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
pub fn is_left_mouse_down() -> bool {
    false
}

#[cfg(windows)]
pub fn get_cursor_pos() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn get_cursor_pos() -> Option<(i32, i32)> {
    None
}

#[cfg(windows)]
pub fn get_monitor_work_area_at(x: i32, y: i32) -> (f32, f32, f32, f32) {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };

    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) != 0 {
            let r: RECT = mi.rcWork;
            return (
                r.left as f32,
                r.top as f32,
                (r.right - r.left) as f32,
                (r.bottom - r.top) as f32,
            );
        }
    }
    (0.0, 0.0, 1920.0, 1040.0)
}

#[cfg(not(windows))]
pub fn get_monitor_work_area_at(_x: i32, _y: i32) -> (f32, f32, f32, f32) {
    (0.0, 0.0, 1920.0, 1040.0)
}

#[cfg(windows)]
unsafe fn get_window_class(hwnd: windows_sys::Win32::Foundation::HWND) -> String {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;

    let mut buf = [0u16; 128];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len > 0 {
        OsString::from_wide(&buf[..len as usize])
            .to_string_lossy()
            .to_string()
    } else {
        String::new()
    }
}

#[cfg(windows)]
unsafe fn get_window_title(hwnd: windows_sys::Win32::Foundation::HWND) -> String {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;

    let mut title_buf = [0u16; 512];
    let title_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
    if title_len > 0 {
        OsString::from_wide(&title_buf[..title_len as usize])
            .to_string_lossy()
            .to_string()
    } else {
        String::new()
    }
}

#[cfg(windows)]
unsafe fn get_exe_path_from_pid(pid: u32) -> String {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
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
    exe_path
}

#[cfg(windows)]
unsafe fn find_desktop_listview() -> windows_sys::Win32::Foundation::HWND {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowExW, FindWindowW};

    fn wide_lit(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let cls_progman = wide_lit("Progman");
    let cls_defview = wide_lit("SHELLDLL_DefView");
    let cls_lv = wide_lit("SysListView32");

    let progman = FindWindowW(cls_progman.as_ptr(), std::ptr::null());
    if !progman.is_null() {
        let defview = FindWindowExW(
            progman,
            std::ptr::null_mut(),
            cls_defview.as_ptr(),
            std::ptr::null(),
        );
        if !defview.is_null() {
            let lv = FindWindowExW(defview, std::ptr::null_mut(), cls_lv.as_ptr(), std::ptr::null());
            if !lv.is_null() {
                return lv;
            }
        }
    }

    // Fallback: locate WorkerW window hosting SHELLDLL_DefView (common on Windows 10/11 desktops)
    struct SearchCtx {
        cls_defview: Vec<u16>,
        cls_lv: Vec<u16>,
        found_lv: HWND,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut SearchCtx);
        let cname = get_window_class(hwnd);
        if cname == "WorkerW" {
            let defview = FindWindowExW(
                hwnd,
                std::ptr::null_mut(),
                ctx.cls_defview.as_ptr(),
                std::ptr::null(),
            );
            if !defview.is_null() {
                let lv = FindWindowExW(
                    defview,
                    std::ptr::null_mut(),
                    ctx.cls_lv.as_ptr(),
                    std::ptr::null(),
                );
                if !lv.is_null() {
                    ctx.found_lv = lv;
                    return 0;
                }
            }
        }
        1
    }

    let mut ctx = SearchCtx {
        cls_defview,
        cls_lv,
        found_lv: std::ptr::null_mut(),
    };
    EnumWindows(Some(enum_proc), (&mut ctx as *mut SearchCtx) as LPARAM);
    ctx.found_lv
}

#[cfg(windows)]
unsafe fn hit_test_desktop_icon(
    lv_hwnd: windows_sys::Win32::Foundation::HWND,
    screen_pt: windows_sys::Win32::Foundation::POINT,
) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{CloseHandle, LPARAM, POINT};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
    use windows_sys::Win32::System::Memory::{
        VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
    };
    use windows_sys::Win32::UI::Controls::{
        LVHITTESTINFO, LVIF_TEXT, LVITEMW, LVM_GETITEMTEXTW, LVM_HITTEST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, SendMessageW};

    let mut client_pt = screen_pt;
    if ScreenToClient(lv_hwnd, &mut client_pt) == 0 {
        return None;
    }

    let mut explorer_pid: u32 = 0;
    GetWindowThreadProcessId(lv_hwnd, &mut explorer_pid);
    if explorer_pid == 0 {
        return None;
    }

    let hproc = OpenProcess(
        PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
        0,
        explorer_pid,
    );
    if hproc.is_null() {
        return None;
    }

    let hti_size = std::mem::size_of::<LVHITTESTINFO>();
    let remote_hti = VirtualAllocEx(
        hproc,
        std::ptr::null(),
        hti_size,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_READWRITE,
    );
    if remote_hti.is_null() {
        CloseHandle(hproc);
        return None;
    }

    let mut hti: LVHITTESTINFO = std::mem::zeroed();
    hti.pt = POINT {
        x: client_pt.x,
        y: client_pt.y,
    };

    let mut written: usize = 0;
    let ok_write = WriteProcessMemory(
        hproc,
        remote_hti,
        &hti as *const LVHITTESTINFO as *const _,
        hti_size,
        &mut written,
    );
    let item_idx = if ok_write != 0 {
        SendMessageW(lv_hwnd, LVM_HITTEST, 0, remote_hti as LPARAM) as i32
    } else {
        -1
    };

    VirtualFreeEx(hproc, remote_hti, 0, MEM_RELEASE);

    if item_idx < 0 {
        CloseHandle(hproc);
        return None;
    }

    let lvi_size = std::mem::size_of::<LVITEMW>();
    let text_bytes = 512 * std::mem::size_of::<u16>();
    let remote_lvi = VirtualAllocEx(
        hproc,
        std::ptr::null(),
        lvi_size + text_bytes,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_READWRITE,
    );
    if remote_lvi.is_null() {
        CloseHandle(hproc);
        return None;
    }

    let remote_text = (remote_lvi as usize + lvi_size) as *mut u16;
    let mut lvi: LVITEMW = std::mem::zeroed();
    lvi.mask = LVIF_TEXT;
    lvi.iItem = item_idx;
    lvi.iSubItem = 0;
    lvi.pszText = remote_text;
    lvi.cchTextMax = 512;

    let mut result_name: Option<String> = None;
    if WriteProcessMemory(
        hproc,
        remote_lvi,
        &lvi as *const LVITEMW as *const _,
        lvi_size,
        &mut written,
    ) != 0
    {
        let chars = SendMessageW(lv_hwnd, LVM_GETITEMTEXTW, item_idx as usize, remote_lvi as LPARAM);
        if chars > 0 {
            let mut local_buf = [0u16; 512];
            let mut bytes_read: usize = 0;
            if ReadProcessMemory(
                hproc,
                remote_text as *const _,
                local_buf.as_mut_ptr() as *mut _,
                text_bytes,
                &mut bytes_read,
            ) != 0
            {
                let nul_pos = local_buf.iter().position(|&c| c == 0).unwrap_or(512);
                let txt = OsString::from_wide(&local_buf[..nul_pos])
                    .to_string_lossy()
                    .trim()
                    .to_string();
                if !txt.is_empty() {
                    result_name = Some(txt);
                }
            }
        }
    }

    VirtualFreeEx(hproc, remote_lvi, 0, MEM_RELEASE);
    CloseHandle(hproc);
    result_name
}

#[cfg(windows)]
unsafe fn resolve_uwp_child_pid(parent_hwnd: windows_sys::Win32::Foundation::HWND, host_pid: u32) -> Option<u32> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetWindowThreadProcessId};

    struct ChildCtx {
        host_pid: u32,
        real_pid: Option<u32>,
    }

    unsafe extern "system" fn enum_child(child: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut ChildCtx);
        let mut cpid: u32 = 0;
        GetWindowThreadProcessId(child, &mut cpid);
        if cpid != 0 && cpid != ctx.host_pid {
            ctx.real_pid = Some(cpid);
            return 0;
        }
        1
    }

    let mut ctx = ChildCtx {
        host_pid,
        real_pid: None,
    };
    EnumChildWindows(parent_hwnd, Some(enum_child), (&mut ctx as *mut ChildCtx) as LPARAM);
    ctx.real_pid
}

#[cfg(windows)]
pub fn inspect_window_at_cursor() -> Result<Option<HunterTargetInfo>, String> {
    use std::path::Path;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetTopWindow, GetWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, GW_HWNDNEXT,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return Err("Falha ao ler posição do cursor.".to_string());
        }

        let (_, _, mon_w, mon_h) = get_monitor_work_area_at(pt.x, pt.y);
        let self_pid = GetCurrentProcessId();
        let mut cur: HWND = GetTopWindow(std::ptr::null_mut());
        let mut hit_hwnd: HWND = std::ptr::null_mut();

        while !cur.is_null() {
            if IsWindowVisible(cur) != 0 && IsIconic(cur) == 0 {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(cur, &mut pid);
                if pid != 0 && pid != self_pid {
                    let ex_style = GetWindowLongW(cur, GWL_EXSTYLE) as u32;
                    let is_click_through = (ex_style & WS_EX_TRANSPARENT) != 0;
                    let is_topmost = (ex_style & WS_EX_TOPMOST) != 0;
                    let is_layered = (ex_style & WS_EX_LAYERED) != 0;
                    let is_noactivate = (ex_style & WS_EX_NOACTIVATE) != 0;
                    let is_toolwindow = (ex_style & WS_EX_TOOLWINDOW) != 0;

                    // 1. Always skip click-through windows and passive topmost HUD/tool overlays
                    let passive_hud = is_topmost && (is_noactivate || is_toolwindow) && is_layered;
                    if !is_click_through && !passive_hud {
                        let mut cloaked: u32 = 0;
                        let _ = DwmGetWindowAttribute(
                            cur,
                            DWMWA_CLOAKED as u32,
                            &mut cloaked as *mut u32 as *mut _,
                            std::mem::size_of::<u32>() as u32,
                        );
                        if cloaked == 0 {
                            let mut rect = RECT {
                                left: 0,
                                top: 0,
                                right: 0,
                                bottom: 0,
                            };
                            if GetWindowRect(cur, &mut rect) != 0
                                && rect.right > rect.left
                                && rect.bottom > rect.top
                                && pt.x >= rect.left
                                && pt.x <= rect.right
                                && pt.y >= rect.top
                                && pt.y <= rect.bottom
                            {
                                let cname = get_window_class(cur);
                                let is_desktop = cname == "Progman" || cname == "WorkerW";
                                if is_desktop {
                                    hit_hwnd = cur;
                                    break;
                                }

                                let title = get_window_title(cur);
                                let exe_path = get_exe_path_from_pid(pid);
                                let pname = Path::new(&exe_path)
                                    .file_stem()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default();

                                let w = (rect.right - rect.left) as f32;
                                let h = (rect.bottom - rect.top) as f32;
                                let covers_monitor = w >= (mon_w * 0.95) && h >= (mon_h * 0.95);

                                // 2. Skip NVIDIA / AMD / Intel / Gaming overlays & empty untitled layer frames
                                if !is_overlay_process_or_window(
                                    &pname,
                                    &exe_path,
                                    &cname,
                                    &title,
                                    is_topmost,
                                    is_layered,
                                    covers_monitor,
                                ) && (!title.is_empty() || !is_layered)
                                {
                                    hit_hwnd = cur;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            cur = GetWindow(cur, GW_HWNDNEXT);
        }

        if hit_hwnd.is_null() {
            return Ok(None);
        }

        let cname = get_window_class(hit_hwnd);
        if cname == "Progman" || cname == "WorkerW" {
            let lv = find_desktop_listview();
            if !lv.is_null() {
                if let Some(icon_name) = hit_test_desktop_icon(lv, pt) {
                    return Ok(Some(HunterTargetInfo {
                        kind: HunterRawKind::DesktopIcon,
                        pid: 0,
                        process_name: "Atalho da Área de Trabalho".to_string(),
                        exe_path: String::new(),
                        window_title: icon_name.clone(),
                        desktop_icon_name: Some(icon_name),
                        is_critical_system: false,
                    }));
                }
            }
            return Ok(None);
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hit_hwnd, &mut pid);
        if pid == 0 || pid == self_pid {
            return Ok(None);
        }

        let window_title = get_window_title(hit_hwnd);
        let mut exe_path = get_exe_path_from_pid(pid);
        let mut process_name = Path::new(&exe_path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("PID {}", pid));

        if process_name.eq_ignore_ascii_case("ApplicationFrameHost") {
            if let Some(real_pid) = resolve_uwp_child_pid(hit_hwnd, pid) {
                let real_exe = get_exe_path_from_pid(real_pid);
                if !real_exe.is_empty() {
                    pid = real_pid;
                    exe_path = real_exe;
                    process_name = Path::new(&exe_path)
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or(process_name);
                }
            }
        }

        let is_critical_system = check_critical_process(&process_name);

        Ok(Some(HunterTargetInfo {
            kind: HunterRawKind::Window,
            pid,
            process_name,
            exe_path,
            window_title,
            desktop_icon_name: None,
            is_critical_system,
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
            return Err(
                "Sem permissão para encerrar este processo (execute como Administrador)."
                    .to_string(),
            );
        }
        let ok = TerminateProcess(hproc, 1);
        CloseHandle(hproc);
        if ok == 0 {
            return Err("Falha ao encerrar processo.".to_string());
        }
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn kill_process(_pid: u32) -> Result<(), String> {
    Err("Suportado apenas no Windows.".to_string())
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Caminho vazio.".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let is_dir = std::path::Path::new(trimmed).is_dir();
        let mut cmd = std::process::Command::new("explorer.exe");
        if is_dir {
            cmd.raw_arg(format!("\"{}\"", trimmed));
        } else {
            cmd.raw_arg(format!("/select,\"{}\"", trimmed));
        }
        cmd.spawn()
            .map_err(|e| format!("Erro ao abrir Explorer: {}", e))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = trimmed;
        Err("Suportado apenas no Windows.".to_string())
    }
}

pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        use windows_sys::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) != 0 {
                let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
                let mut ret_len: u32 = 0;
                let ok = GetTokenInformation(
                    token,
                    TokenElevation,
                    (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                    std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                    &mut ret_len,
                );
                CloseHandle(token);
                if ok != 0 {
                    return elevation.TokenIsElevated != 0;
                }
            }
        }

        // Fallback if OpenProcessToken fails unexpectedly
        use std::os::windows::process::CommandExt;
        std::process::Command::new("net")
            .args(["session"])
            .creation_flags(0x08000000)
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
