use crate::bridge::AppEntry;
use crate::state::{normalize_path_key, AppSourceKind, CertStatus};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Classifies an `AppEntry` into a rich `AppSourceKind` using metadata returned by BcuBridge.
pub fn classify_source(app: &AppEntry) -> AppSourceKind {
    if app.id.starts_with("portable:") {
        return AppSourceKind::Portable;
    }
    if app.id.starts_with("scoop:") {
        return AppSourceKind::Scoop;
    }
    if app.id.starts_with("choco:") {
        return AppSourceKind::Chocolatey;
    }
    if app.is_orphaned || !app.is_valid {
        return AppSourceKind::Orphaned;
    }
    let cat = app.category.to_ascii_lowercase();
    let kind = app.uninstaller_kind.to_ascii_lowercase();
    let reg = app.registry_path.to_ascii_lowercase();
    let loc = app.install_location.to_ascii_lowercase();
    let uninst = app.uninstall_string.to_ascii_lowercase();

    if cat == "store" || kind.contains("store") || kind.contains("windowsstore") || kind.contains("appx") {
        return AppSourceKind::Store;
    }
    if cat == "game"
        || kind.contains("steam")
        || reg.contains("steam app")
        || uninst.contains("steam://")
        || loc.contains("\\steamapps\\common\\")
    {
        if loc.contains("\\epic games\\") || uninst.contains("com.epicgames.launcher") {
            return AppSourceKind::Epic;
        }
        if kind.contains("gog") || loc.contains("\\gog galaxy\\games\\") || reg.contains("gog.com") {
            return AppSourceKind::Gog;
        }
        if kind.contains("ubisoft") || uninst.contains("uplay://") || loc.contains("\\ubisoft game launcher\\") {
            return AppSourceKind::Ubisoft;
        }
        if kind.contains("ea ") || kind.contains("origin") || loc.contains("\\ea games\\") || loc.contains("\\origin games\\") {
            return AppSourceKind::Ea;
        }
        if loc.contains("\\xboxgames\\") || kind.contains("xbox") || uninst.contains("xbox") {
            return AppSourceKind::Xbox;
        }
        return AppSourceKind::Steam;
    }
    if loc.contains("\\epic games\\") || uninst.contains("com.epicgames.launcher") {
        return AppSourceKind::Epic;
    }
    if reg.contains("gog.com") || loc.contains("\\gog galaxy\\") {
        return AppSourceKind::Gog;
    }
    if uninst.contains("uplay://") || loc.contains("\\ubisoft\\") {
        return AppSourceKind::Ubisoft;
    }
    if loc.contains("\\ea games\\") || loc.contains("\\origin games\\") {
        return AppSourceKind::Ea;
    }
    if loc.contains("\\xboxgames\\") {
        return AppSourceKind::Xbox;
    }
    if uninst.contains("winget") || loc.contains("\\winget\\packages\\") {
        return AppSourceKind::Winget;
    }
    if loc.contains("\\scoop\\apps\\") {
        return AppSourceKind::Scoop;
    }
    if loc.contains("\\chocolatey\\lib\\") {
        return AppSourceKind::Chocolatey;
    }
    if app.has_msi_guid || kind.contains("msiexec") || kind == "msi" {
        return AppSourceKind::Msi;
    }
    AppSourceKind::Registry
}

pub fn classify_all(apps: &[AppEntry]) -> HashMap<String, AppSourceKind> {
    apps.iter().map(|a| (a.id.clone(), classify_source(a))).collect()
}

/// Discovers extra apps from Scoop, Chocolatey, and user-configured portable folders
/// that might not appear in the Windows Uninstall registry.
pub fn discover_extra_apps(existing: &[AppEntry], portable_folders: &[String]) -> Vec<AppEntry> {
    let mut seen_locs: HashSet<String> = existing
        .iter()
        .map(|a| normalize_path_key(&a.install_location))
        .filter(|s| !s.is_empty())
        .collect();
    let mut seen_names: HashSet<String> = existing
        .iter()
        .map(|a| a.display_name.trim().to_lowercase())
        .collect();

    let mut out = Vec::new();

    // Scoop (%USERPROFILE%\scoop\apps)
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let scoop_apps = PathBuf::from(profile).join("scoop").join("apps");
        if scoop_apps.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&scoop_apps) {
                for entry in rd.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.eq_ignore_ascii_case("scoop") {
                        continue;
                    }
                    let norm = normalize_path_key(&path.to_string_lossy());
                    if seen_locs.contains(&norm) || seen_names.contains(&name.to_lowercase()) {
                        continue;
                    }
                    let current = path.join("current");
                    let manifest_ver = std::fs::read_to_string(current.join("manifest.json"))
                        .ok()
                        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                        .and_then(|v| v.get("version").and_then(|x| x.as_str()).map(|s| s.to_string()))
                        .unwrap_or_default();

                    seen_locs.insert(norm);
                    seen_names.insert(name.to_lowercase());
                    out.push(AppEntry {
                        id: format!("scoop:{}", name),
                        display_name: name.clone(),
                        publisher: "Scoop".to_string(),
                        version: manifest_ver,
                        install_date: None,
                        estimated_size_bytes: 0,
                        install_location: current.to_string_lossy().to_string(),
                        uninstaller_location: String::new(),
                        uninstall_string: format!("scoop uninstall {}", name),
                        quiet_uninstall_string: format!("scoop uninstall {}", name),
                        modify_path: String::new(),
                        modify_possible: false,
                        quiet_possible: true,
                        uninstall_possible: true,
                        is_valid: true,
                        has_msi_guid: false,
                        msi_guid: String::new(),
                        uninstaller_kind: "Scoop".to_string(),
                        category: "desktop".to_string(),
                        is_system_component: false,
                        is_protected: false,
                        is64_bit: true,
                        is_orphaned: false,
                        is_update: false,
                        registry_path: String::new(),
                        about_url: String::new(),
                        comment: "Detectado automaticamente em Scoop".to_string(),
                        startup_count: 0,
                        icon_base64: None,
                    });
                }
            }
        }
    }

    // Chocolatey (%ProgramData%\chocolatey\lib)
    if let Ok(pd) = std::env::var("ProgramData") {
        let choco_lib = PathBuf::from(pd).join("chocolatey").join("lib");
        if choco_lib.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&choco_lib) {
                for entry in rd.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.eq_ignore_ascii_case("chocolatey") || name.ends_with(".install") {
                        continue;
                    }
                    let norm = normalize_path_key(&path.to_string_lossy());
                    if seen_locs.contains(&norm) || seen_names.contains(&name.to_lowercase()) {
                        continue;
                    }
                    seen_locs.insert(norm);
                    seen_names.insert(name.to_lowercase());
                    out.push(AppEntry {
                        id: format!("choco:{}", name),
                        display_name: name.clone(),
                        publisher: "Chocolatey".to_string(),
                        version: String::new(),
                        install_date: None,
                        estimated_size_bytes: 0,
                        install_location: path.to_string_lossy().to_string(),
                        uninstaller_location: String::new(),
                        uninstall_string: format!("choco uninstall {} -y", name),
                        quiet_uninstall_string: format!("choco uninstall {} -y", name),
                        modify_path: String::new(),
                        modify_possible: false,
                        quiet_possible: true,
                        uninstall_possible: true,
                        is_valid: true,
                        has_msi_guid: false,
                        msi_guid: String::new(),
                        uninstaller_kind: "Chocolatey".to_string(),
                        category: "desktop".to_string(),
                        is_system_component: false,
                        is_protected: false,
                        is64_bit: true,
                        is_orphaned: false,
                        is_update: false,
                        registry_path: String::new(),
                        about_url: String::new(),
                        comment: "Detectado automaticamente em Chocolatey".to_string(),
                        startup_count: 0,
                        icon_base64: None,
                    });
                }
            }
        }
    }

    // Custom Portable App Folders
    for root_str in portable_folders {
        let root = Path::new(root_str.trim());
        if !root.is_dir() {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let norm = normalize_path_key(&path.to_string_lossy());
            if seen_locs.contains(&norm) {
                continue;
            }
            // Must contain at least one .exe at root level to be considered a portable app
            let has_exe = std::fs::read_dir(&path)
                .ok()
                .map(|r| {
                    r.flatten().any(|f| {
                        f.path()
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                    })
                })
                .unwrap_or(false);
            if !has_exe {
                continue;
            }
            seen_locs.insert(norm);
            out.push(AppEntry {
                id: format!("portable:{}", path.to_string_lossy().to_lowercase()),
                display_name: name,
                publisher: "Portátil".to_string(),
                version: String::new(),
                install_date: None,
                estimated_size_bytes: 0,
                install_location: path.to_string_lossy().to_string(),
                uninstaller_location: String::new(),
                uninstall_string: String::new(),
                quiet_uninstall_string: String::new(),
                modify_path: String::new(),
                modify_possible: false,
                quiet_possible: false,
                uninstall_possible: false,
                is_valid: true,
                has_msi_guid: false,
                msi_guid: String::new(),
                uninstaller_kind: "Portable".to_string(),
                category: "desktop".to_string(),
                is_system_component: false,
                is_protected: false,
                is64_bit: true,
                is_orphaned: false,
                is_update: false,
                registry_path: String::new(),
                about_url: String::new(),
                comment: format!("Pasta portátil: {}", root_str),
                startup_count: 0,
                icon_base64: None,
            });
        }
    }

    out
}

/// Extract a likely executable path from an app for Authenticode signature checking.
pub fn resolve_primary_exe(app: &AppEntry) -> Option<PathBuf> {
    if !app.uninstaller_location.trim().is_empty() {
        let p = PathBuf::from(app.uninstaller_location.trim().trim_matches('"'));
        if p.is_file() {
            return Some(p);
        }
    }
    let us = app.uninstall_string.trim();
    if !us.is_empty() {
        let exe_str = if let Some(rest) = us.strip_prefix('"') {
            rest.split('"').next().unwrap_or("")
        } else {
            us.split_whitespace().next().unwrap_or("")
        };
        let p = PathBuf::from(exe_str);
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            && !exe_str.to_ascii_lowercase().ends_with("msiexec.exe")
            && !exe_str.to_ascii_lowercase().ends_with("powershell.exe")
        {
            return Some(p);
        }
    }
    if !app.install_location.trim().is_empty() {
        let dir = Path::new(app.install_location.trim().trim_matches('"'));
        if dir.is_dir() && !crate::state::is_system_or_drive_root(&app.install_location) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                let mut best: Option<(u64, PathBuf)> = None;
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_file()
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                    {
                        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        if best.as_ref().is_none_or(|(bs, _)| size > *bs) {
                            best = Some((size, p));
                        }
                    }
                }
                if let Some((_, p)) = best {
                    return Some(p);
                }
            }
        }
    }
    None
}

#[cfg(windows)]
pub fn verify_authenticode(path: &Path) -> CertStatus {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
        WTD_UI_NONE,
    };

    if !path.is_file() {
        return CertStatus::Unchecked;
    }

    // WINTRUST_ACTION_GENERIC_VERIFY_V2 {00AAC56B-CD44-11d0-8CC2-00C04FC295EE}
    const WINTRUST_ACTION_GENERIC_VERIFY_V2: GUID = GUID {
        data1: 0x00AAC56B,
        data2: 0xCD44,
        data3: 0x11D0,
        data4: [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE],
    };

    let wide: Vec<u16> = OsStr::new(path.as_os_str())
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: wide.as_ptr(),
        hFile: std::ptr::null_mut(),
        pgKnownSubject: std::ptr::null_mut(),
    };

    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;

    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwUnionChoice = WTD_CHOICE_FILE;
    data.Anonymous = WINTRUST_DATA_0 {
        pFile: &mut file_info,
    };
    data.dwStateAction = WTD_STATEACTION_VERIFY;

    let status = unsafe {
        WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            &mut data as *mut _ as *mut _,
        )
    };

    // Always close WinTrust state handle to prevent leaks
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        let _ = WinVerifyTrust(
            std::ptr::null_mut(),
            &mut action,
            &mut data as *mut _ as *mut _,
        );
    }

    if status == 0 {
        CertStatus::Signed(None)
    } else {
        CertStatus::Unsigned
    }
}

#[cfg(not(windows))]
pub fn verify_authenticode(_path: &Path) -> CertStatus {
    CertStatus::Unchecked
}

/// Bounded recursive directory size estimator (never walks symlinks/reparse points or OS roots).
pub fn estimate_dir_size(path_str: &str) -> i64 {
    let trimmed = path_str.trim().trim_matches('"');
    if trimmed.is_empty() || crate::state::is_system_or_drive_root(trimmed) {
        return 0;
    }
    let root = Path::new(trimmed);
    if !root.is_dir() {
        return 0;
    }
    const MAX_ENTRIES: usize = 12_000;
    const MAX_DEPTH: usize = 8;

    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    let mut total: u64 = 0;

    while let Some((dir, depth)) = stack.pop() {
        if visited >= MAX_ENTRIES {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            visited += 1;
            if visited >= MAX_ENTRIES {
                break;
            }
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() && depth < MAX_DEPTH {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    total.min(i64::MAX as u64) as i64
}

/// Open a URL directly in the default browser via ShellExecuteW (no console flash).
#[cfg(windows)]
pub fn open_web_search(query: &str) {
    use std::os::windows::ffi::OsStrExt;
    let q = query.trim();
    if q.is_empty() {
        return;
    }
    let encoded: String = q
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => vec![b as char],
            b' ' => vec!['+'],
            _ => format!("%{:02X}", b).chars().collect(),
        })
        .collect();
    let url = format!("https://www.google.com/search?q={}", encoded);
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = std::ffi::OsStr::new(&url)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
pub fn open_web_search(_query: &str) {}

/// Flash the taskbar icon & optionally play a soft completion chime.
#[cfg(windows)]
pub fn notify_completion(play_sound: bool) {
    use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FlashWindowEx, GetForegroundWindow, FLASHWINFO, FLASHW_TRAY, FLASHW_TIMERNOFG,
    };
    unsafe {
        if play_sound {
            MessageBeep(0x0000_0040); // MB_ICONASTERISK
        }
        let hwnd = GetForegroundWindow();
        if !hwnd.is_null() {
            let fi = FLASHWINFO {
                cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                hwnd,
                dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
                uCount: 3,
                dwTimeout: 0,
            };
            FlashWindowEx(&fi);
        }
    }
}

#[cfg(not(windows))]
pub fn notify_completion(_play_sound: bool) {}
