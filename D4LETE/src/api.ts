import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppEntry,
  DeleteJunkResponse,
  HunterMainAction,
  HunterMatch,
  HunterTargetInfo,
  JunkItem,
  ProgressEvent,
  StartupEntry,
  UninstallBatchResponse,
} from "./types";

export const api = {
  listApps: (includeSystem = false) =>
    invoke<AppEntry[]>("bcu_list_apps", { includeSystem }),

  uninstallApps: (ids: string[], silent: boolean, simulate = false) =>
    invoke<UninstallBatchResponse>("bcu_uninstall_apps", { ids, silent, simulate }),

  scanJunk: (ids: string[]) =>
    invoke<JunkItem[]>("bcu_scan_junk", { ids }),

  deleteJunk: (ids: string[]) =>
    invoke<DeleteJunkResponse>("bcu_delete_junk", { ids }),

  listStartup: () => invoke<StartupEntry[]>("bcu_list_startup"),

  toggleStartup: (id: string, disabled: boolean) =>
    invoke<{ id: string; disabled: boolean }>("bcu_toggle_startup", { id, disabled }),

  deleteStartup: (id: string) =>
    invoke<{ id: string; deleted: boolean }>("bcu_delete_startup", { id }),

  openStartupLocation: (id: string) =>
    invoke<{ opened: boolean }>("bcu_open_startup_location", { id }),

  openInstallLocation: (id: string) =>
    invoke<{ opened: boolean; path: string }>("bcu_open_install_location", { id }),

  matchProcess: (exePath: string, processName: string) =>
    invoke<HunterMatch>("bcu_match_process", { exePath, processName }),

  hunterEnter: () => invoke<void>("hunter_enter"),
  hunterExit: () => invoke<void>("hunter_exit"),
  hunterInspectCursor: () => invoke<HunterTargetInfo | null>("hunter_inspect_cursor"),
  hunterKillProcess: (pid: number) => invoke<void>("hunter_kill_process", { pid }),
  hunterOpenInExplorer: (path: string) => invoke<void>("hunter_open_in_explorer", { path }),
  hunterSendActionToMain: (action: HunterMainAction) =>
    invoke<void>("hunter_send_action_to_main", { action }),

  isElevated: () => invoke<boolean>("system_is_elevated"),

  onProgress: (cb: (ev: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("bcu-progress", (e) => cb(e.payload)),

  onHunterAction: (cb: (action: HunterMainAction) => void): Promise<UnlistenFn> =>
    listen<HunterMainAction>("hunter-action", (e) => cb(e.payload)),
};

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let i = 0;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  return `${val.toFixed(val >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}
