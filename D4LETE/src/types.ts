export type AppCategory = "desktop" | "store" | "game" | "system";

export interface AppEntry {
  id: string;
  displayName: string;
  publisher: string;
  version: string;
  installDate?: string | null;
  estimatedSizeBytes: number;
  installLocation: string;
  uninstallString: string;
  quietUninstallString: string;
  quietPossible: boolean;
  uninstallPossible: boolean;
  uninstallerKind: string;
  category: AppCategory;
  isSystemComponent: boolean;
  isProtected: boolean;
  is64Bit: boolean;
  isOrphaned: boolean;
  registryPath: string;
  aboutUrl: string;
  startupCount: number;
  iconBase64?: string | null;
}

export interface UninstallResultItem {
  id: string;
  name: string;
  success: boolean;
  error?: string | null;
}

export interface UninstallBatchResponse {
  results: UninstallResultItem[];
  succeededIds: string[];
}

export interface JunkItem {
  id: string;
  name: string;
  category: string;
  kind: "file" | "folder" | "registry" | "startup" | "other";
  confidence: string;
  confidenceRaw: number;
  appName: string;
  details: string;
  recommended: boolean;
}

export interface DeleteJunkResponse {
  deleted: number;
  failed: { id: string; name: string; error: string }[];
}

export interface StartupEntry {
  id: string;
  programName: string;
  company: string;
  command: string;
  commandFilePath: string;
  parentShortName: string;
  parentLongName: string;
  fullLongName: string;
  disabled: boolean;
  kind: "registry" | "task" | "service" | "browser" | "folder" | "other";
  iconBase64?: string | null;
}

export interface HunterTargetInfo {
  hwnd: number;
  pid: number;
  processName: string;
  exePath: string;
  windowTitle: string;
  cursorX: number;
  cursorY: number;
}

export interface HunterMatch {
  app: AppEntry | null;
  startupEntries: {
    id: string;
    programName: string;
    disabled: boolean;
    command: string;
  }[];
}

export interface ProgressEvent {
  stage: string;
  current: number;
  total: number;
  message: string;
}

export interface HunterMainAction {
  type: "uninstall";
  appId: string;
  silent: boolean;
}
