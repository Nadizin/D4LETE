using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security;
using System.Security.AccessControl;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using Klocman.Extensions;
using Klocman.Forms.Tools;
using Klocman.IO;
using Klocman.Native;
using Klocman.Tools;
using Microsoft.VisualBasic.FileIO;
using Microsoft.Win32;
using UninstallTools;
using UninstallTools.Factory;
using UninstallTools.Junk;
using UninstallTools.Junk.Confidence;
using UninstallTools.Junk.Containers;
using UninstallTools.Startup;
using UninstallTools.Startup.Browser;
using UninstallTools.Startup.Normal;
using UninstallTools.Startup.Service;
using UninstallTools.Startup.Task;
using UninstallTools.Uninstaller;

namespace BcuBridge
{
    internal static class Program
    {
        private static TextWriter _jsonOut;
        private static readonly object _writeLock = new();

        private static readonly JsonSerializerOptions JsonOpts = new()
        {
            PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
            DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
            WriteIndented = false
        };

        private static readonly Dictionary<string, ApplicationUninstallerEntry> CachedApps = new(StringComparer.OrdinalIgnoreCase);
        private static List<ApplicationUninstallerEntry> CachedAppsList = new();
        private static readonly Dictionary<string, IJunkResult> CachedJunk = new(StringComparer.OrdinalIgnoreCase);
        private static readonly Dictionary<string, StartupEntryBase> CachedStartup = new(StringComparer.OrdinalIgnoreCase);
        private static readonly Dictionary<string, UwpStartupItem> CachedUwpStartup = new(StringComparer.OrdinalIgnoreCase);

        private sealed class UwpStartupItem
        {
            public string PackageFamilyName { get; set; }
            public string TaskId { get; set; }
            public string RegSubKey { get; set; }
            public string FullRegPath { get; set; }
            public string PackageRootFolder { get; set; }
            public bool Disabled { get; set; }
        }

        [STAThread]
        private static int Main(string[] args)
        {
            Thread.CurrentThread.CurrentCulture = CultureInfo.InvariantCulture;
            Thread.CurrentThread.CurrentUICulture = CultureInfo.InvariantCulture;

            try
            {
                Console.InputEncoding = new UTF8Encoding(false);
                Console.OutputEncoding = new UTF8Encoding(false);
            }
            catch { }

            _jsonOut = Console.Out;
            Console.SetOut(Console.Error);

            ConfigureBcu();

            if (args.Length > 0 && args[0] == "--test")
            {
                WriteJson(new { ok = true, data = "BcuBridge ready" });
                return 0;
            }

            if (args.Length > 0 && args[0] == "--self-test-registry")
            {
                RunRegistrySelfTest();
                WriteJson(new { ok = true, data = "Registry self-test passed" });
                return 0;
            }

            WriteJson(new { @event = "ready", version = "2.0.0" });

            string line;
            while ((line = Console.In.ReadLine()) != null)
            {
                line = line.TrimStart('\uFEFF');
                if (string.IsNullOrWhiteSpace(line)) continue;

                string reqId = null;
                try
                {
                    using var doc = JsonDocument.Parse(line);
                    var root = doc.RootElement;
                    reqId = root.TryGetProperty("id", out var idEl) ? idEl.GetString() : null;
                    var cmd = root.TryGetProperty("cmd", out var cmdEl) ? cmdEl.GetString() : "";
                    var payload = root.TryGetProperty("payload", out var payloadEl) ? payloadEl : default;

                    object result = cmd switch
                    {
                        "ping" => "pong",
                        "list_apps" => HandleListApps(reqId, payload),
                        "check_uninstall_preflight" => HandleCheckUninstallPreflight(payload),
                        "uninstall_apps" => HandleUninstallApps(reqId, payload),
                        "modify_app" => HandleModifyApp(payload),
                        "open_reg_key" => HandleOpenRegKey(payload),
                        "delete_reg_entry" => HandleDeleteRegEntry(payload),
                        "export_apps" => HandleExportApps(payload),
                        "scan_junk" => HandleScanJunk(reqId, payload),
                        "scan_program_files_junk" => HandleScanProgramFilesJunk(reqId),
                        "scan_folder_junk" => HandleScanFolderJunk(reqId, payload),
                        "delete_junk" => HandleDeleteJunk(payload),
                        "open_junk_item" => HandleOpenJunkItem(payload),
                        "export_junk" => HandleExportJunk(payload),
                        "list_startup" => HandleListStartup(),
                        "toggle_startup" => HandleToggleStartup(payload),
                        "delete_startup" => HandleDeleteStartup(payload),
                        "open_startup_location" => HandleOpenStartupLocation(payload),
                        "run_startup_item" => HandleRunStartupItem(payload),
                        "kill_startup_process" => HandleKillStartupProcess(payload),
                        "open_startup_registry" => HandleOpenStartupRegistry(payload),
                        "open_file_properties" => HandleOpenFileProperties(payload),
                        "open_windows_services" => HandleOpenWindowsServices(),
                        "scan_windows_junk" => HandleScanWindowsJunk(reqId),
                        "clean_windows_junk" => HandleCleanWindowsJunk(reqId, payload),
                        "flush_dns" => HandleFlushDns(),
                        "scan_browsers" => HandleScanBrowsers(reqId),
                        "clean_browsers" => HandleCleanBrowsers(reqId, payload),
                        "close_browser" => HandleCloseBrowser(payload),
                        "match_process" => HandleMatchProcess(payload),
                        "resolve_target" => HandleResolveTarget(payload),
                        "delete_shortcut" => HandleDeleteShortcut(payload),
                        "open_install_location" => HandleOpenInstallLocation(payload),
                        "create_restore_point" => HandleCreateRestorePoint(reqId, payload),
                        "pick_file" => HandlePickFile(payload),
                        "pick_folder" => HandlePickFolder(payload),
                        "pick_save_file" => HandlePickSaveFile(payload),
                        "exit" => "bye",
                        _ => throw new InvalidOperationException($"Comando desconhecido: {cmd}")
                    };

                    WriteJson(new { id = reqId, ok = true, data = result });

                    if (cmd == "exit") break;
                }
                catch (Exception ex)
                {
                    WriteJson(new { id = reqId, ok = false, error = ex.Message });
                }
            }

            return 0;
        }

        private static void ConfigureBcu()
        {
            PremadeDialogs.SuppressDialogs = true;
            UninstallToolsGlobalConfig.ScanRegistry = true;
            UninstallToolsGlobalConfig.ScanDrives = false;
            UninstallToolsGlobalConfig.ScanStoreApps = true;
            UninstallToolsGlobalConfig.ScanSteam = true;
            UninstallToolsGlobalConfig.ScanOculus = true;
            UninstallToolsGlobalConfig.ScanChocolatey = false;
            UninstallToolsGlobalConfig.ScanScoop = false;
            UninstallToolsGlobalConfig.ScanWinFeatures = false;
            UninstallToolsGlobalConfig.ScanWinUpdates = false;
            UninstallToolsGlobalConfig.ScanPreDefined = false;
            UninstallToolsGlobalConfig.EnableAppInfoCache = true;
        }

        private static bool GetBool(JsonElement payload, string name, bool defaultVal = false)
        {
            if (payload.ValueKind != JsonValueKind.Object) return defaultVal;
            if (!payload.TryGetProperty(name, out var el)) return defaultVal;
            return el.ValueKind == JsonValueKind.True || (el.ValueKind != JsonValueKind.False && defaultVal);
        }

        private static string GetStr(JsonElement payload, string name, string defaultVal = "")
        {
            if (payload.ValueKind != JsonValueKind.Object) return defaultVal;
            if (!payload.TryGetProperty(name, out var el) || el.ValueKind != JsonValueKind.String) return defaultVal;
            return el.GetString() ?? defaultVal;
        }

        private static void WriteJson(object obj)
        {
            var json = JsonSerializer.Serialize(obj, JsonOpts);
            lock (_writeLock)
            {
                _jsonOut.WriteLine(json);
                _jsonOut.Flush();
            }
        }

        private static void EmitProgress(string reqId, string stage, int current, int total, string message)
        {
            WriteJson(new
            {
                @event = "progress",
                id = reqId,
                data = new { stage, current, total, message }
            });
        }

        private sealed class StorePkgInfo
        {
            public string FullName { get; set; }
            public string Name { get; set; }
            public string DisplayName { get; set; }
            public string PublisherDisplayName { get; set; }
            public string InstalledPath { get; set; }
            public string EffectivePath { get; set; }
            public string EffectiveExternalPath { get; set; }
            public string LogoPath { get; set; }
            public DateTime InstalledDate { get; set; }
            public bool IsFramework { get; set; }
            public bool IsResourcePackage { get; set; }
            public bool IsSystemSignature { get; set; }
        }

        private static bool PassesStandardArpRegistryFilter(string registryPath, bool includeWinUpdates)
        {
            if (string.IsNullOrWhiteSpace(registryPath))
                return false;

            try
            {
                using var key = RegistryTools.OpenRegistryKey(registryPath, false);
                if (key == null)
                    return false;

                var displayName = key.GetValue("DisplayName") as string;
                if (string.IsNullOrWhiteSpace(displayName))
                    return false;

                var uninstallStr = key.GetValue("UninstallString") as string;
                var quietStr = key.GetValue("QuietUninstallString") as string;
                if (string.IsNullOrWhiteSpace(uninstallStr) && string.IsNullOrWhiteSpace(quietStr))
                    return false;

                var sysComp = key.GetValue("SystemComponent");
                if (sysComp != null)
                {
                    try
                    {
                        if (Convert.ToInt32(sysComp, CultureInfo.InvariantCulture) == 1)
                            return false;
                    }
                    catch { }
                }

                var parentKey = key.GetValue("ParentKeyName") as string;
                if (!string.IsNullOrWhiteSpace(parentKey))
                    return false;

                if (!includeWinUpdates)
                {
                    var releaseType = key.GetValue("ReleaseType") as string;
                    if (!string.IsNullOrWhiteSpace(releaseType))
                        return false;
                }

                return true;
            }
            catch
            {
                return false;
            }
        }

        private static Task<HashSet<string>> QueryNonRemovableAppxAsync()
        {
            return Task.Run(() =>
            {
                var set = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                try
                {
                    var psi = new ProcessStartInfo
                    {
                        FileName = "powershell.exe",
                        Arguments = "-NoProfile -NonInteractive -Command \"Get-AppxPackage | Where-Object { $_.NonRemovable } | ForEach-Object { $_.PackageFullName }\"",
                        RedirectStandardOutput = true,
                        RedirectStandardError = false,
                        UseShellExecute = false,
                        CreateNoWindow = true
                    };
                    using var proc = Process.Start(psi);
                    if (proc != null)
                    {
                        var output = proc.StandardOutput.ReadToEnd();
                        proc.WaitForExit(6000);
                        foreach (var line in output.Split(new[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries))
                        {
                            var trimmed = line.Trim();
                            if (!string.IsNullOrEmpty(trimmed))
                                set.Add(trimmed);
                        }
                    }
                }
                catch { }
                return set;
            });
        }

        private static Dictionary<string, StorePkgInfo> QueryUserStorePackages()
        {
            var map = new Dictionary<string, StorePkgInfo>(StringComparer.OrdinalIgnoreCase);
            try
            {
                var pm = new Windows.Management.Deployment.PackageManager();
                foreach (var pkg in pm.FindPackagesForUser(""))
                {
                    try
                    {
                        if (pkg.IsFramework || pkg.IsResourcePackage)
                            continue;

                        string installedPath = "";
                        try { installedPath = pkg.InstalledLocation?.Path ?? ""; } catch { }
                        string effectivePath = "";
                        try { effectivePath = pkg.EffectiveLocation?.Path ?? ""; } catch { }
                        string logoPath = "";
                        try { logoPath = pkg.Logo?.LocalPath ?? ""; } catch { }
                        DateTime installedDate = DateTime.MinValue;
                        try { installedDate = pkg.InstalledDate.LocalDateTime; } catch { }

                        var info = new StorePkgInfo
                        {
                            FullName = pkg.Id?.FullName ?? "",
                            Name = pkg.Id?.Name ?? "",
                            DisplayName = pkg.DisplayName ?? "",
                            PublisherDisplayName = pkg.PublisherDisplayName ?? "",
                            InstalledPath = installedPath,
                            EffectivePath = effectivePath,
                            EffectiveExternalPath = "",
                            LogoPath = logoPath,
                            InstalledDate = installedDate,
                            IsFramework = pkg.IsFramework,
                            IsResourcePackage = pkg.IsResourcePackage,
                            IsSystemSignature = pkg.SignatureKind == Windows.ApplicationModel.PackageSignatureKind.System
                        };
                        if (!string.IsNullOrEmpty(info.FullName))
                            map[info.FullName] = info;
                    }
                    catch { }
                }
            }
            catch { }
            return map;
        }

        private static bool IsExcludedStorePackage(string fullName, StorePkgInfo meta, HashSet<string> nonRemovableSet)
        {
            if (!string.IsNullOrWhiteSpace(fullName) && nonRemovableSet.Contains(fullName))
                return true;

            if (meta == null)
                return false;

            if (meta.IsFramework || meta.IsResourcePackage || meta.IsSystemSignature)
                return true;

            if (!string.IsNullOrWhiteSpace(meta.EffectiveExternalPath))
                return true;

            if (!string.IsNullOrWhiteSpace(meta.EffectivePath) &&
                !string.IsNullOrWhiteSpace(meta.InstalledPath) &&
                !PathTools.PathsEqual(meta.EffectivePath, meta.InstalledPath))
                return true;

            if (!string.IsNullOrWhiteSpace(meta.Name) &&
                meta.Name.StartsWith("Microsoft.LanguageExperiencePack", StringComparison.OrdinalIgnoreCase))
                return true;

            if (!string.IsNullOrWhiteSpace(meta.InstalledPath))
            {
                try
                {
                    var manifestPath = Path.Combine(meta.InstalledPath, "AppxManifest.xml");
                    if (File.Exists(manifestPath))
                    {
                        var raw = File.ReadAllText(manifestPath);
                        if (raw.IndexOf("AllowExternalContent", StringComparison.OrdinalIgnoreCase) >= 0 ||
                            raw.IndexOf("windows.localExperiencePack", StringComparison.OrdinalIgnoreCase) >= 0)
                            return true;
                    }
                }
                catch { }
            }

            return false;
        }

        private static Task RemoveStorePackageAsync(string fullName)
        {
            var pm = new Windows.Management.Deployment.PackageManager();
            var op = pm.RemovePackageAsync(fullName);
            using var done = new ManualResetEvent(false);
            op.Completed += (_, _) => done.Set();
            done.WaitOne();

            if (op.Status == Windows.Foundation.AsyncStatus.Error)
            {
                var res = op.GetResults();
                throw new IOException(string.IsNullOrWhiteSpace(res?.ErrorText) ? "Falha ao remover aplicativo da Store." : res.ErrorText);
            }
            if (op.Status == Windows.Foundation.AsyncStatus.Canceled)
                throw new OperationCanceledException("Remoção do aplicativo cancelada.");
            return Task.CompletedTask;
        }

        private static object HandleListApps(string reqId, JsonElement payload)
        {
            bool includeSystem = GetBool(payload, "includeSystem", false);
            bool includeWinFeatures = GetBool(payload, "includeWinFeatures", false);
            bool includeWinUpdates = GetBool(payload, "includeWinUpdates", false);
            bool scanDrives = GetBool(payload, "scanDrives", false);

            UninstallToolsGlobalConfig.ScanWinFeatures = includeWinFeatures;
            UninstallToolsGlobalConfig.ScanWinUpdates = includeWinUpdates;
            UninstallToolsGlobalConfig.ScanDrives = scanDrives;

            var nonRemovableTask = QueryNonRemovableAppxAsync();
            var userStorePkgs = QueryUserStorePackages();

            var lastEmit = Environment.TickCount64;
            var entries = ApplicationUninstallerFactory.GetUninstallerEntries(report =>
            {
                var now = Environment.TickCount64;
                if (now - lastEmit > 120)
                {
                    lastEmit = now;
                    EmitProgress(reqId, "scan_apps", report.CurrentCount, report.TotalCount,
                        report.Inner?.Message ?? report.Message ?? "Escaneando programas...");
                }
            }).ToList();

            HashSet<string> nonRemovableSet;
            try { nonRemovableSet = nonRemovableTask.GetAwaiter().GetResult(); }
            catch { nonRemovableSet = new HashSet<string>(StringComparer.OrdinalIgnoreCase); }

            // Fallback when StoreAppHelper.exe cannot run (e.g. non-elevated session)
            bool hasStoreFromFactory = entries.Any(e => e.UninstallerKind == UninstallerType.StoreApp);
            if (!hasStoreFromFactory && userStorePkgs.Count > 0)
            {
                var winDir = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
                foreach (var pkg in userStorePkgs.Values)
                {
                    if (string.IsNullOrWhiteSpace(pkg.InstalledPath) || !Directory.Exists(pkg.InstalledPath))
                        continue;

                    bool inWindowsDir = !string.IsNullOrWhiteSpace(winDir) &&
                        pkg.InstalledPath.StartsWith(winDir, StringComparison.OrdinalIgnoreCase);
                    bool sysComp = pkg.IsSystemSignature || inWindowsDir;

                    var cmd = $"powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"Remove-AppxPackage -Package '{pkg.FullName}'\"";
                    var sep = pkg.FullName.IndexOf('_');
                    var synthetic = new ApplicationUninstallerEntry
                    {
                        Comment = pkg.FullName,
                        CacheIdOverride = pkg.FullName,
                        RatingId = sep >= 0 ? pkg.FullName.Substring(0, sep) : pkg.FullName,
                        DisplayName = string.IsNullOrWhiteSpace(pkg.DisplayName) ? pkg.Name : pkg.DisplayName,
                        Publisher = pkg.PublisherDisplayName ?? "",
                        DisplayIcon = pkg.LogoPath ?? "",
                        UninstallString = cmd,
                        QuietUninstallString = cmd,
                        IsValid = true,
                        UninstallerKind = UninstallerType.StoreApp,
                        InstallLocation = pkg.InstalledPath,
                        InstallDate = pkg.InstalledDate,
                        IsProtected = pkg.IsSystemSignature,
                        SystemComponent = sysComp
                    };
                    entries.Add(synthetic);
                }
            }

            CachedApps.Clear();
            CachedAppsList = entries;

            var list = new List<AppDto>(entries.Count);
            int idx = 0;
            foreach (var entry in entries)
            {
                if (entry.UninstallerKind == UninstallerType.StoreApp)
                {
                    userStorePkgs.TryGetValue(entry.Comment ?? "", out var meta);
                    if (meta != null && !string.IsNullOrWhiteSpace(meta.DisplayName) &&
                        (string.IsNullOrWhiteSpace(entry.DisplayName) ||
                         entry.DisplayName.StartsWith("ms-resource:", StringComparison.OrdinalIgnoreCase) ||
                         entry.DisplayName.Equals(entry.Comment, StringComparison.OrdinalIgnoreCase)))
                    {
                        entry.DisplayName = meta.DisplayName;
                    }
                    if (meta != null && string.IsNullOrWhiteSpace(entry.DisplayIcon) && !string.IsNullOrWhiteSpace(meta.LogoPath))
                        entry.DisplayIcon = meta.LogoPath;

                    if (!includeSystem)
                    {
                        if (entry.SystemComponent || entry.IsProtected || IsExcludedStorePackage(entry.Comment, meta, nonRemovableSet))
                            continue;
                    }
                }
                else if (!includeSystem)
                {
                    if (entry.SystemComponent || (entry.IsUpdate && !includeWinUpdates))
                        continue;

                    if (!PassesStandardArpRegistryFilter(entry.RegistryPath, includeWinUpdates))
                        continue;
                }

                var hash = (uint)(entry.GetCacheId() ?? entry.DisplayName ?? "").GetHashCode();
                var id = $"app_{idx++}_{hash}";
                CachedApps[id] = entry;
                list.Add(MapApp(id, entry));
            }

            return list.OrderBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase).ToList();
        }

        private static AppDto MapApp(string id, ApplicationUninstallerEntry e)
        {
            string category = e.UninstallerKind switch
            {
                UninstallerType.StoreApp => "store",
                UninstallerType.Steam or UninstallerType.Oculus => "game",
                UninstallerType.WindowsFeature or UninstallerType.WindowsUpdate => "system",
                _ => e.SystemComponent ? "system" : "desktop"
            };

            long sizeBytes = 0;
            try
            {
                if (e.EstimatedSize != FileSize.Empty)
                    sizeBytes = e.EstimatedSize.GetKbSize() * 1024L;
            }
            catch { }

            string installDateStr = null;
            if (e.InstallDate != DateTime.MinValue && e.InstallDate.Year > 1990)
                installDateStr = e.InstallDate.ToString("yyyy-MM-dd");

            return new AppDto
            {
                Id = id,
                DisplayName = string.IsNullOrWhiteSpace(e.DisplayName) ? "(Sem nome)" : e.DisplayName.Trim(),
                Publisher = e.Publisher?.Trim() ?? "",
                Version = e.DisplayVersion?.Trim() ?? "",
                InstallDate = installDateStr,
                EstimatedSizeBytes = sizeBytes,
                InstallLocation = e.InstallLocation ?? "",
                UninstallerLocation = e.UninstallerLocation ?? "",
                UninstallString = e.UninstallString ?? "",
                QuietUninstallString = e.QuietUninstallString ?? "",
                ModifyPath = e.ModifyPath ?? "",
                ModifyPossible = !string.IsNullOrEmpty(e.ModifyPath),
                QuietPossible = e.QuietUninstallPossible,
                UninstallPossible = e.UninstallPossible,
                IsValid = e.IsValid,
                HasMsiGuid = e.BundleProviderKey != Guid.Empty,
                MsiGuid = e.BundleProviderKey != Guid.Empty ? e.BundleProviderKey.ToString("B") : "",
                UninstallerKind = e.UninstallerKind.ToString(),
                Category = category,
                IsSystemComponent = e.SystemComponent,
                IsProtected = e.IsProtected,
                Is64Bit = e.Is64Bit == MachineType.X64,
                IsOrphaned = e.IsOrphaned,
                IsUpdate = e.IsUpdate,
                RegistryPath = e.RegistryPath ?? "",
                AboutUrl = e.AboutUrl ?? "",
                Comment = e.Comment ?? "",
                StartupCount = e.StartupEntries?.Count() ?? 0,
                IconBase64 = TryExtractIconBase64(e)
            };
        }

        private static string TryExtractIconBase64(ApplicationUninstallerEntry e)
        {
            try
            {
                using var icon = e.GetIcon();
                if (icon != null)
                {
                    using var bmp = icon.ToBitmap();
                    using var resized = new Bitmap(bmp, new Size(32, 32));
                    using var ms = new MemoryStream();
                    resized.Save(ms, ImageFormat.Png);
                    return "data:image/png;base64," + Convert.ToBase64String(ms.ToArray());
                }
            }
            catch { }

            if (e.UninstallerKind == UninstallerType.StoreApp)
            {
                try
                {
                    if (!string.IsNullOrWhiteSpace(e.DisplayIcon) && File.Exists(e.DisplayIcon))
                    {
                        using var orig = new Bitmap(e.DisplayIcon);
                        using var resized = new Bitmap(orig, new Size(32, 32));
                        using var ms = new MemoryStream();
                        resized.Save(ms, ImageFormat.Png);
                        return "data:image/png;base64," + Convert.ToBase64String(ms.ToArray());
                    }
                }
                catch { }
                return TryExtractPngLogoBase64(e.InstallLocation);
            }

            return null;
        }

        private static string TryExtractFileIconBase64(string filePath)
        {
            if (string.IsNullOrWhiteSpace(filePath) || !File.Exists(filePath))
                return null;
            try
            {
                using var icon = Icon.ExtractAssociatedIcon(filePath);
                if (icon == null) return null;
                using var bmp = icon.ToBitmap();
                using var resized = new Bitmap(bmp, new Size(32, 32));
                using var ms = new MemoryStream();
                resized.Save(ms, ImageFormat.Png);
                return "data:image/png;base64," + Convert.ToBase64String(ms.ToArray());
            }
            catch
            {
                return null;
            }
        }

        private static object HandleCreateRestorePoint(string reqId, JsonElement payload)
        {
            var desc = GetStr(payload, "description", "D4LETE - Ponto de Restauração");
            if (string.IsNullOrWhiteSpace(desc))
                desc = "D4LETE - Ponto de Restauração";

            EmitProgress(reqId, "restore_point", 0, 1, "Criando ponto de restauração do Windows...");

            if (!SysRestore.SysRestoreAvailable())
                throw new InvalidOperationException("A Restauração do Sistema está desativada ou indisponível no Windows.");

            var status = SysRestore.StartRestore(desc, out long seqNum, 0);
            if (status != 0)
                throw new InvalidOperationException($"Não foi possível criar o ponto de restauração (código {status}). Execute o D4LETE como Administrador.");

            SysRestore.EndRestore(seqNum);
            return new { created = true, sequenceNumber = seqNum, description = desc };
        }

        private static List<RunningProcessDto> FindRunningProcessesForLocations(IEnumerable<string> rawLocations)
        {
            var filters = rawLocations
                .Where(s => !string.IsNullOrWhiteSpace(s))
                .Select(EnsureTrailingSeparator)
                .Where(s => s.Length > 3)
                .Distinct(StringComparer.OrdinalIgnoreCase)
                .ToList();

            var found = new List<RunningProcessDto>();
            if (filters.Count == 0) return found;

            string sysDir = "";
            try { sysDir = EnsureTrailingSeparator(Environment.GetFolderPath(Environment.SpecialFolder.System)); } catch { }
            int myPid = Environment.ProcessId;

            foreach (var pr in Process.GetProcesses())
            {
                try
                {
                    if (pr.Id == myPid || pr.HasExited) continue;
                    var fname = pr.MainModule?.FileName;
                    if (string.IsNullOrWhiteSpace(fname)) continue;
                    if (!string.IsNullOrEmpty(sysDir) && fname.StartsWith(sysDir, StringComparison.OrdinalIgnoreCase)) continue;

                    bool match = filters.Any(f => fname.StartsWith(f, StringComparison.OrdinalIgnoreCase) ||
                                                  Path.GetDirectoryName(fname)?.Equals(f.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase) == true);
                    if (match)
                    {
                        found.Add(new RunningProcessDto
                        {
                            Pid = pr.Id,
                            Name = pr.ProcessName,
                            ExePath = fname
                        });
                    }
                }
                catch { }
            }

            return found;
        }

        private static object HandleCheckUninstallPreflight(JsonElement payload)
        {
            var ids = payload.GetProperty("ids").EnumerateArray().Select(x => x.GetString()).Where(x => x != null).ToList();
            var idSet = new HashSet<string>(ids, StringComparer.OrdinalIgnoreCase);
            var targets = ids.Where(CachedApps.ContainsKey).Select(id => CachedApps[id]).ToList();

            var relatedApps = new List<AppDto>();
            var relatedIds = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            foreach (var kv in CachedApps)
            {
                if (idSet.Contains(kv.Key)) continue;
                var candidate = kv.Value;
                if (candidate.SystemComponent || candidate.IsProtected) continue;

                if (targets.Any(t => ApplicationEntryTools.AreEntriesRelated(t, candidate, -3)))
                {
                    if (relatedIds.Add(kv.Key))
                        relatedApps.Add(MapApp(kv.Key, candidate));
                }
            }

            var locs = targets.SelectMany(e => new[] { e.InstallLocation, e.UninstallerLocation });
            var running = FindRunningProcessesForLocations(locs);

            return new
            {
                relatedApps = relatedApps.OrderBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase).ToList(),
                runningProcesses = running
            };
        }

        private static IEnumerable<(string id, ApplicationUninstallerEntry entry)> SortTargetsIntelligently(
            List<(string id, ApplicationUninstallerEntry entry)> targets)
        {
            return targets
                .OrderBy(t => t.entry.UninstallerKind == UninstallerType.SimpleDelete)
                .ThenBy(t => t.entry.QuietUninstallPossible)
                .ThenBy(t => t.entry.IsUpdate)
                .ThenBy(t => t.entry.SystemComponent)
                .ThenBy(t => t.entry.IsProtected)
                .ThenByDescending(t => t.entry.UninstallerKind == UninstallerType.Msiexec)
                .ThenByDescending(t =>
                {
                    try { return t.entry.EstimatedSize.GetKbSize(true); }
                    catch { return 0L; }
                });
        }

        private const uint TH32CS_SNAPPROCESS = 0x00000002;

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct PROCESSENTRY32W
        {
            public uint dwSize;
            public uint cntUsage;
            public uint th32ProcessID;
            public UIntPtr th32DefaultHeapID;
            public uint th32ModuleID;
            public uint cntThreads;
            public uint th32ParentProcessID;
            public int pcPriClassBase;
            public uint dwFlags;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
            public string szExeFile;
        }

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr CreateToolhelp32Snapshot(uint dwFlags, uint th32ProcessID);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool Process32FirstW(IntPtr hSnapshot, ref PROCESSENTRY32W lppe);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool Process32NextW(IntPtr hSnapshot, ref PROCESSENTRY32W lppe);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr hObject);

        private static readonly HashSet<string> IgnoredDescendantProcesses = new(StringComparer.OrdinalIgnoreCase)
        {
            "explorer", "steam", "steamwebhelper", "gameoverlayui",
            "epicgameslauncher", "upc", "ubisoftconnect", "eadesktop", "battlenet",
            "creative cloud", "ccxprocess", "adobe desktop service",
            "chrome", "msedge", "firefox", "opera", "brave", "vivaldi",
            "conhost"
        };

        private static Dictionary<int, (int parentPid, string exeName)> SnapshotProcessTree()
        {
            var map = new Dictionary<int, (int, string)>();
            var snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if (snap == IntPtr.Zero || snap == new IntPtr(-1))
                return map;

            try
            {
                var pe = new PROCESSENTRY32W { dwSize = (uint)Marshal.SizeOf<PROCESSENTRY32W>() };
                if (Process32FirstW(snap, ref pe))
                {
                    do
                    {
                        var exe = Path.GetFileNameWithoutExtension(pe.szExeFile ?? "");
                        map[(int)pe.th32ProcessID] = ((int)pe.th32ParentProcessID, exe);
                    }
                    while (Process32NextW(snap, ref pe));
                }
            }
            finally
            {
                CloseHandle(snap);
            }
            return map;
        }

        private static int WaitForProcessTree(Process rootProc)
        {
            if (rootProc == null) return 0;

            int rootPid = 0;
            try { rootPid = rootProc.Id; } catch { }

            var tracked = new Dictionary<int, long>();
            long nowMs = Environment.TickCount64;
            if (rootPid > 0)
                tracked[rootPid] = nowMs;

            int idleCycles = 0;
            while (true)
            {
                nowMs = Environment.TickCount64;
                var snap = SnapshotProcessTree();

                bool added;
                do
                {
                    added = false;
                    foreach (var kv in snap)
                    {
                        int pid = kv.Key;
                        int ppid = kv.Value.parentPid;
                        string exe = kv.Value.exeName;
                        if (pid <= 4 || tracked.ContainsKey(pid)) continue;
                        if (IgnoredDescendantProcesses.Contains(exe)) continue;
                        if (tracked.TryGetValue(ppid, out long parentLastAlive) && (nowMs - parentLastAlive) <= 2500)
                        {
                            tracked[pid] = nowMs;
                            added = true;
                        }
                    }
                } while (added);

                int liveCount = 0;
                foreach (var pid in tracked.Keys.ToList())
                {
                    if (snap.ContainsKey(pid))
                    {
                        tracked[pid] = nowMs;
                        liveCount++;
                    }
                }

                if (liveCount > 0)
                {
                    idleCycles = 0;
                }
                else
                {
                    idleCycles++;
                    if (idleCycles >= 3)
                        break;
                }

                Thread.Sleep(250);
            }

            try
            {
                rootProc.WaitForExit(1000);
                return rootProc.HasExited ? rootProc.ExitCode : 0;
            }
            catch
            {
                return 0;
            }
        }

        private static object HandleUninstallApps(string reqId, JsonElement payload)
        {
            var ids = payload.GetProperty("ids").EnumerateArray().Select(x => x.GetString()).Where(x => x != null).ToList();
            bool silent = GetBool(payload, "silent", false);
            bool simulate = GetBool(payload, "simulate", false);
            bool createRestorePoint = GetBool(payload, "createRestorePoint", false);
            bool intelligentSort = GetBool(payload, "intelligentSort", true);
            bool autoKillProcesses = GetBool(payload, "autoKillProcesses", false);
            bool retryFailedQuiet = GetBool(payload, "retryFailedQuiet", true);
            bool ignoreProtection = GetBool(payload, "ignoreProtection", false);
            bool concurrent = GetBool(payload, "concurrent", false);

            bool restorePointCreated = false;
            string restorePointError = null;

            if (createRestorePoint && !simulate && ids.Count > 0)
            {
                EmitProgress(reqId, "restore_point", 0, ids.Count, "Criando ponto de restauração do Windows...");
                try
                {
                    if (SysRestore.SysRestoreAvailable())
                    {
                        var firstName = CachedApps.TryGetValue(ids[0], out var firstApp) ? firstApp.DisplayName : "Programas";
                        var desc = ids.Count == 1
                            ? $"D4LETE: Antes de remover {firstName}"
                            : $"D4LETE: Antes de remover {ids.Count} programas";
                        var status = SysRestore.StartRestore(desc, out long seqNum, 0);
                        if (status == 0)
                        {
                            SysRestore.EndRestore(seqNum);
                            restorePointCreated = true;
                        }
                        else
                        {
                            restorePointError = $"Código {status} (execute como Administrador para criar pontos de restauração).";
                        }
                    }
                    else
                    {
                        restorePointError = "Restauração do Sistema desativada no Windows.";
                    }
                }
                catch (Exception ex)
                {
                    restorePointError = ex.Message;
                }
            }

            var results = new List<object>();
            var succeededIds = new List<string>();
            var resolved = new List<(string id, ApplicationUninstallerEntry entry)>();
            int interactiveUsed = !silent ? 1 : 0;

            foreach (var id in ids)
            {
                if (!CachedApps.TryGetValue(id, out var entry))
                {
                    results.Add(new { id, name = id, success = false, error = "Programa não encontrado no cache." });
                    continue;
                }
                if (entry.IsProtected && !ignoreProtection)
                {
                    results.Add(new { id, name = entry.DisplayName, success = false, error = "Item protegido (ative 'Ignorar proteção' se desejar forçar)." });
                    continue;
                }
                resolved.Add((id, entry));
            }

            if (intelligentSort && resolved.Count > 1)
                resolved = SortTargetsIntelligently(resolved).ToList();

            if (autoKillProcesses && !simulate && resolved.Count > 0)
            {
                EmitProgress(reqId, "uninstall", 0, resolved.Count, "Encerrando processos em execução dos alvos...");
                var locs = resolved.SelectMany(x => new[] { x.entry.InstallLocation, x.entry.UninstallerLocation });
                foreach (var p in FindRunningProcessesForLocations(locs))
                {
                    try
                    {
                        using var proc = Process.GetProcessById(p.Pid);
                        proc.Kill();
                        proc.WaitForExit(2000);
                    }
                    catch { }
                }
            }

            object ExecuteSingle((string id, ApplicationUninstallerEntry entry) target, int index, int total)
            {
                EmitProgress(reqId, "uninstall", index, total,
                    simulate ? $"Simulando remoção de {target.entry.DisplayName}..." : $"Desinstalando {target.entry.DisplayName}...");

                if (simulate)
                {
                    Thread.Sleep(550);
                    return new { target.id, name = target.entry.DisplayName, success = true, error = (string)null };
                }

                try
                {
                    if (target.entry.UninstallerKind == UninstallerType.StoreApp &&
                        !string.IsNullOrWhiteSpace(target.entry.Comment) &&
                        (target.entry.UninstallString ?? "").StartsWith("powershell.exe", StringComparison.OrdinalIgnoreCase))
                    {
                        RemoveStorePackageAsync(target.entry.Comment).GetAwaiter().GetResult();
                        return new { target.id, name = target.entry.DisplayName, success = true, error = (string)null };
                    }

                    using var proc = target.entry.RunUninstaller(silent, false);
                    int exitCode = WaitForProcessTree(proc);

                    if (silent && exitCode != 0 && retryFailedQuiet && target.entry.UninstallPossible)
                    {
                        Interlocked.Exchange(ref interactiveUsed, 1);
                        EmitProgress(reqId, "uninstall", index, total, $"Tentando modo interativo em {target.entry.DisplayName}...");
                        using var retryProc = target.entry.RunUninstaller(false, false);
                        WaitForProcessTree(retryProc);
                    }

                    return new { target.id, name = target.entry.DisplayName, success = true, error = (string)null };
                }
                catch (System.ComponentModel.Win32Exception wex) when (wex.NativeErrorCode == 1223)
                {
                    return new { target.id, name = target.entry.DisplayName, success = false, error = "Operação cancelada pelo usuário (UAC)." };
                }
                catch (Exception ex)
                {
                    if (silent && retryFailedQuiet && target.entry.UninstallPossible)
                    {
                        try
                        {
                            Interlocked.Exchange(ref interactiveUsed, 1);
                            EmitProgress(reqId, "uninstall", index, total, $"Tentando modo interativo em {target.entry.DisplayName}...");
                            using var retryProc = target.entry.RunUninstaller(false, false);
                            WaitForProcessTree(retryProc);
                            return new { target.id, name = target.entry.DisplayName, success = true, error = (string)null };
                        }
                        catch (Exception ex2)
                        {
                            return new { target.id, name = target.entry.DisplayName, success = false, error = ex2.Message };
                        }
                    }
                    return new { target.id, name = target.entry.DisplayName, success = false, error = ex.Message };
                }
            }

            int totalCount = resolved.Count;
            if (concurrent && !simulate && resolved.Count > 1)
            {
                var quietItems = resolved.Where(r => r.entry.QuietUninstallPossible).ToList();
                var loudItems = resolved.Where(r => !r.entry.QuietUninstallPossible).ToList();
                int doneIdx = 0;

                if (loudItems.Count > 0)
                    Interlocked.Exchange(ref interactiveUsed, 1);

                foreach (var l in loudItems)
                {
                    int idx = Interlocked.Increment(ref doneIdx);
                    dynamic r = ExecuteSingle(l, idx, totalCount);
                    results.Add((object)r);
                    if ((bool)r.success) succeededIds.Add((string)r.id);
                }

                if (quietItems.Count > 0)
                {
                    var lockObj = new object();
                    Parallel.ForEach(quietItems, new ParallelOptions { MaxDegreeOfParallelism = 2 }, item =>
                    {
                        int idx = Interlocked.Increment(ref doneIdx);
                        dynamic r = ExecuteSingle(item, idx, totalCount);
                        lock (lockObj)
                        {
                            results.Add((object)r);
                            if ((bool)r.success) succeededIds.Add((string)r.id);
                        }
                    });
                }
            }
            else
            {
                for (int i = 0; i < resolved.Count; i++)
                {
                    dynamic r = ExecuteSingle(resolved[i], i + 1, totalCount);
                    results.Add((object)r);
                    if ((bool)r.success) succeededIds.Add((string)r.id);
                }
            }

            bool usedInteractive = interactiveUsed != 0;
            return new { results, succeededIds, restorePointCreated, restorePointError, usedInteractive };
        }

        private static object HandleModifyApp(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            if (!CachedApps.TryGetValue(id, out var entry))
                throw new InvalidOperationException("Programa não encontrado.");
            if (string.IsNullOrEmpty(entry.ModifyPath))
                throw new InvalidOperationException("Este programa não possui comando de modificação/reparo.");

            var psi = ProcessTools.SeparateArgsFromCommand(entry.ModifyPath).ToProcessStartInfo();
            psi.UseShellExecute = true;
            Process.Start(psi);
            return new { started = true };
        }

        private static object HandleOpenRegKey(JsonElement payload)
        {
            var path = GetStr(payload, "path");
            if (string.IsNullOrEmpty(path))
            {
                var id = GetStr(payload, "id");
                if (!CachedApps.TryGetValue(id, out var entry))
                    throw new InvalidOperationException("Programa não encontrado.");
                path = entry.RegistryPath;
            }
            if (string.IsNullOrWhiteSpace(path))
                throw new InvalidOperationException("Este item não possui chave de registro associada.");

            RegistryTools.OpenRegKeyInRegedit(path);
            return new { opened = true, path };
        }

        private static object HandleDeleteRegEntry(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            if (!CachedApps.TryGetValue(id, out var entry))
                throw new InvalidOperationException("Programa não encontrado.");
            if (string.IsNullOrWhiteSpace(entry.RegistryPath))
                throw new InvalidOperationException("Este item não possui entrada no registro para remover.");

            DeleteRegistryKeyRobust(entry.RegistryPath);
            CachedApps.Remove(id);
            return new { deleted = true };
        }

        private static object HandleExportApps(JsonElement payload)
        {
            var outPath = GetStr(payload, "path");
            var format = GetStr(payload, "format", "csv").ToLowerInvariant();
            if (string.IsNullOrWhiteSpace(outPath))
                throw new InvalidOperationException("Caminho de destino inválido.");

            var items = CachedApps.Values.OrderBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase).ToList();
            if (format == "csv")
            {
                var sb = new StringBuilder();
                sb.AppendLine("Nome;Fabricante;Versao;TamanhoKB;DataInstalacao;Tipo;LocalInstalacao;ChaveRegistro");
                foreach (var a in items)
                {
                    static string Esc(string s) => "\"" + (s ?? "").Replace("\"", "\"\"") + "\"";
                    long kb = 0;
                    try { kb = a.EstimatedSize.GetKbSize(); } catch { }
                    var dt = a.InstallDate > new DateTime(1990, 1, 1) ? a.InstallDate.ToString("yyyy-MM-dd") : "";
                    sb.AppendLine(string.Join(";",
                        Esc(a.DisplayName), Esc(a.Publisher), Esc(a.DisplayVersion),
                        kb.ToString(), Esc(dt), Esc(a.UninstallerKind.ToString()),
                        Esc(a.InstallLocation), Esc(a.RegistryPath)));
                }
                File.WriteAllText(outPath, sb.ToString(), new UTF8Encoding(true));
            }
            else
            {
                var sb = new StringBuilder();
                sb.AppendLine($"D4LETE - Relatório de Programas ({DateTime.Now:yyyy-MM-dd HH:mm:ss})");
                sb.AppendLine($"Total: {items.Count} programa(s)");
                sb.AppendLine(new string('=', 72));
                foreach (var a in items)
                {
                    sb.AppendLine($"{a.DisplayName} [{a.DisplayVersion}] - {a.Publisher}");
                    if (!string.IsNullOrEmpty(a.InstallLocation))
                        sb.AppendLine($"   Pasta: {a.InstallLocation}");
                    if (!string.IsNullOrEmpty(a.UninstallString))
                        sb.AppendLine($"   Comando: {a.UninstallString}");
                }
                File.WriteAllText(outPath, sb.ToString(), new UTF8Encoding(true));
            }

            return new { exported = items.Count, path = outPath };
        }

        private static long FastMeasureJunkSize(IJunkResult item)
        {
            if (item is not FileSystemJunk fsj || fsj.Path == null) return 0;
            try
            {
                if (fsj.Path is FileInfo fi && fi.Exists)
                    return fi.Length;

                if (fsj.Path is DirectoryInfo di && di.Exists)
                {
                    long total = 0;
                    int filesSeen = 0;
                    var sw = Stopwatch.StartNew();
                    var stack = new Stack<DirectoryInfo>();
                    stack.Push(di);
                    while (stack.Count > 0 && filesSeen < 450 && sw.ElapsedMilliseconds < 120)
                    {
                        var cur = stack.Pop();
                        try
                        {
                            foreach (var f in cur.EnumerateFiles())
                            {
                                total += f.Length;
                                filesSeen++;
                                if (filesSeen >= 450 || sw.ElapsedMilliseconds >= 120) break;
                            }
                            foreach (var sub in cur.EnumerateDirectories())
                            {
                                if ((sub.Attributes & FileAttributes.ReparsePoint) == 0)
                                    stack.Push(sub);
                            }
                        }
                        catch { }
                    }
                    return total;
                }
            }
            catch { }
            return 0;
        }

        private static List<object> CacheAndMapJunk(IEnumerable<IJunkResult> junkItems)
        {
            var list = junkItems.ToList();
            CachedJunk.Clear();
            var output = new List<object>(list.Count);
            int idx = 0;

            foreach (var item in list)
            {
                var jid = $"junk_{idx++}";
                CachedJunk[jid] = item;

                string kind = item switch
                {
                    FileSystemJunk fsj => fsj.Path is DirectoryInfo ? "folder" : "file",
                    RegistryKeyJunk or RegistryValueJunk => "registry",
                    StartupJunkNode => "startup",
                    RunProcessJunk => "process",
                    _ => "other"
                };

                string subKind = item switch
                {
                    FileSystemJunk fsj => fsj.Path is DirectoryInfo ? "folder" : "file",
                    RegistryValueJunk => "reg_value",
                    RegistryKeyJunk => "reg_key",
                    StartupJunkNode => "startup",
                    RunProcessJunk => "process",
                    _ => "other"
                };

                var confLevel = item.Confidence.GetConfidence();
                bool isDirectTargetFolder = item is FileSystemJunk fs && item.Source == null && fs.Path is DirectoryInfo;
                var effectiveConf = isDirectTargetFolder && confLevel == ConfidenceLevel.Unknown
                    ? ConfidenceLevel.Good
                    : confLevel;
                var reasons = item.Confidence.ConfidenceParts
                    .Where(p => !string.IsNullOrWhiteSpace(p.Reason))
                    .Select(p => $"{(p.Change >= 0 ? "+" : "")}{p.Change}: {p.Reason}")
                    .ToArray();
                if (isDirectTargetFolder && reasons.Length == 0)
                    reasons = new[] { "+4: Pasta alvo selecionada diretamente pelo usuário" };

                output.Add(new
                {
                    id = jid,
                    name = item.GetDisplayName(),
                    category = item.Source?.CategoryName ?? "Pasta Alvo",
                    kind,
                    subKind,
                    confidence = effectiveConf.ToString(),
                    confidenceRaw = item.Confidence.GetRawConfidence(),
                    confidenceReasons = reasons,
                    sizeBytes = FastMeasureJunkSize(item),
                    appName = item.Application?.DisplayName ?? "",
                    details = item.ToLongString(),
                    recommended = effectiveConf == ConfidenceLevel.VeryGood || effectiveConf == ConfidenceLevel.Good
                });
            }

            return output;
        }

        private static bool JunkItemStillExists(IJunkResult item)
        {
            try
            {
                // Order is critical: RegistryValueJunk inherits from RegistryKeyJunk.
                if (item is RegistryValueJunk rvj)
                {
                    using var key = RegistryTools.OpenRegistryKey(rvj.FullRegKeyPath, false);
                    if (key == null) return false;
                    var targetName = rvj.ValueName ?? "";
                    return key.GetValueNames().Any(n => string.Equals(n, targetName, StringComparison.OrdinalIgnoreCase));
                }
                else if (item is RegistryKeyJunk rkj)
                {
                    return rkj.RegKeyExists();
                }
                else if (item is FileSystemJunk fsj)
                {
                    var full = fsj.Path?.FullName;
                    return !string.IsNullOrWhiteSpace(full) && (File.Exists(full) || Directory.Exists(full));
                }
            }
            catch { }
            return true;
        }

        private static object HandleScanJunk(string reqId, JsonElement payload)
        {
            var ids = payload.GetProperty("ids").EnumerateArray().Select(x => x.GetString()).Where(x => x != null).ToList();
            var targets = ids.Where(CachedApps.ContainsKey).Select(id => CachedApps[id]).ToList();

            if (targets.Count == 0)
                return new List<object>();

            var validAll = CachedAppsList.Where(y => y.RegKeyStillExists()).ToList();
            var lastEmit = Environment.TickCount64;
            var junkItems = JunkManager.FindJunk(targets, validAll, report =>
            {
                var now = Environment.TickCount64;
                if (now - lastEmit > 120)
                {
                    lastEmit = now;
                    EmitProgress(reqId, "scan_junk", report.CurrentCount, report.TotalCount,
                        report.Message ?? "Procurando arquivos e registros residuais...");
                }
            }).Where(JunkItemStillExists).ToList();

            return CacheAndMapJunk(junkItems);
        }

        private static object HandleScanProgramFilesJunk(string reqId)
        {
            EmitProgress(reqId, "scan_junk", 0, 1, "Analisando pastas órfãs em Arquivos de Programas...");
            var validAll = CachedAppsList.Where(y => y.RegKeyStillExists()).ToList();
            var junkItems = JunkManager.FindProgramFilesJunk(validAll);
            return CacheAndMapJunk(junkItems);
        }

        private static object HandleScanFolderJunk(string reqId, JsonElement payload)
        {
            var folderPath = GetStr(payload, "folderPath").Trim().Trim('"');
            if (string.IsNullOrWhiteSpace(folderPath))
                throw new InvalidOperationException("Caminho da pasta vazio.");

            if (File.Exists(folderPath))
                folderPath = Path.GetDirectoryName(folderPath) ?? folderPath;

            if (!Directory.Exists(folderPath))
                throw new InvalidOperationException("A pasta especificada não existe.");

            var dirInfo = new DirectoryInfo(folderPath);
            if (UninstallToolsGlobalConfig.IsSystemDirectory(dirInfo) || UninstallToolsGlobalConfig.IsKnownFolder(dirInfo))
                throw new InvalidOperationException("Pasta protegida do sistema! Remoção bloqueada por segurança.");

            EmitProgress(reqId, "scan_junk", 0, 1, $"Analisando resíduos relacionados a {dirInfo.Name}...");

            var validAll = CachedAppsList.Where(y => y.RegKeyStillExists()).ToList();
            var matchedEntries = DirectoryFactory.TryCreateFromDirectory(dirInfo, Array.Empty<string>()).ToList();
            if (matchedEntries.Count == 0)
            {
                matchedEntries = CachedAppsList
                    .Where(a => !string.IsNullOrEmpty(a.InstallLocation) && PathTools.PathsEqual(a.InstallLocation, dirInfo.FullName))
                    .ToList();
            }

            if (matchedEntries.Count == 0)
            {
                var synthetic = new ApplicationUninstallerEntry
                {
                    DisplayName = dirInfo.Name,
                    InstallLocation = dirInfo.FullName,
                    UninstallerKind = UninstallerType.SimpleDelete
                };
                matchedEntries.Add(synthetic);
            }

            var found = JunkManager.FindJunk(matchedEntries, validAll, report =>
            {
                EmitProgress(reqId, "scan_junk", report.CurrentCount, report.TotalCount,
                    report.Message ?? "Varrendo arquivos e registros da pasta...");
            }).ToList();

            bool hasTargetDir = found.OfType<FileSystemJunk>().Any(f => PathTools.PathsEqual(f.Path.FullName, dirInfo.FullName));
            FileSystemJunk extraRoot = null;
            if (!hasTargetDir)
            {
                extraRoot = new FileSystemJunk(dirInfo, matchedEntries[0], null);
                found.Insert(0, extraRoot);
            }

            var mapped = CacheAndMapJunk(found);
            return mapped;
        }

        private static (string parent, string name) SplitRegistryPath(string fullPath)
        {
            var trimmed = (fullPath ?? string.Empty).Trim().TrimEnd('\\');
            var idx = trimmed.LastIndexOf('\\');
            if (idx < 0)
                return (string.Empty, trimmed);
            return (trimmed.Substring(0, idx), trimmed.Substring(idx + 1));
        }

        private static string HiveToCanonicalName(RegistryHive hive) => hive switch
        {
            RegistryHive.LocalMachine => "HKEY_LOCAL_MACHINE",
            RegistryHive.CurrentUser => "HKEY_CURRENT_USER",
            RegistryHive.ClassesRoot => "HKEY_CLASSES_ROOT",
            RegistryHive.Users => "HKEY_USERS",
            RegistryHive.CurrentConfig => "HKEY_CURRENT_CONFIG",
            _ => hive.ToString()
        };

        private static bool TryParseRegistryPath(string fullPath, out RegistryHive hive, out string subPath)
        {
            hive = RegistryHive.CurrentUser;
            subPath = string.Empty;
            if (string.IsNullOrWhiteSpace(fullPath))
                return false;

            var trimmed = fullPath.Trim().TrimEnd('\\');
            var idx = trimmed.IndexOf('\\');
            var root = (idx < 0 ? trimmed : trimmed.Substring(0, idx)).ToUpperInvariant();
            subPath = idx < 0 ? string.Empty : trimmed.Substring(idx + 1).TrimStart('\\');

            switch (root)
            {
                case "HKEY_LOCAL_MACHINE":
                case "HKLM":
                    hive = RegistryHive.LocalMachine;
                    return true;
                case "HKEY_CURRENT_USER":
                case "HKCU":
                    hive = RegistryHive.CurrentUser;
                    return true;
                case "HKEY_CLASSES_ROOT":
                case "HKCR":
                    hive = RegistryHive.ClassesRoot;
                    return true;
                case "HKEY_USERS":
                case "HKU":
                case "HKUS":
                    hive = RegistryHive.Users;
                    return true;
                case "HKEY_CURRENT_CONFIG":
                case "HKCC":
                    hive = RegistryHive.CurrentConfig;
                    return true;
                default:
                    return false;
            }
        }

        private static List<(RegistryHive hive, string subPath)> ExpandRegistryTargets(string fullPath)
        {
            var result = new List<(RegistryHive hive, string subPath)>();
            if (!TryParseRegistryPath(fullPath, out var hive, out var subPath))
                return result;

            if (hive == RegistryHive.ClassesRoot && !string.IsNullOrEmpty(subPath))
            {
                result.Add((RegistryHive.CurrentUser, @"Software\Classes\" + subPath));
                result.Add((RegistryHive.LocalMachine, @"SOFTWARE\Classes\" + subPath));
            }
            else
            {
                result.Add((hive, subPath));
            }
            return result;
        }

        private static bool RegistryKeyExistsExact(RegistryHive hive, string subPath)
        {
            if (string.IsNullOrEmpty(subPath))
                return true;

            foreach (var view in new[] { RegistryView.Registry64, RegistryView.Registry32 })
            {
                try
                {
                    using var baseKey = RegistryKey.OpenBaseKey(hive, view);
                    using var key = baseKey.OpenSubKey(subPath, false);
                    if (key != null)
                        return true;
                }
                catch (SecurityException) { return true; }
                catch (UnauthorizedAccessException) { return true; }
                catch { }
            }
            return false;
        }

        private static bool RegistryValueExistsExact(RegistryHive hive, string subPath, string valueName, out string exactName)
        {
            exactName = valueName ?? string.Empty;
            var target = valueName ?? string.Empty;
            foreach (var view in new[] { RegistryView.Registry64, RegistryView.Registry32 })
            {
                try
                {
                    using var baseKey = RegistryKey.OpenBaseKey(hive, view);
                    using var key = baseKey.OpenSubKey(subPath, false);
                    if (key == null) continue;
                    foreach (var n in key.GetValueNames())
                    {
                        if (string.Equals(n, target, StringComparison.OrdinalIgnoreCase))
                        {
                            exactName = n;
                            return true;
                        }
                    }
                    if (string.IsNullOrEmpty(target) && key.GetValue(string.Empty) != null)
                    {
                        exactName = string.Empty;
                        return true;
                    }
                }
                catch (SecurityException) { return true; }
                catch (UnauthorizedAccessException) { return true; }
                catch { }
            }
            return false;
        }

        private static bool TryRunRegDelete(string args, out string stderr)
        {
            stderr = string.Empty;
            try
            {
                var psi = new ProcessStartInfo("reg.exe", args)
                {
                    CreateNoWindow = true,
                    UseShellExecute = false,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true
                };
                using var proc = Process.Start(psi);
                if (proc == null)
                {
                    stderr = "Falha ao iniciar reg.exe.";
                    return false;
                }
                var errTask = proc.StandardError.ReadToEndAsync();
                _ = proc.StandardOutput.ReadToEndAsync();
                if (!proc.WaitForExit(10000))
                {
                    try { proc.Kill(); } catch { }
                    stderr = "Tempo esgotado ao executar reg.exe.";
                    return false;
                }
                stderr = (errTask.GetAwaiter().GetResult() ?? string.Empty).Trim();
                return proc.ExitCode == 0;
            }
            catch (Exception ex)
            {
                stderr = ex.Message;
                return false;
            }
        }

        private static void DeleteRegistryKeyRobust(string fullRegKeyPath)
        {
            var targets = ExpandRegistryTargets(fullRegKeyPath);
            if (targets.Count == 0)
                throw new ArgumentException($"Caminho de Registro inválido: {fullRegKeyPath}");

            string lastError = null;
            foreach (var (hive, subPath) in targets)
            {
                if (string.IsNullOrEmpty(subPath))
                    throw new InvalidOperationException("Remoção da raiz do Registro bloqueada por segurança.");

                if (!RegistryKeyExistsExact(hive, subPath))
                    continue;

                var (parentSubPath, keyName) = SplitRegistryPath(subPath);
                var canonicalFull = $"{HiveToCanonicalName(hive)}\\{subPath}";

                foreach (var view in new[] { RegistryView.Registry64, RegistryView.Registry32 })
                {
                    if (!RegistryKeyExistsExact(hive, subPath))
                        break;

                    try
                    {
                        using var baseKey = RegistryKey.OpenBaseKey(hive, view);
                        if (string.IsNullOrEmpty(parentSubPath))
                        {
                            baseKey.DeleteSubKeyTree(keyName, false);
                        }
                        else
                        {
                            RegistryKey parent = null;
                            try
                            {
                                parent = baseKey.OpenSubKey(parentSubPath, true);
                            }
                            catch (Exception ex) when (ex is SecurityException or UnauthorizedAccessException)
                            {
                                lastError = ex.Message;
                                try
                                {
                                    parent = baseKey.OpenSubKey(
                                        parentSubPath,
                                        RegistryKeyPermissionCheck.ReadWriteSubTree,
                                        RegistryRights.Delete | RegistryRights.EnumerateSubKeys | RegistryRights.QueryValues);
                                }
                                catch (Exception ex2)
                                {
                                    lastError = ex2.Message;
                                }
                            }

                            if (parent != null)
                            {
                                using (parent)
                                {
                                    parent.DeleteSubKeyTree(keyName, false);
                                }
                            }
                        }
                    }
                    catch (Exception ex)
                    {
                        lastError = ex.Message;
                    }
                }

                if (RegistryKeyExistsExact(hive, subPath))
                {
                    if (!TryRunRegDelete($"delete \"{canonicalFull}\" /f", out var regErr) && !string.IsNullOrWhiteSpace(regErr))
                        lastError = regErr;
                }
            }

            foreach (var (hive, subPath) in targets)
            {
                if (RegistryKeyExistsExact(hive, subPath))
                {
                    var canonicalFull = $"{HiveToCanonicalName(hive)}\\{subPath}";
                    var detail = string.IsNullOrWhiteSpace(lastError)
                        ? "permissão insuficiente ou chave protegida"
                        : lastError;
                    throw new IOException($"A chave '{canonicalFull}' permanece após a exclusão ({detail}).");
                }
            }
        }

        private static void DeleteRegistryValueRobust(string fullRegKeyPath, string valueName)
        {
            var targets = ExpandRegistryTargets(fullRegKeyPath);
            if (targets.Count == 0)
                throw new ArgumentException($"Caminho de Registro inválido: {fullRegKeyPath}");

            string lastError = null;
            foreach (var (hive, subPath) in targets)
            {
                if (!RegistryValueExistsExact(hive, subPath, valueName, out var exactName))
                    continue;

                var canonicalFull = $"{HiveToCanonicalName(hive)}\\{subPath}";

                foreach (var view in new[] { RegistryView.Registry64, RegistryView.Registry32 })
                {
                    if (!RegistryValueExistsExact(hive, subPath, valueName, out exactName))
                        break;

                    try
                    {
                        using var baseKey = RegistryKey.OpenBaseKey(hive, view);
                        RegistryKey key = null;
                        try
                        {
                            key = baseKey.OpenSubKey(subPath, true);
                        }
                        catch (Exception ex) when (ex is SecurityException or UnauthorizedAccessException)
                        {
                            lastError = ex.Message;
                            try
                            {
                                key = baseKey.OpenSubKey(
                                    subPath,
                                    RegistryKeyPermissionCheck.ReadWriteSubTree,
                                    RegistryRights.SetValue | RegistryRights.QueryValues);
                            }
                            catch (Exception ex2)
                            {
                                lastError = ex2.Message;
                            }
                        }

                        if (key != null)
                        {
                            using (key)
                            {
                                key.DeleteValue(exactName, false);
                            }
                        }
                    }
                    catch (Exception ex)
                    {
                        lastError = ex.Message;
                    }
                }

                if (RegistryValueExistsExact(hive, subPath, valueName, out exactName))
                {
                    var args = string.IsNullOrEmpty(exactName)
                        ? $"delete \"{canonicalFull}\" /ve /f"
                        : $"delete \"{canonicalFull}\" /v \"{exactName}\" /f";
                    if (!TryRunRegDelete(args, out var regErr) && !string.IsNullOrWhiteSpace(regErr))
                        lastError = regErr;
                }
            }

            foreach (var (hive, subPath) in targets)
            {
                if (RegistryValueExistsExact(hive, subPath, valueName, out _))
                {
                    var canonicalFull = $"{HiveToCanonicalName(hive)}\\{subPath}";
                    var displayVal = string.IsNullOrEmpty(valueName) ? "(Padrão)" : valueName;
                    var detail = string.IsNullOrWhiteSpace(lastError)
                        ? "permissão insuficiente ou valor protegido"
                        : lastError;
                    throw new IOException($"O valor '{displayVal}' em '{canonicalFull}' permanece após a exclusão ({detail}).");
                }
            }
        }

        private static void RunRegistrySelfTest()
        {
            var rootSub = $@"Software\D4LETE_SelfTest_{Guid.NewGuid():N}";
            var rootFull = $@"HKEY_CURRENT_USER\{rootSub}";
            var slashSub = rootSub + @"\Slash/SubKey";
            var slashFull = $@"HKEY_CURRENT_USER\{slashSub}";
            try
            {
                using (var baseKey = RegistryKey.OpenBaseKey(RegistryHive.CurrentUser, RegistryView.Registry64))
                using (var rootKey = baseKey.CreateSubKey(rootSub, true))
                {
                    rootKey.SetValue("TestVal", "hello");
                    rootKey.SetValue(string.Empty, "default-val");
                    using var child = rootKey.CreateSubKey("Child", true);
                    child.SetValue("Nested", 123);
                    using var slash = rootKey.CreateSubKey("Slash/SubKey", true);
                    slash.SetValue("K", "V");
                }

                DeleteRegistryValueRobust(rootFull, "TestVal");
                if (RegistryValueExistsExact(RegistryHive.CurrentUser, rootSub, "TestVal", out _))
                    throw new InvalidOperationException("Self-test failed: TestVal was not deleted.");

                DeleteRegistryKeyRobust(slashFull);
                if (RegistryKeyExistsExact(RegistryHive.CurrentUser, slashSub))
                    throw new InvalidOperationException("Self-test failed: Slash/SubKey was not deleted.");

                DeleteRegistryKeyRobust(rootFull);
                if (RegistryKeyExistsExact(RegistryHive.CurrentUser, rootSub))
                    throw new InvalidOperationException("Self-test failed: root test key was not deleted.");

                // Idempotency check
                DeleteRegistryKeyRobust(rootFull);
            }
            finally
            {
                try
                {
                    using var baseKey = RegistryKey.OpenBaseKey(RegistryHive.CurrentUser, RegistryView.Registry64);
                    baseKey.DeleteSubKeyTree(rootSub, false);
                }
                catch { }
            }
        }

        private static object HandleDeleteJunk(JsonElement payload)
        {
            var ids = payload.GetProperty("ids").EnumerateArray().Select(x => x.GetString()).Where(x => x != null).ToList();
            bool permanent = GetBool(payload, "permanent", false);
            bool backupRegistry = GetBool(payload, "backupRegistry", true);
            string backupBase = GetStr(payload, "backupDir");

            var targets = new List<(string id, IJunkResult item)>();
            foreach (var id in ids)
            {
                if (CachedJunk.TryGetValue(id, out var item))
                    targets.Add((id, item));
            }

            string createdBackupDir = null;
            if (backupRegistry && targets.Any(t => t.item is not FileSystemJunk))
            {
                if (string.IsNullOrWhiteSpace(backupBase))
                    backupBase = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "D4LETE Backups");

                var folder = Path.Combine(backupBase, "D4LETE_Backup_" + DateTime.Now.ToString("yyyy-MM-dd_HH-mm-ss"));
                try
                {
                    Directory.CreateDirectory(folder);
                    createdBackupDir = folder;
                    foreach (var (_, item) in targets.Where(t => t.item is not FileSystemJunk))
                    {
                        try { item.Backup(folder); } catch { }
                    }
                }
                catch { }
            }

            // Order: processes -> startup nodes -> files -> registry values -> registry keys (deepest first)
            var ordered = targets
                .OrderByDescending(t => t.item is RunProcessJunk)
                .ThenByDescending(t => t.item is StartupJunkNode)
                .ThenByDescending(t => t.item is FileSystemJunk)
                .ThenByDescending(t => t.item is RegistryValueJunk)
                .ThenByDescending(t => t.item is RegistryKeyJunk rkj ? rkj.FullRegKeyPath.Length : 0)
                .ToList();

            int deleted = 0;
            var failed = new List<object>();

            foreach (var (id, item) in ordered)
            {
                try
                {
                    // Order is critical: RegistryValueJunk inherits from RegistryKeyJunk.
                    if (item is RegistryValueJunk rvj)
                    {
                        DeleteRegistryValueRobust(rvj.FullRegKeyPath, rvj.ValueName);
                    }
                    else if (item is RegistryKeyJunk rkj)
                    {
                        DeleteRegistryKeyRobust(rkj.FullRegKeyPath);
                    }
                    else if (item is FileSystemJunk fsj)
                    {
                        var full = fsj.Path?.FullName;
                        if (string.IsNullOrWhiteSpace(full) || (!File.Exists(full) && !Directory.Exists(full)))
                        {
                            CachedJunk.Remove(id);
                            deleted++;
                            continue;
                        }

                        if (permanent)
                        {
                            if (fsj.Path is DirectoryInfo di && di.Exists)
                                di.Delete(true);
                            else if (fsj.Path is FileInfo fi && fi.Exists)
                                fi.Delete();
                        }
                        else
                        {
                            item.Delete();
                        }
                    }
                    else
                    {
                        item.Delete();
                    }

                    CachedJunk.Remove(id);
                    deleted++;
                }
                catch (Exception ex)
                {
                    failed.Add(new { id, name = item.GetDisplayName(), error = ex.Message });
                }
            }

            return new { deleted, failed, backupPath = createdBackupDir };
        }

        private static object HandleOpenJunkItem(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            if (!CachedJunk.TryGetValue(id, out var item))
                throw new InvalidOperationException("Item residual não encontrado na sessão atual.");
            item.Open();
            return new { opened = true };
        }

        private static object HandleExportJunk(JsonElement payload)
        {
            var path = GetStr(payload, "path");
            if (string.IsNullOrWhiteSpace(path))
                throw new InvalidOperationException("Caminho de exportação inválido.");

            var lines = new List<string>();
            if (payload.TryGetProperty("ids", out var idsEl) && idsEl.ValueKind == JsonValueKind.Array)
            {
                foreach (var el in idsEl.EnumerateArray())
                {
                    var id = el.GetString();
                    if (id != null && CachedJunk.TryGetValue(id, out var item))
                        lines.Add(item.ToLongString());
                }
            }
            else
            {
                lines.AddRange(CachedJunk.Values.Select(x => x.ToLongString()));
            }

            File.WriteAllLines(path, lines, new UTF8Encoding(true));
            return new { exported = lines.Count, path };
        }

        private static string TryExtractPngLogoBase64(string packageRoot)
        {
            if (string.IsNullOrWhiteSpace(packageRoot) || !Directory.Exists(packageRoot))
                return null;
            try
            {
                var manifestPath = Path.Combine(packageRoot, "AppxManifest.xml");
                if (!File.Exists(manifestPath)) return null;
                var xml = File.ReadAllText(manifestPath);
                var m = Regex.Match(xml, @"<Logo>([^<]+)</Logo>", RegexOptions.IgnoreCase);
                if (!m.Success) return null;
                var rel = m.Groups[1].Value.Trim().Replace('/', '\\');
                var exact = Path.Combine(packageRoot, rel);
                string chosen = File.Exists(exact) ? exact : null;
                if (chosen == null)
                {
                    var dir = Path.GetDirectoryName(exact);
                    var stem = Path.GetFileNameWithoutExtension(exact);
                    var ext = Path.GetExtension(exact);
                    if (!string.IsNullOrEmpty(dir) && Directory.Exists(dir))
                    {
                        chosen = Directory.EnumerateFiles(dir, stem + "*" + ext)
                            .OrderByDescending(f => f.Contains("scale-100", StringComparison.OrdinalIgnoreCase) || f.Contains("scale-125", StringComparison.OrdinalIgnoreCase))
                            .FirstOrDefault();
                    }
                }
                if (chosen == null || !File.Exists(chosen)) return null;
                using var orig = new Bitmap(chosen);
                using var resized = new Bitmap(orig, new Size(32, 32));
                using var ms = new MemoryStream();
                resized.Save(ms, ImageFormat.Png);
                return "data:image/png;base64," + Convert.ToBase64String(ms.ToArray());
            }
            catch
            {
                return null;
            }
        }

        private static string FriendlyUwpName(string rawDisplay, string packageFamilyName)
        {
            if (!string.IsNullOrWhiteSpace(rawDisplay) &&
                !rawDisplay.StartsWith("ms-resource:", StringComparison.OrdinalIgnoreCase) &&
                !rawDisplay.StartsWith("@{", StringComparison.OrdinalIgnoreCase))
            {
                return rawDisplay.Trim();
            }

            // Extract readable name from PackageFamilyName (e.g. "Microsoft.WindowsTerminal_8wekyb3d8bbwe" -> "Terminal")
            var core = packageFamilyName ?? "";
            var underscore = core.IndexOf('_');
            if (underscore > 0) core = core.Substring(0, underscore);
            if (core.Equals("Microsoft.WindowsTerminal", StringComparison.OrdinalIgnoreCase)) return "Terminal";
            if (core.Equals("Microsoft.GamingApp", StringComparison.OrdinalIgnoreCase)) return "Xbox";
            var dot = core.LastIndexOf('.');
            if (dot >= 0 && dot + 1 < core.Length) core = core.Substring(dot + 1);
            return string.IsNullOrWhiteSpace(core) ? packageFamilyName : core;
        }

        private static (HashSet<string> names, HashSet<string> paths) SnapshotRunningProcesses()
        {
            var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var paths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            try
            {
                foreach (var p in Process.GetProcesses())
                {
                    try
                    {
                        if (!string.IsNullOrWhiteSpace(p.ProcessName))
                            names.Add(p.ProcessName);
                        try
                        {
                            var fn = p.MainModule?.FileName;
                            if (!string.IsNullOrWhiteSpace(fn))
                                paths.Add(fn);
                        }
                        catch { }
                    }
                    catch { }
                    finally { p.Dispose(); }
                }
            }
            catch { }
            return (names, paths);
        }

        private static string ResolveLocationGroup(StartupEntryBase item, string kind)
        {
            if (item is StartupEntry se)
            {
                if (!se.IsRegKey)
                {
                    var p = se.FullLongName ?? "";
                    return p.IndexOf("ProgramData", StringComparison.OrdinalIgnoreCase) >= 0
                        ? "All Users Startup"
                        : "Current User Startup";
                }

                var fl = se.FullLongName ?? "";
                bool is32 = fl.IndexOf("Wow6432Node", StringComparison.OrdinalIgnoreCase) >= 0;
                if (fl.StartsWith("HKEY_CURRENT_USER", StringComparison.OrdinalIgnoreCase))
                    return is32 ? "Registry: HKCU 32bit Run" : "Registry: HKCU Run";
                if (fl.StartsWith("HKEY_LOCAL_MACHINE", StringComparison.OrdinalIgnoreCase))
                    return is32 ? "Registry: HKLM 32bit Run" : "Registry: HKLM Run";
                return string.IsNullOrWhiteSpace(se.ParentShortName) ? "Registro" : $"Registry: {se.ParentShortName}";
            }
            return kind switch
            {
                "task" => "Tarefas Agendadas",
                "service" => "Serviços",
                "browser" => "Extensões / Navegador",
                _ => "Outros"
            };
        }

        private static object HandleListStartup()
        {
            var items = StartupManager.GetAllStartupItems().ToList();
            CachedStartup.Clear();
            CachedUwpStartup.Clear();

            var (runningNames, runningPaths) = SnapshotRunningProcesses();

            var list = new List<object>(items.Count + 8);
            int idx = 0;
            foreach (var item in items)
            {
                var sid = $"startup_{idx++}";
                CachedStartup[sid] = item;

                string kind = item switch
                {
                    StartupEntry se => se.IsRegKey ? "registry" : "folder",
                    TaskEntry => "task",
                    ServiceEntry => "service",
                    BrowserHelperEntry => "browser",
                    _ => "other"
                };

                bool inTaskManager = item is StartupEntry normalSe && !normalSe.IsRunOnce;
                var filePath = (item.CommandFilePath ?? "").Trim().Trim('"');
                if (!string.IsNullOrEmpty(filePath) && filePath.Contains('%'))
                {
                    try { filePath = Environment.ExpandEnvironmentVariables(filePath); } catch { }
                }

                string description = "";
                string company = item.Company ?? "";
                bool fileExists = false;
                if (!string.IsNullOrWhiteSpace(filePath) && File.Exists(filePath))
                {
                    fileExists = true;
                    try
                    {
                        var fvi = FileVersionInfo.GetVersionInfo(filePath);
                        description = (fvi.FileDescription ?? "").Trim();
                        if (string.IsNullOrWhiteSpace(company))
                            company = (fvi.CompanyName ?? "").Trim();
                    }
                    catch { }
                }

                bool isRunning = false;
                if (!string.IsNullOrWhiteSpace(filePath))
                {
                    if (runningPaths.Contains(filePath))
                        isRunning = true;
                    else
                    {
                        var procName = Path.GetFileNameWithoutExtension(filePath);
                        if (!string.IsNullOrWhiteSpace(procName) && runningNames.Contains(procName))
                            isRunning = true;
                    }
                }

                bool isInvalid = !string.IsNullOrWhiteSpace(filePath)
                    && !fileExists
                    && !filePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase)
                    && !filePath.StartsWith("ms-", StringComparison.OrdinalIgnoreCase)
                    && Path.IsPathRooted(filePath);

                string locationGroup = ResolveLocationGroup(item, kind);

                list.Add(new
                {
                    id = sid,
                    programName = string.IsNullOrWhiteSpace(item.ProgramName) ? item.EntryLongName ?? "(Sem nome)" : item.ProgramName,
                    company,
                    description,
                    command = item.Command ?? "",
                    commandFilePath = filePath,
                    parentShortName = item.ParentShortName ?? "",
                    parentLongName = item.ParentLongName ?? "",
                    fullLongName = item.FullLongName ?? "",
                    locationGroup,
                    disabled = item.Disabled,
                    isRunning,
                    isInvalid,
                    kind,
                    inTaskManager,
                    iconBase64 = TryExtractFileIconBase64(filePath)
                });
            }

            // Also include UWP / Store Startup Tasks (shown in Windows Task Manager -> Startup Apps)
            try
            {
                const string sysAppDataRel = @"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
                const string repoPkgRel = @"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

                var repoMeta = new Dictionary<string, (string displayName, string rootFolder)>(StringComparer.OrdinalIgnoreCase);
                using (var repoKey = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(repoPkgRel))
                {
                    if (repoKey != null)
                    {
                        foreach (var pkgFull in repoKey.GetSubKeyNames())
                        {
                            using var pk = repoKey.OpenSubKey(pkgFull);
                            if (pk == null) continue;
                            var dn = pk.GetValue("DisplayName") as string ?? "";
                            var rf = pk.GetValue("PackageRootFolder") as string ?? "";
                            // Map PackageFamilyName = <Name>_<PublisherId>
                            var firstUs = pkgFull.IndexOf('_');
                            var lastUs = pkgFull.LastIndexOf('_');
                            if (firstUs > 0 && lastUs > firstUs)
                            {
                                var family = pkgFull.Substring(0, firstUs) + pkgFull.Substring(lastUs);
                                repoMeta[family] = (dn, rf);
                            }
                        }
                    }
                }

                using var sysKey = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(sysAppDataRel);
                if (sysKey != null)
                {
                    int uwpIdx = 0;
                    foreach (var pkgFamily in sysKey.GetSubKeyNames())
                    {
                        using var pkgKey = sysKey.OpenSubKey(pkgFamily);
                        if (pkgKey == null) continue;

                        foreach (var taskName in pkgKey.GetSubKeyNames())
                        {
                            using var taskKey = pkgKey.OpenSubKey(taskName);
                            if (taskKey == null) continue;
                            var stateObj = taskKey.GetValue("State");
                            if (stateObj == null) continue;

                            int state = Convert.ToInt32(stateObj);
                            // 2 = Enabled, 4 = EnabledByPolicy; 0/1/3/5 = Disabled
                            bool disabled = state != 2 && state != 4;

                            repoMeta.TryGetValue(pkgFamily, out var meta);
                            var displayName = FriendlyUwpName(meta.displayName, pkgFamily);
                            var rootFolder = meta.rootFolder ?? "";
                            var subKeyPath = $@"{sysAppDataRel}\{pkgFamily}\{taskName}";
                            var fullReg = $@"HKEY_CURRENT_USER\{subKeyPath}";
                            var uid = $"uwp_startup_{uwpIdx++}";

                            CachedUwpStartup[uid] = new UwpStartupItem
                            {
                                PackageFamilyName = pkgFamily,
                                TaskId = taskName,
                                RegSubKey = subKeyPath,
                                FullRegPath = fullReg,
                                PackageRootFolder = rootFolder,
                                Disabled = disabled
                            };

                            bool uwpRunning = !string.IsNullOrEmpty(rootFolder) &&
                                runningPaths.Any(rp => rp.StartsWith(rootFolder, StringComparison.OrdinalIgnoreCase));
                            if (!uwpRunning && displayName.Equals("Terminal", StringComparison.OrdinalIgnoreCase))
                                uwpRunning = runningNames.Contains("WindowsTerminal");

                            list.Add(new
                            {
                                id = uid,
                                programName = displayName,
                                company = pkgFamily.StartsWith("Microsoft.", StringComparison.OrdinalIgnoreCase) ? "Microsoft Corporation" : "",
                                description = "Aplicativo Microsoft Store",
                                command = string.IsNullOrEmpty(rootFolder) ? pkgFamily : rootFolder,
                                commandFilePath = rootFolder,
                                parentShortName = "Microsoft Store",
                                parentLongName = pkgFamily,
                                fullLongName = fullReg,
                                locationGroup = "Microsoft Store",
                                disabled,
                                isRunning = uwpRunning,
                                isInvalid = false,
                                kind = "store",
                                inTaskManager = true,
                                iconBase64 = TryExtractPngLogoBase64(rootFolder)
                            });
                        }
                    }
                }
            }
            catch { }

            return list;
        }

        private static object HandleToggleStartup(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            bool disabled = GetBool(payload, "disabled");

            if (CachedUwpStartup.TryGetValue(id, out var uwp))
            {
                using var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(uwp.RegSubKey, true);
                if (k == null)
                    throw new InvalidOperationException("Chave de inicialização do aplicativo não encontrada.");
                k.SetValue("State", disabled ? 1 : 2, Microsoft.Win32.RegistryValueKind.DWord);
                uwp.Disabled = disabled;
                return new { id, disabled };
            }

            if (!CachedStartup.TryGetValue(id, out var item))
                throw new InvalidOperationException("Entrada de inicialização não encontrada.");

            try
            {
                item.Disabled = disabled;
                return new { id, disabled = item.Disabled };
            }
            catch (UnauthorizedAccessException)
            {
                throw new InvalidOperationException("Permissão negada. Execute o D4LETE como Administrador para alterar esta entrada.");
            }
            catch (System.Security.SecurityException)
            {
                throw new InvalidOperationException("Permissão negada. Execute o D4LETE como Administrador para alterar esta entrada.");
            }
        }

        private static object HandleDeleteStartup(JsonElement payload)
        {
            var id = GetStr(payload, "id");

            if (CachedUwpStartup.TryGetValue(id, out var uwp))
            {
                var parent = Path.GetDirectoryName(uwp.RegSubKey);
                using var pk = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(parent, true);
                pk?.DeleteSubKeyTree(uwp.TaskId, false);
                CachedUwpStartup.Remove(id);
                return new { id, deleted = true };
            }

            if (!CachedStartup.TryGetValue(id, out var item))
                throw new InvalidOperationException("Entrada de inicialização não encontrada.");

            try
            {
                item.Delete();
                CachedStartup.Remove(id);
                return new { id, deleted = true };
            }
            catch (UnauthorizedAccessException)
            {
                throw new InvalidOperationException("Permissão negada. Execute o D4LETE como Administrador para remover esta entrada.");
            }
            catch (System.Security.SecurityException)
            {
                throw new InvalidOperationException("Permissão negada. Execute o D4LETE como Administrador para remover esta entrada.");
            }
        }

        private static object HandleOpenStartupLocation(JsonElement payload)
        {
            var id = GetStr(payload, "id");

            if (CachedUwpStartup.TryGetValue(id, out var uwp))
            {
                if (!string.IsNullOrEmpty(uwp.PackageRootFolder) && Directory.Exists(uwp.PackageRootFolder))
                {
                    Process.Start(new ProcessStartInfo("explorer.exe", $"\"{uwp.PackageRootFolder}\"") { UseShellExecute = true });
                }
                else
                {
                    RegistryTools.OpenRegKeyInRegedit(uwp.FullRegPath);
                }
                return new { opened = true };
            }

            if (!CachedStartup.TryGetValue(id, out var item))
                throw new InvalidOperationException("Entrada de inicialização não encontrada.");

            StartupManager.OpenStartupEntryLocations(new[] { item });
            return new { opened = true };
        }

        private static object HandleRunStartupItem(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            if (CachedUwpStartup.TryGetValue(id, out var uwp))
            {
                if (!string.IsNullOrEmpty(uwp.PackageRootFolder) && Directory.Exists(uwp.PackageRootFolder))
                {
                    Process.Start(new ProcessStartInfo("explorer.exe", $"shell:AppsFolder\\{uwp.PackageFamilyName}!App") { UseShellExecute = true });
                    return new { started = true };
                }
                throw new InvalidOperationException("Não foi possível iniciar este aplicativo da Store.");
            }

            if (!CachedStartup.TryGetValue(id, out var item))
                throw new InvalidOperationException("Entrada de inicialização não encontrada.");

            var exe = (item.CommandFilePath ?? "").Trim().Trim('"');
            if (!string.IsNullOrWhiteSpace(exe))
            {
                try { exe = Environment.ExpandEnvironmentVariables(exe); } catch { }
            }
            if (!string.IsNullOrWhiteSpace(exe) && File.Exists(exe))
            {
                Process.Start(new ProcessStartInfo(exe) { UseShellExecute = true, WorkingDirectory = Path.GetDirectoryName(exe) ?? "" });
                return new { started = true };
            }
            if (!string.IsNullOrWhiteSpace(item.Command))
            {
                Process.Start(new ProcessStartInfo("cmd.exe", $"/c start \"\" {item.Command}") { UseShellExecute = false, CreateNoWindow = true });
                return new { started = true };
            }
            throw new InvalidOperationException("Executável não encontrado.");
        }

        private static object HandleKillStartupProcess(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            string filePath = "";
            if (CachedUwpStartup.TryGetValue(id, out var uwp))
                filePath = uwp.PackageRootFolder ?? "";
            else if (CachedStartup.TryGetValue(id, out var item))
                filePath = item.CommandFilePath ?? "";
            else
                throw new InvalidOperationException("Entrada de inicialização não encontrada.");

            filePath = filePath.Trim().Trim('"');
            try { filePath = Environment.ExpandEnvironmentVariables(filePath); } catch { }
            var procName = string.IsNullOrWhiteSpace(filePath) ? "" : Path.GetFileNameWithoutExtension(filePath);

            int killed = 0;
            foreach (var p in Process.GetProcesses())
            {
                try
                {
                    bool match = false;
                    if (!string.IsNullOrWhiteSpace(procName) && p.ProcessName.Equals(procName, StringComparison.OrdinalIgnoreCase))
                        match = true;
                    else if (!string.IsNullOrWhiteSpace(filePath))
                    {
                        try
                        {
                            var fn = p.MainModule?.FileName;
                            if (!string.IsNullOrWhiteSpace(fn) && fn.StartsWith(filePath, StringComparison.OrdinalIgnoreCase))
                                match = true;
                        }
                        catch { }
                    }
                    if (match)
                    {
                        p.Kill();
                        killed++;
                    }
                }
                catch { }
                finally { p.Dispose(); }
            }
            return new { killed };
        }

        private static object HandleOpenStartupRegistry(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            string regPath = "";
            if (CachedUwpStartup.TryGetValue(id, out var uwp))
                regPath = uwp.FullRegPath;
            else if (CachedStartup.TryGetValue(id, out var item))
                regPath = item.FullLongName ?? item.ParentLongName ?? "";

            if (string.IsNullOrWhiteSpace(regPath) ||
                (!regPath.StartsWith("HKEY_", StringComparison.OrdinalIgnoreCase) &&
                 !regPath.StartsWith("HK", StringComparison.OrdinalIgnoreCase)))
            {
                throw new InvalidOperationException("Esta entrada não possui chave de registro associada.");
            }

            RegistryTools.OpenRegKeyInRegedit(regPath);
            return new { opened = true };
        }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct SHELLEXECUTEINFO
        {
            public int cbSize;
            public uint fMask;
            public IntPtr hwnd;
            public string lpVerb;
            public string lpFile;
            public string lpParameters;
            public string lpDirectory;
            public int nShow;
            public IntPtr hInstApp;
            public IntPtr lpIDList;
            public string lpClass;
            public IntPtr hkeyClass;
            public uint dwHotKey;
            public IntPtr hIcon;
            public IntPtr hProcess;
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool ShellExecuteEx(ref SHELLEXECUTEINFO lpExecInfo);

        private static object HandleOpenFileProperties(JsonElement payload)
        {
            var path = GetStr(payload, "path").Trim().Trim('"');
            if (!string.IsNullOrWhiteSpace(path))
            {
                try { path = Environment.ExpandEnvironmentVariables(path); } catch { }
            }
            if (string.IsNullOrWhiteSpace(path) || (!File.Exists(path) && !Directory.Exists(path)))
                throw new InvalidOperationException("Arquivo ou pasta não encontrado para exibir propriedades.");

            RunStaDialog(() =>
            {
                var info = new SHELLEXECUTEINFO
                {
                    cbSize = Marshal.SizeOf<SHELLEXECUTEINFO>(),
                    fMask = 0x0000000C, // SEE_MASK_INVOKEIDLIST
                    lpVerb = "properties",
                    lpFile = path,
                    nShow = 5
                };
                ShellExecuteEx(ref info);
                return true;
            });
            return new { opened = true };
        }

        private static object HandleOpenWindowsServices()
        {
            Process.Start(new ProcessStartInfo("services.msc") { UseShellExecute = true });
            return new { opened = true };
        }

        private static object HandleOpenInstallLocation(JsonElement payload)
        {
            var id = GetStr(payload, "id");
            if (!CachedApps.TryGetValue(id, out var entry))
                throw new InvalidOperationException("Programa não encontrado.");

            var dir = entry.InstallLocation;
            if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir))
                dir = entry.UninstallerLocation;

            if (!string.IsNullOrWhiteSpace(dir) && Directory.Exists(dir))
            {
                Process.Start(new ProcessStartInfo("explorer.exe", $"\"{dir}\"") { UseShellExecute = true });
                return new { opened = true, path = dir };
            }

            throw new InvalidOperationException("Pasta de instalação não encontrada.");
        }

        private static string EnsureTrailingSeparator(string path)
        {
            if (string.IsNullOrWhiteSpace(path)) return "";
            var trimmed = path.Trim().Trim('"').TrimEnd('\\', '/');
            return trimmed.Length == 0 ? "" : trimmed + Path.DirectorySeparatorChar;
        }

        private static string CleanIconFilePath(string rawIcon)
        {
            if (string.IsNullOrWhiteSpace(rawIcon)) return "";
            var s = rawIcon.Trim();
            var commaIdx = s.LastIndexOf(',');
            if (commaIdx > 2) s = s.Substring(0, commaIdx);
            return s.Trim().Trim('"');
        }

        private static (string id, ApplicationUninstallerEntry entry) MatchAppByPaths(
            string targetPath, string workingDir, string searchName, string urlTarget)
        {
            string matchedAppId = null;
            ApplicationUninstallerEntry matchedApp = null;
            int bestScore = 0;

            var targetDir = !string.IsNullOrWhiteSpace(targetPath)
                ? (Directory.Exists(targetPath) ? targetPath : Path.GetDirectoryName(targetPath) ?? "")
                : workingDir;
            var targetDirPrefix = EnsureTrailingSeparator(targetDir);
            var workDirPrefix = EnsureTrailingSeparator(workingDir);

            string steamAppId = null;
            if (!string.IsNullOrWhiteSpace(urlTarget))
            {
                var m = Regex.Match(urlTarget, @"steam://rungameid/(\d+)", RegexOptions.IgnoreCase);
                if (m.Success) steamAppId = m.Groups[1].Value;
            }

            foreach (var kv in CachedApps)
            {
                var e = kv.Value;
                int score = 0;

                if (!string.IsNullOrEmpty(steamAppId))
                {
                    if ((e.RatingId != null && e.RatingId.Contains(steamAppId, StringComparison.OrdinalIgnoreCase)) ||
                        (e.UninstallString != null && e.UninstallString.Contains(steamAppId, StringComparison.OrdinalIgnoreCase)))
                    {
                        score = Math.Max(score, 200);
                    }
                }

                var instPrefix = EnsureTrailingSeparator(e.InstallLocation);
                if (!string.IsNullOrEmpty(instPrefix))
                {
                    if (!string.IsNullOrEmpty(targetPath) && targetPath.StartsWith(instPrefix, StringComparison.OrdinalIgnoreCase))
                        score = Math.Max(score, 130 + instPrefix.Length);
                    else if (!string.IsNullOrEmpty(targetDirPrefix) && targetDirPrefix.StartsWith(instPrefix, StringComparison.OrdinalIgnoreCase))
                        score = Math.Max(score, 120 + instPrefix.Length);
                    else if (!string.IsNullOrEmpty(workDirPrefix) && workDirPrefix.StartsWith(instPrefix, StringComparison.OrdinalIgnoreCase))
                        score = Math.Max(score, 110 + instPrefix.Length);
                }

                var uninstPrefix = EnsureTrailingSeparator(e.UninstallerLocation);
                if (!string.IsNullOrEmpty(targetDirPrefix) && !string.IsNullOrEmpty(uninstPrefix) &&
                    targetDirPrefix.StartsWith(uninstPrefix, StringComparison.OrdinalIgnoreCase))
                {
                    score = Math.Max(score, 95 + uninstPrefix.Length);
                }

                var iconPath = CleanIconFilePath(e.DisplayIcon);
                if (!string.IsNullOrEmpty(targetPath) && !string.IsNullOrEmpty(iconPath))
                {
                    if (iconPath.Equals(targetPath, StringComparison.OrdinalIgnoreCase))
                        score = Math.Max(score, 155);
                    else
                    {
                        var iconDirPrefix = EnsureTrailingSeparator(Path.GetDirectoryName(iconPath) ?? "");
                        if (!string.IsNullOrEmpty(iconDirPrefix) && targetPath.StartsWith(iconDirPrefix, StringComparison.OrdinalIgnoreCase))
                            score = Math.Max(score, 90 + iconDirPrefix.Length);
                    }
                }

                if (!string.IsNullOrWhiteSpace(searchName) && searchName.Length >= 4 && !string.IsNullOrWhiteSpace(e.DisplayName))
                {
                    if (e.DisplayName.Equals(searchName, StringComparison.OrdinalIgnoreCase))
                        score = Math.Max(score, 80);
                    else if (e.DisplayName.Contains(searchName, StringComparison.OrdinalIgnoreCase))
                        score = Math.Max(score, 40);
                }

                if (score > bestScore)
                {
                    bestScore = score;
                    matchedAppId = kv.Key;
                    matchedApp = e;
                }
            }

            return (matchedAppId, matchedApp);
        }

        private static object HandleMatchProcess(JsonElement payload)
        {
            var exePath = GetStr(payload, "exePath");
            var processName = GetStr(payload, "processName");
            var (matchedAppId, matchedApp) = MatchAppByPaths(exePath, "", processName, "");

            var exeDir = !string.IsNullOrWhiteSpace(exePath) ? Path.GetDirectoryName(exePath) ?? "" : "";
            var matchedStartups = new List<object>();
            foreach (var kv in CachedStartup)
            {
                var s = kv.Value;
                bool match = (!string.IsNullOrWhiteSpace(exePath) && !string.IsNullOrWhiteSpace(s.CommandFilePath) &&
                              s.CommandFilePath.Equals(exePath, StringComparison.OrdinalIgnoreCase)) ||
                             (!string.IsNullOrWhiteSpace(exeDir) && !string.IsNullOrWhiteSpace(s.CommandFilePath) &&
                              s.CommandFilePath.StartsWith(exeDir, StringComparison.OrdinalIgnoreCase));

                if (match)
                {
                    matchedStartups.Add(new
                    {
                        id = kv.Key,
                        programName = s.ProgramName ?? s.EntryLongName,
                        disabled = s.Disabled,
                        command = s.Command
                    });
                }
            }

            return new
            {
                app = matchedApp != null ? MapApp(matchedAppId, matchedApp) : null,
                startupEntries = matchedStartups
            };
        }

        private static string FindDesktopShortcutPath(string desktopIconName)
        {
            if (string.IsNullOrWhiteSpace(desktopIconName)) return null;
            var name = desktopIconName.Trim();
            var dirs = new[]
            {
                Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),
                Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory)
            }.Where(d => !string.IsNullOrWhiteSpace(d) && Directory.Exists(d)).Distinct(StringComparer.OrdinalIgnoreCase);

            var candidates = new[] { name + ".lnk", name + ".url", name, name + ".exe", name + ".bat", name + ".cmd" };
            foreach (var dir in dirs)
            {
                foreach (var c in candidates)
                {
                    var full = Path.Combine(dir, c);
                    if (File.Exists(full) || Directory.Exists(full))
                        return full;
                }

                // Fallback: compare filename without extension case-insensitively
                try
                {
                    foreach (var entry in Directory.EnumerateFileSystemEntries(dir))
                    {
                        var stem = Path.GetFileNameWithoutExtension(entry);
                        var fname = Path.GetFileName(entry);
                        if (stem.Equals(name, StringComparison.OrdinalIgnoreCase) || fname.Equals(name, StringComparison.OrdinalIgnoreCase))
                            return entry;
                    }
                }
                catch { }
            }

            return null;
        }

        private static string ClassifyShortcutLocation(string shortcutPath)
        {
            if (string.IsNullOrWhiteSpace(shortcutPath)) return "";
            var dir = Path.GetDirectoryName(shortcutPath) ?? "";
            var userDesk = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
            var commonDesk = Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory);
            var userStart = Environment.GetFolderPath(Environment.SpecialFolder.StartMenu);
            var commonStart = Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu);

            if (!string.IsNullOrEmpty(userDesk) && dir.StartsWith(userDesk, StringComparison.OrdinalIgnoreCase))
                return "Área de Trabalho (Usuário)";
            if (!string.IsNullOrEmpty(commonDesk) && dir.StartsWith(commonDesk, StringComparison.OrdinalIgnoreCase))
                return "Área de Trabalho (Pública)";
            if ((!string.IsNullOrEmpty(userStart) && dir.StartsWith(userStart, StringComparison.OrdinalIgnoreCase)) ||
                (!string.IsNullOrEmpty(commonStart) && dir.StartsWith(commonStart, StringComparison.OrdinalIgnoreCase)))
                return "Menu Iniciar";
            if (dir.Contains("TaskBar", StringComparison.OrdinalIgnoreCase))
                return "Barra de Tarefas";

            return new DirectoryInfo(dir).Name;
        }

        private static object HandleResolveTarget(JsonElement payload)
        {
            var desktopIconName = GetStr(payload, "desktopIconName").Trim();
            var filePath = GetStr(payload, "filePath").Trim().Trim('"');
            var exePath = GetStr(payload, "exePath").Trim().Trim('"');
            var processName = GetStr(payload, "processName").Trim();
            var windowTitle = GetStr(payload, "windowTitle").Trim();
            int pid = payload.ValueKind == JsonValueKind.Object && payload.TryGetProperty("pid", out var pidEl) && pidEl.TryGetInt32(out var pval) ? pval : 0;

            if (!string.IsNullOrEmpty(desktopIconName) && string.IsNullOrEmpty(filePath))
                filePath = FindDesktopShortcutPath(desktopIconName) ?? "";

            string inputPath = !string.IsNullOrEmpty(filePath) ? filePath : exePath;
            string originKind = "window";
            string originLabel = "Janela em Execução";
            string shortcutPath = "";
            string shortcutLocationLabel = "";
            string targetPath = "";
            string arguments = "";
            string workingDirectory = "";
            string urlTarget = "";
            string iconSourcePath = "";
            string iconBase64 = null;

            if (!string.IsNullOrEmpty(inputPath))
            {
                if (Directory.Exists(inputPath))
                {
                    originKind = "folder";
                    originLabel = "Pasta no Disco";
                    targetPath = inputPath;
                    workingDirectory = inputPath;
                }
                else if (inputPath.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase) && File.Exists(inputPath))
                {
                    originKind = "shortcut_lnk";
                    originLabel = "Atalho (.lnk)";
                    shortcutPath = inputPath;
                    shortcutLocationLabel = ClassifyShortcutLocation(inputPath);

                    try
                    {
                        var shellType = Type.GetTypeFromProgID("WScript.Shell");
                        if (shellType != null)
                        {
                            dynamic shell = Activator.CreateInstance(shellType);
                            dynamic sc = shell.CreateShortcut(inputPath);
                            targetPath = (string)sc.TargetPath ?? "";
                            arguments = (string)sc.Arguments ?? "";
                            workingDirectory = (string)sc.WorkingDirectory ?? "";
                            iconSourcePath = CleanIconFilePath((string)sc.IconLocation ?? "");
                        }
                    }
                    catch { }

                    if (string.IsNullOrWhiteSpace(targetPath))
                    {
                        try { targetPath = WindowsTools.ResolveShortcut(inputPath) ?? ""; } catch { }
                    }
                }
                else if (inputPath.EndsWith(".url", StringComparison.OrdinalIgnoreCase) && File.Exists(inputPath))
                {
                    originKind = "shortcut_url";
                    originLabel = "Atalho de Internet / Jogo (.url)";
                    shortcutPath = inputPath;
                    shortcutLocationLabel = ClassifyShortcutLocation(inputPath);

                    foreach (var ln in File.ReadAllLines(inputPath))
                    {
                        if (ln.StartsWith("URL=", StringComparison.OrdinalIgnoreCase))
                            urlTarget = ln.Substring(4).Trim();
                        else if (ln.StartsWith("IconFile=", StringComparison.OrdinalIgnoreCase))
                            iconSourcePath = CleanIconFilePath(ln.Substring(9).Trim());
                        else if (ln.StartsWith("WorkingDirectory=", StringComparison.OrdinalIgnoreCase))
                            workingDirectory = ln.Substring(17).Trim();
                    }
                    targetPath = !string.IsNullOrEmpty(iconSourcePath) ? iconSourcePath : inputPath;
                }
                else if (File.Exists(inputPath))
                {
                    originKind = "file";
                    originLabel = "Arquivo Executável / Programa";
                    targetPath = inputPath;
                }
                else
                {
                    // Could be raw text without existence check or dead shortcut
                    targetPath = inputPath;
                    originKind = inputPath.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase) ? "shortcut_lnk" : "file";
                    originLabel = "Caminho Informado";
                }
            }
            else if (!string.IsNullOrEmpty(desktopIconName))
            {
                originKind = "desktop_special";
                originLabel = "Ícone da Área de Trabalho";
            }

            if (string.IsNullOrEmpty(targetPath) && !string.IsNullOrEmpty(exePath))
                targetPath = exePath;

            string installDir = "";
            if (!string.IsNullOrEmpty(targetPath))
            {
                installDir = Directory.Exists(targetPath)
                    ? targetPath
                    : (Path.GetDirectoryName(targetPath) ?? "");
            }
            if (string.IsNullOrEmpty(installDir) && !string.IsNullOrEmpty(workingDirectory) && Directory.Exists(workingDirectory))
                installDir = workingDirectory;

            string companyName = "";
            string productName = "";
            string fileDescription = "";
            string fileVersion = "";

            if (!string.IsNullOrEmpty(targetPath) && File.Exists(targetPath))
            {
                try
                {
                    var vi = FileVersionInfo.GetVersionInfo(targetPath);
                    companyName = vi.CompanyName?.Trim() ?? "";
                    productName = vi.ProductName?.Trim() ?? "";
                    fileDescription = vi.FileDescription?.Trim() ?? "";
                    fileVersion = vi.FileVersion?.Trim() ?? "";
                }
                catch { }

                iconBase64 = TryExtractFileIconBase64(targetPath);
            }

            if (iconBase64 == null && !string.IsNullOrEmpty(iconSourcePath))
                iconBase64 = TryExtractFileIconBase64(iconSourcePath);
            if (iconBase64 == null && !string.IsNullOrEmpty(shortcutPath))
                iconBase64 = TryExtractFileIconBase64(shortcutPath);

            var searchHint = !string.IsNullOrEmpty(desktopIconName)
                ? desktopIconName
                : (!string.IsNullOrEmpty(productName) ? productName :
                    (!string.IsNullOrEmpty(processName) ? processName :
                        (!string.IsNullOrEmpty(targetPath) ? Path.GetFileNameWithoutExtension(targetPath) : "")));

            var (matchedAppId, matchedApp) = MatchAppByPaths(targetPath, workingDirectory, searchHint, urlTarget);
            if (iconBase64 == null && matchedApp != null)
                iconBase64 = TryExtractIconBase64(matchedApp);

            if (string.IsNullOrEmpty(installDir) && matchedApp != null && !string.IsNullOrEmpty(matchedApp.InstallLocation))
                installDir = matchedApp.InstallLocation;

            bool canCleanFolder = !string.IsNullOrEmpty(installDir) &&
                                  Directory.Exists(installDir) &&
                                  !UninstallToolsGlobalConfig.IsSystemDirectory(installDir) &&
                                  !UninstallToolsGlobalConfig.IsKnownFolder(installDir);

            // Match startup entries
            var targetDirPrefix = EnsureTrailingSeparator(installDir);
            var matchedStartups = new List<object>();
            foreach (var kv in CachedStartup)
            {
                var s = kv.Value;
                bool match = (!string.IsNullOrEmpty(targetPath) && !string.IsNullOrEmpty(s.CommandFilePath) &&
                              s.CommandFilePath.Equals(targetPath, StringComparison.OrdinalIgnoreCase)) ||
                             (!string.IsNullOrEmpty(targetDirPrefix) && !string.IsNullOrEmpty(s.CommandFilePath) &&
                              s.CommandFilePath.StartsWith(targetDirPrefix, StringComparison.OrdinalIgnoreCase));
                if (match)
                {
                    matchedStartups.Add(new
                    {
                        id = kv.Key,
                        programName = s.ProgramName ?? s.EntryLongName,
                        disabled = s.Disabled,
                        command = s.Command
                    });
                }
            }

            // Running processes in target path/dir
            var runningProcs = FindRunningProcessesForLocations(new[]
            {
                installDir,
                matchedApp?.InstallLocation ?? "",
                matchedApp?.UninstallerLocation ?? ""
            });
            if (pid > 0 && !runningProcs.Any(r => r.Pid == pid))
            {
                runningProcs.Insert(0, new RunningProcessDto
                {
                    Pid = pid,
                    Name = !string.IsNullOrEmpty(processName) ? processName : $"PID {pid}",
                    ExePath = targetPath
                });
            }

            var displayTitle = !string.IsNullOrEmpty(desktopIconName) ? desktopIconName
                : (!string.IsNullOrEmpty(fileDescription) ? fileDescription
                : (!string.IsNullOrEmpty(matchedApp?.DisplayName) ? matchedApp.DisplayName
                : (!string.IsNullOrEmpty(windowTitle) ? windowTitle
                : (!string.IsNullOrEmpty(processName) ? processName
                : Path.GetFileName(inputPath)))));

            return new
            {
                displayTitle,
                originKind,
                originLabel,
                shortcutPath,
                shortcutLocationLabel,
                targetPath,
                arguments,
                workingDirectory,
                urlTarget,
                installDir,
                canCleanFolder,
                companyName,
                productName,
                fileDescription,
                fileVersion,
                iconBase64,
                matchedApp = matchedApp != null ? MapApp(matchedAppId, matchedApp) : null,
                startupEntries = matchedStartups,
                runningProcesses = runningProcs
            };
        }

        private static object HandleDeleteShortcut(JsonElement payload)
        {
            var path = GetStr(payload, "path");
            if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
                throw new InvalidOperationException("Atalho não encontrado no disco.");
            var ext = Path.GetExtension(path).ToLowerInvariant();
            if (ext != ".lnk" && ext != ".url")
                throw new InvalidOperationException("Por segurança, apenas atalhos (.lnk / .url) podem ser removidos por esta ação.");

            FileSystem.DeleteFile(path, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin, UICancelOption.DoNothing);
            return new { deleted = true, path };
        }

        private static T RunStaDialog<T>(Func<T> func)
        {
            T result = default;
            Exception captured = null;
            var t = new Thread(() =>
            {
                try { result = func(); }
                catch (Exception ex) { captured = ex; }
            });
            t.SetApartmentState(ApartmentState.STA);
            t.Start();
            t.Join();
            if (captured != null) throw captured;
            return result;
        }

        private static Form CreateDialogOwner() => new Form
        {
            TopMost = true,
            ShowInTaskbar = false,
            WindowState = FormWindowState.Minimized,
            StartPosition = FormStartPosition.CenterScreen
        };

        private static object HandlePickFile(JsonElement payload)
        {
            var title = GetStr(payload, "title", "Selecionar arquivo, executável ou atalho");
            var filter = GetStr(payload, "filter", "Executáveis e Atalhos (*.exe;*.lnk;*.url)|*.exe;*.lnk;*.url|Todos os arquivos (*.*)|*.*");

            var picked = RunStaDialog(() =>
            {
                using var owner = CreateDialogOwner();
                using var dlg = new OpenFileDialog
                {
                    Title = title,
                    Filter = filter,
                    DereferenceLinks = false,
                    CheckFileExists = true,
                    Multiselect = false
                };
                return dlg.ShowDialog(owner) == DialogResult.OK ? dlg.FileName : null;
            });

            return new { path = picked };
        }

        private static object HandlePickFolder(JsonElement payload)
        {
            var title = GetStr(payload, "title", "Selecionar pasta do programa");
            var picked = RunStaDialog(() =>
            {
                using var owner = CreateDialogOwner();
                using var dlg = new FolderBrowserDialog
                {
                    Description = title,
                    UseDescriptionForTitle = true,
                    ShowNewFolderButton = false
                };
                return dlg.ShowDialog(owner) == DialogResult.OK ? dlg.SelectedPath : null;
            });

            return new { path = picked };
        }

        private static object HandlePickSaveFile(JsonElement payload)
        {
            var title = GetStr(payload, "title", "Salvar arquivo");
            var filter = GetStr(payload, "filter", "Arquivo CSV (*.csv)|*.csv|Arquivo de Texto (*.txt)|*.txt");
            var defName = GetStr(payload, "defaultName", "D4LETE_Relatorio");

            var picked = RunStaDialog(() =>
            {
                using var owner = CreateDialogOwner();
                using var dlg = new SaveFileDialog
                {
                    Title = title,
                    Filter = filter,
                    FileName = defName
                };
                return dlg.ShowDialog(owner) == DialogResult.OK ? dlg.FileName : null;
            });

            return new { path = picked };
        }

        // ==================== WINDOWS & BROWSER CLEANER ====================

        [StructLayout(LayoutKind.Sequential, Pack = 4)]
        private struct SHQUERYRBINFO
        {
            public int cbSize;
            public long i64Size;
            public long i64NumItems;
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        private static extern int SHQueryRecycleBinW(string pszRootPath, ref SHQUERYRBINFO pSHQueryRBInfo);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        private static extern int SHEmptyRecycleBinW(IntPtr hwnd, string pszRootPath, uint dwFlags);

        private static (long bytes, int count) MeasureDirFast(string dirPath, string searchPattern = "*")
        {
            if (string.IsNullOrWhiteSpace(dirPath) || !Directory.Exists(dirPath))
                return (0, 0);

            long bytes = 0;
            int count = 0;
            var stack = new Stack<string>();
            stack.Push(dirPath);
            while (stack.Count > 0)
            {
                var cur = stack.Pop();
                try
                {
                    foreach (var f in Directory.EnumerateFiles(cur, searchPattern))
                    {
                        try
                        {
                            var fi = new FileInfo(f);
                            bytes += fi.Length;
                            count++;
                        }
                        catch { }
                    }
                    foreach (var d in Directory.EnumerateDirectories(cur))
                    {
                        try
                        {
                            if ((File.GetAttributes(d) & FileAttributes.ReparsePoint) == 0)
                                stack.Push(d);
                        }
                        catch { }
                    }
                }
                catch { }
            }
            return (bytes, count);
        }

        private static (long bytes, int count) MeasureFileOrPattern(string pathOrDir, string pattern = null)
        {
            try
            {
                if (string.IsNullOrEmpty(pattern))
                {
                    if (File.Exists(pathOrDir))
                        return (new FileInfo(pathOrDir).Length, 1);
                    if (Directory.Exists(pathOrDir))
                        return MeasureDirFast(pathOrDir);
                }
                else if (Directory.Exists(pathOrDir))
                {
                    long b = 0;
                    int c = 0;
                    foreach (var f in Directory.EnumerateFiles(pathOrDir, pattern))
                    {
                        try { b += new FileInfo(f).Length; c++; } catch { }
                    }
                    return (b, c);
                }
            }
            catch { }
            return (0, 0);
        }

        private static (long freedBytes, int deletedCount, int skippedCount) CleanDirectoryContents(string dirPath, bool sendToRecycleBin, string pattern = null)
        {
            long freed = 0;
            int deleted = 0;
            int skipped = 0;
            if (string.IsNullOrWhiteSpace(dirPath) || !Directory.Exists(dirPath))
                return (0, 0, 0);

            if (!string.IsNullOrEmpty(pattern))
            {
                foreach (var f in Directory.EnumerateFiles(dirPath, pattern))
                {
                    try
                    {
                        long len = new FileInfo(f).Length;
                        if (sendToRecycleBin)
                            FileSystem.DeleteFile(f, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin);
                        else
                            File.Delete(f);
                        freed += len;
                        deleted++;
                    }
                    catch { skipped++; }
                }
                return (freed, deleted, skipped);
            }

            try
            {
                foreach (var f in Directory.EnumerateFiles(dirPath))
                {
                    try
                    {
                        long len = new FileInfo(f).Length;
                        if (sendToRecycleBin)
                            FileSystem.DeleteFile(f, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin);
                        else
                            File.Delete(f);
                        freed += len;
                        deleted++;
                    }
                    catch { skipped++; }
                }
                foreach (var d in Directory.EnumerateDirectories(dirPath))
                {
                    try
                    {
                        if ((File.GetAttributes(d) & FileAttributes.ReparsePoint) != 0)
                            continue;
                        var (b, c) = MeasureDirFast(d);
                        if (sendToRecycleBin)
                            FileSystem.DeleteDirectory(d, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin);
                        else
                            Directory.Delete(d, true);
                        freed += b;
                        deleted += Math.Max(1, c);
                    }
                    catch
                    {
                        // Partial clean inside locked folder
                        var sub = CleanDirectoryContents(d, sendToRecycleBin);
                        freed += sub.freedBytes;
                        deleted += sub.deletedCount;
                        skipped += sub.skippedCount;
                    }
                }
            }
            catch { }
            return (freed, deleted, skipped);
        }

        private static (long freedBytes, int deletedCount, int skippedCount) CleanPathTarget(string target, bool sendToRecycleBin, string pattern = null)
        {
            try
            {
                if (!string.IsNullOrEmpty(pattern))
                    return CleanDirectoryContents(target, sendToRecycleBin, pattern);

                if (File.Exists(target))
                {
                    long len = new FileInfo(target).Length;
                    if (sendToRecycleBin)
                        FileSystem.DeleteFile(target, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin);
                    else
                        File.Delete(target);
                    return (len, 1, 0);
                }
                if (Directory.Exists(target))
                    return CleanDirectoryContents(target, sendToRecycleBin);
            }
            catch { return (0, 0, 1); }
            return (0, 0, 0);
        }

        private sealed class WinCleanDef
        {
            public string Id { get; set; }
            public string Name { get; set; }
            public string Group { get; set; }
            public string Description { get; set; }
            public string Safety { get; set; } // "safe" | "moderate" | "privacy"
            public bool DefaultChecked { get; set; }
            public Func<(long bytes, int count, List<string> paths)> Measure { get; set; }
            public Func<bool, (long freed, int deleted, int skipped)> Clean { get; set; }
        }

        private static List<WinCleanDef> BuildWindowsCleanerDefs()
        {
            var localApp = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            var winDir = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
            var progData = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
            var userTemp = Path.GetTempPath();

            return new List<WinCleanDef>
            {
                new WinCleanDef
                {
                    Id = "temp_user",
                    Name = "Arquivos Temporários do Usuário (%TEMP%)",
                    Group = "Sistema & Temporários",
                    Description = "Restos de instaladores, caches temporários e arquivos de trabalho antigos.",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => { var (b, c) = MeasureDirFast(userTemp); return (b, c, new List<string> { userTemp }); },
                    Clean = (rec) => CleanDirectoryContents(userTemp, rec)
                },
                new WinCleanDef
                {
                    Id = "temp_win",
                    Name = "Arquivos Temporários do Windows",
                    Group = "Sistema & Temporários",
                    Description = "Pasta C:\\Windows\\Temp acumulada por serviços e atualizações.",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => { var p = Path.Combine(winDir, "Temp"); var (b, c) = MeasureDirFast(p); return (b, c, new List<string> { p }); },
                    Clean = (rec) => CleanDirectoryContents(Path.Combine(winDir, "Temp"), rec)
                },
                new WinCleanDef
                {
                    Id = "thumbcache",
                    Name = "Cache de Miniaturas e Ícones do Explorer",
                    Group = "Sistema & Temporários",
                    Description = "Arquivos thumbcache_*.db e iconcache_*.db (recriados automaticamente).",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => {
                        var p = Path.Combine(localApp, "Microsoft", "Windows", "Explorer");
                        var (b1, c1) = MeasureFileOrPattern(p, "thumbcache_*.db");
                        var (b2, c2) = MeasureFileOrPattern(p, "iconcache_*.db");
                        return (b1 + b2, c1 + c2, new List<string> { p });
                    },
                    Clean = (rec) => {
                        var p = Path.Combine(localApp, "Microsoft", "Windows", "Explorer");
                        var r1 = CleanPathTarget(p, rec, "thumbcache_*.db");
                        var r2 = CleanPathTarget(p, rec, "iconcache_*.db");
                        return (r1.freedBytes + r2.freedBytes, r1.deletedCount + r2.deletedCount, r1.skippedCount + r2.skippedCount);
                    }
                },
                new WinCleanDef
                {
                    Id = "shader_cache",
                    Name = "Cache de Shaders DirectX & Placa de Vídeo",
                    Group = "Desempenho & GPU",
                    Description = "D3DSCache, NVIDIA DXCache/GLCache e AMD DxCache (recompilados sob demanda).",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => {
                        var dirs = new[] {
                            Path.Combine(localApp, "D3DSCache"),
                            Path.Combine(localApp, "NVIDIA", "DXCache"),
                            Path.Combine(localApp, "NVIDIA", "GLCache"),
                            Path.Combine(localApp, "AMD", "DxCache"),
                            Path.Combine(localApp, "AMD", "GLCache"),
                        };
                        long tb = 0; int tc = 0; var ps = new List<string>();
                        foreach (var d in dirs) if (Directory.Exists(d)) { var (b, c) = MeasureDirFast(d); tb += b; tc += c; ps.Add(d); }
                        return (tb, tc, ps);
                    },
                    Clean = (rec) => {
                        var dirs = new[] {
                            Path.Combine(localApp, "D3DSCache"),
                            Path.Combine(localApp, "NVIDIA", "DXCache"),
                            Path.Combine(localApp, "NVIDIA", "GLCache"),
                            Path.Combine(localApp, "AMD", "DxCache"),
                            Path.Combine(localApp, "AMD", "GLCache"),
                        };
                        long f = 0; int del = 0, sk = 0;
                        foreach (var d in dirs) { var r = CleanDirectoryContents(d, rec); f += r.freedBytes; del += r.deletedCount; sk += r.skippedCount; }
                        return (f, del, sk);
                    }
                },
                new WinCleanDef
                {
                    Id = "wer",
                    Name = "Relatórios de Erro do Windows (WER)",
                    Group = "Diagnóstico & Logs",
                    Description = "Relatórios de travamentos antigos armazenados pelo Windows Error Reporting.",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => {
                        var dirs = new[] { Path.Combine(localApp, "Microsoft", "Windows", "WER"), Path.Combine(progData, "Microsoft", "Windows", "WER") };
                        long tb = 0; int tc = 0; var ps = new List<string>();
                        foreach (var d in dirs) if (Directory.Exists(d)) { var (b, c) = MeasureDirFast(d); tb += b; tc += c; ps.Add(d); }
                        return (tb, tc, ps);
                    },
                    Clean = (rec) => {
                        var dirs = new[] { Path.Combine(localApp, "Microsoft", "Windows", "WER"), Path.Combine(progData, "Microsoft", "Windows", "WER") };
                        long f = 0; int del = 0, sk = 0;
                        foreach (var d in dirs) { var r = CleanDirectoryContents(d, rec); f += r.freedBytes; del += r.deletedCount; sk += r.skippedCount; }
                        return (f, del, sk);
                    }
                },
                new WinCleanDef
                {
                    Id = "crash_dumps",
                    Name = "Despejos de Memória (Crash Dumps)",
                    Group = "Diagnóstico & Logs",
                    Description = "Arquivos .dmp gerados quando algum programa ou driver fechou inesperadamente.",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => {
                        var dirs = new[] { Path.Combine(localApp, "CrashDumps"), Path.Combine(winDir, "Minidump") };
                        long tb = 0; int tc = 0; var ps = new List<string>();
                        foreach (var d in dirs) if (Directory.Exists(d)) { var (b, c) = MeasureDirFast(d); tb += b; tc += c; ps.Add(d); }
                        return (tb, tc, ps);
                    },
                    Clean = (rec) => {
                        var dirs = new[] { Path.Combine(localApp, "CrashDumps"), Path.Combine(winDir, "Minidump") };
                        long f = 0; int del = 0, sk = 0;
                        foreach (var d in dirs) { var r = CleanDirectoryContents(d, rec); f += r.freedBytes; del += r.deletedCount; sk += r.skippedCount; }
                        return (f, del, sk);
                    }
                },
                new WinCleanDef
                {
                    Id = "win_logs",
                    Name = "Logs do Sistema e Instaladores",
                    Group = "Diagnóstico & Logs",
                    Description = "Registros antigos em C:\\Windows\\Logs e C:\\Windows\\Panther.",
                    Safety = "safe",
                    DefaultChecked = true,
                    Measure = () => {
                        var dirs = new[] { Path.Combine(winDir, "Logs"), Path.Combine(winDir, "Panther") };
                        long tb = 0; int tc = 0; var ps = new List<string>();
                        foreach (var d in dirs) if (Directory.Exists(d)) { var (b, c) = MeasureDirFast(d); tb += b; tc += c; ps.Add(d); }
                        return (tb, tc, ps);
                    },
                    Clean = (rec) => {
                        var dirs = new[] { Path.Combine(winDir, "Logs"), Path.Combine(winDir, "Panther") };
                        long f = 0; int del = 0, sk = 0;
                        foreach (var d in dirs) { var r = CleanDirectoryContents(d, rec); f += r.freedBytes; del += r.deletedCount; sk += r.skippedCount; }
                        return (f, del, sk);
                    }
                },
                new WinCleanDef
                {
                    Id = "wu_cache",
                    Name = "Cache de Downloads do Windows Update",
                    Group = "Atualizações & Entrega",
                    Description = "Pacotes já baixados em SoftwareDistribution\\Download (pode exigir Admin).",
                    Safety = "moderate",
                    DefaultChecked = false,
                    Measure = () => { var p = Path.Combine(winDir, "SoftwareDistribution", "Download"); var (b, c) = MeasureDirFast(p); return (b, c, new List<string> { p }); },
                    Clean = (rec) => CleanDirectoryContents(Path.Combine(winDir, "SoftwareDistribution", "Download"), rec)
                },
                new WinCleanDef
                {
                    Id = "delivery_opt",
                    Name = "Cache de Otimização de Entrega",
                    Group = "Atualizações & Entrega",
                    Description = "Arquivos P2P de atualizações do Windows Delivery Optimization.",
                    Safety = "moderate",
                    DefaultChecked = false,
                    Measure = () => { var p = Path.Combine(winDir, "ServiceProfiles", "NetworkService", "AppData", "Local", "Microsoft", "Windows", "DeliveryOptimization", "Cache"); var (b, c) = MeasureDirFast(p); return (b, c, new List<string> { p }); },
                    Clean = (rec) => CleanDirectoryContents(Path.Combine(winDir, "ServiceProfiles", "NetworkService", "AppData", "Local", "Microsoft", "Windows", "DeliveryOptimization", "Cache"), rec)
                },
                new WinCleanDef
                {
                    Id = "prefetch",
                    Name = "Arquivos Prefetch do Windows",
                    Group = "Desempenho & GPU",
                    Description = "Pré-carregamento em C:\\Windows\\Prefetch (o Windows recria apenas os usados).",
                    Safety = "moderate",
                    DefaultChecked = false,
                    Measure = () => { var p = Path.Combine(winDir, "Prefetch"); var (b, c) = MeasureDirFast(p); return (b, c, new List<string> { p }); },
                    Clean = (rec) => CleanDirectoryContents(Path.Combine(winDir, "Prefetch"), rec)
                },
                new WinCleanDef
                {
                    Id = "recycle_bin",
                    Name = "Lixeira do Windows",
                    Group = "Armazenamento",
                    Description = "Esvazia permanentemente todos os arquivos atualmente na Lixeira.",
                    Safety = "moderate",
                    DefaultChecked = false,
                    Measure = () => {
                        var info = new SHQUERYRBINFO { cbSize = Marshal.SizeOf<SHQUERYRBINFO>() };
                        SHQueryRecycleBinW(null, ref info);
                        return (Math.Max(0, info.i64Size), (int)Math.Max(0, info.i64NumItems), new List<string> { "Lixeira do Windows" });
                    },
                    Clean = (_) => {
                        var info = new SHQUERYRBINFO { cbSize = Marshal.SizeOf<SHQUERYRBINFO>() };
                        SHQueryRecycleBinW(null, ref info);
                        int hr = SHEmptyRecycleBinW(IntPtr.Zero, null, 0x07); // SHERB_NOCONFIRMATION | NOPROGRESSUI | NOSOUND
                        if (hr == 0) return (Math.Max(0, info.i64Size), (int)Math.Max(0, info.i64NumItems), 0);
                        return (0, 0, (int)Math.Max(0, info.i64NumItems));
                    }
                },
                new WinCleanDef
                {
                    Id = "recent_docs",
                    Name = "Histórico de Arquivos Recentes & Jump Lists",
                    Group = "Privacidade",
                    Description = "Limpa a lista de documentos abertos recentemente no Explorer e barra de tarefas.",
                    Safety = "privacy",
                    DefaultChecked = false,
                    Measure = () => {
                        var p = Path.Combine(appData, "Microsoft", "Windows", "Recent");
                        var (b, c) = MeasureDirFast(p);
                        return (b, c, new List<string> { p });
                    },
                    Clean = (rec) => CleanDirectoryContents(Path.Combine(appData, "Microsoft", "Windows", "Recent"), rec)
                }
            };
        }

        private static object HandleScanWindowsJunk(string reqId)
        {
            var defs = BuildWindowsCleanerDefs();
            var list = new List<object>(defs.Count);
            int idx = 0;
            foreach (var def in defs)
            {
                idx++;
                EmitProgress(reqId, "win_scan", idx, defs.Count, $"Analisando {def.Name}...");
                var (bytes, count, paths) = def.Measure();
                list.Add(new
                {
                    id = def.Id,
                    name = def.Name,
                    group = def.Group,
                    description = def.Description,
                    safety = def.Safety,
                    defaultChecked = def.DefaultChecked,
                    sizeBytes = bytes,
                    fileCount = count,
                    paths
                });
            }
            return list;
        }

        private static object HandleCleanWindowsJunk(string reqId, JsonElement payload)
        {
            var ids = payload.TryGetProperty("ids", out var idsEl)
                ? idsEl.EnumerateArray().Select(x => x.GetString()).Where(x => x != null).ToHashSet()
                : new HashSet<string>();
            bool sendToRecycleBin = GetBool(payload, "sendToRecycleBin", false);

            var defs = BuildWindowsCleanerDefs().Where(d => ids.Contains(d.Id)).ToList();
            long totalFreed = 0;
            int totalDeleted = 0;
            int totalSkipped = 0;
            int idx = 0;
            foreach (var def in defs)
            {
                idx++;
                EmitProgress(reqId, "win_clean", idx, defs.Count, $"Limpando {def.Name}...");
                var (freed, deleted, skipped) = def.Clean(sendToRecycleBin);
                totalFreed += freed;
                totalDeleted += deleted;
                totalSkipped += skipped;
            }
            return new { freedBytes = totalFreed, deletedCount = totalDeleted, skippedCount = totalSkipped };
        }

        private static object HandleFlushDns()
        {
            var psi = new ProcessStartInfo("ipconfig.exe", "/flushdns")
            {
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardOutput = true
            };
            using var p = Process.Start(psi);
            p?.WaitForExit(5000);
            return new { flushed = p?.ExitCode == 0 };
        }

        private sealed class BrowserDef
        {
            public string Id { get; set; }
            public string Name { get; set; }
            public string Engine { get; set; } // "chromium" | "firefox"
            public string ProcessName { get; set; }
            public List<string> ProfileRoots { get; set; }
        }

        private static List<BrowserDef> GetBrowserDefs()
        {
            var localApp = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);

            return new List<BrowserDef>
            {
                new BrowserDef { Id = "chrome", Name = "Google Chrome", Engine = "chromium", ProcessName = "chrome",
                    ProfileRoots = DiscoverChromiumProfiles(Path.Combine(localApp, "Google", "Chrome", "User Data")) },
                new BrowserDef { Id = "msedge", Name = "Microsoft Edge", Engine = "chromium", ProcessName = "msedge",
                    ProfileRoots = DiscoverChromiumProfiles(Path.Combine(localApp, "Microsoft", "Edge", "User Data")) },
                new BrowserDef { Id = "brave", Name = "Brave Browser", Engine = "chromium", ProcessName = "brave",
                    ProfileRoots = DiscoverChromiumProfiles(Path.Combine(localApp, "BraveSoftware", "Brave-Browser", "User Data")) },
                new BrowserDef { Id = "opera", Name = "Opera", Engine = "chromium", ProcessName = "opera",
                    ProfileRoots = DiscoverSingleOrSubProfiles(Path.Combine(appData, "Opera Software", "Opera Stable"), Path.Combine(localApp, "Opera Software", "Opera Stable")) },
                new BrowserDef { Id = "operagx", Name = "Opera GX", Engine = "chromium", ProcessName = "opera",
                    ProfileRoots = DiscoverSingleOrSubProfiles(Path.Combine(appData, "Opera Software", "Opera GX Stable"), Path.Combine(localApp, "Opera Software", "Opera GX Stable")) },
                new BrowserDef { Id = "vivaldi", Name = "Vivaldi", Engine = "chromium", ProcessName = "vivaldi",
                    ProfileRoots = DiscoverChromiumProfiles(Path.Combine(localApp, "Vivaldi", "User Data")) },
                new BrowserDef { Id = "firefox", Name = "Mozilla Firefox", Engine = "firefox", ProcessName = "firefox",
                    ProfileRoots = DiscoverFirefoxProfiles(Path.Combine(appData, "Mozilla", "Firefox", "Profiles"), Path.Combine(localApp, "Mozilla", "Firefox", "Profiles")) }
            };
        }

        private static List<string> DiscoverChromiumProfiles(string userDataDir)
        {
            var res = new List<string>();
            if (!Directory.Exists(userDataDir)) return res;
            res.Add(userDataDir);
            var def = Path.Combine(userDataDir, "Default");
            if (Directory.Exists(def)) res.Add(def);
            try
            {
                foreach (var d in Directory.EnumerateDirectories(userDataDir, "Profile *"))
                    res.Add(d);
            }
            catch { }
            return res;
        }

        private static List<string> DiscoverSingleOrSubProfiles(params string[] dirs)
        {
            var res = new List<string>();
            foreach (var d in dirs)
            {
                if (Directory.Exists(d)) res.Add(d);
            }
            return res;
        }

        private static List<string> DiscoverFirefoxProfiles(params string[] roots)
        {
            var res = new List<string>();
            foreach (var r in roots)
            {
                if (!Directory.Exists(r)) continue;
                try
                {
                    foreach (var d in Directory.EnumerateDirectories(r))
                        res.Add(d);
                }
                catch { }
            }
            return res;
        }

        private static List<(string path, string pattern)> GetBrowserCategoryTargets(BrowserDef b, string catId)
        {
            var targets = new List<(string, string)>();
            foreach (var prof in b.ProfileRoots)
            {
                if (b.Engine == "chromium")
                {
                    switch (catId)
                    {
                        case "cache":
                            targets.Add((Path.Combine(prof, "Cache"), null));
                            targets.Add((Path.Combine(prof, "Code Cache"), null));
                            targets.Add((Path.Combine(prof, "GPUCache"), null));
                            targets.Add((Path.Combine(prof, "ShaderCache"), null));
                            targets.Add((Path.Combine(prof, "GrShaderCache"), null));
                            targets.Add((Path.Combine(prof, "GraphiteDawnCache"), null));
                            targets.Add((Path.Combine(prof, "Service Worker", "CacheStorage"), null));
                            break;
                        case "crash_logs":
                            targets.Add((Path.Combine(prof, "Crashpad"), null));
                            targets.Add((Path.Combine(prof, "BrowserMetrics"), null));
                            targets.Add((Path.Combine(prof, "chrome_debug.log"), null));
                            break;
                        case "cookies":
                            targets.Add((Path.Combine(prof, "Network", "Cookies"), null));
                            targets.Add((Path.Combine(prof, "Network", "Cookies-journal"), null));
                            targets.Add((Path.Combine(prof, "Cookies"), null));
                            break;
                        case "history":
                            targets.Add((Path.Combine(prof, "History"), null));
                            targets.Add((Path.Combine(prof, "History-journal"), null));
                            targets.Add((Path.Combine(prof, "Visited Links"), null));
                            targets.Add((Path.Combine(prof, "Top Sites"), null));
                            break;
                        case "sessions":
                            targets.Add((Path.Combine(prof, "Sessions"), null));
                            targets.Add((Path.Combine(prof, "Session Storage"), null));
                            break;
                        case "autofill":
                            targets.Add((Path.Combine(prof, "Web Data"), null));
                            targets.Add((Path.Combine(prof, "Web Data-journal"), null));
                            break;
                    }
                }
                else // firefox
                {
                    switch (catId)
                    {
                        case "cache":
                            targets.Add((Path.Combine(prof, "cache2"), null));
                            targets.Add((Path.Combine(prof, "startupCache"), null));
                            targets.Add((Path.Combine(prof, "shader-cache"), null));
                            targets.Add((Path.Combine(prof, "OfflineCache"), null));
                            break;
                        case "crash_logs":
                            targets.Add((Path.Combine(prof, "crashes"), null));
                            targets.Add((Path.Combine(prof, "minidumps"), null));
                            targets.Add((Path.Combine(prof, "datareporting"), null));
                            break;
                        case "cookies":
                            targets.Add((Path.Combine(prof, "cookies.sqlite"), null));
                            targets.Add((Path.Combine(prof, "cookies.sqlite-wal"), null));
                            break;
                        case "history":
                            targets.Add((Path.Combine(prof, "favicons.sqlite"), null));
                            targets.Add((Path.Combine(prof, "favicons.sqlite-wal"), null));
                            break;
                        case "sessions":
                            targets.Add((Path.Combine(prof, "sessionstore-backups"), null));
                            targets.Add((Path.Combine(prof, "sessionstore.jsonlz4"), null));
                            break;
                        case "autofill":
                            targets.Add((Path.Combine(prof, "formhistory.sqlite"), null));
                            break;
                    }
                }
            }
            return targets;
        }

        private static object HandleScanBrowsers(string reqId)
        {
            var browsers = GetBrowserDefs().Where(b => b.ProfileRoots.Count > 0).ToList();
            var (runningNames, _) = SnapshotRunningProcesses();

            var catSpecs = new[]
            {
                (id: "cache", name: "Cache de Navegação & GPU", safety: "safe", def: true),
                (id: "crash_logs", name: "Logs e Relatórios de Falha", safety: "safe", def: true),
                (id: "cookies", name: "Cookies e Sessões Logadas", safety: "privacy", def: false),
                (id: "history", name: "Histórico e Sites Visitados", safety: "privacy", def: false),
                (id: "sessions", name: "Abas e Sessões Salvas", safety: "privacy", def: false),
                (id: "autofill", name: "Dados de Formulários", safety: "privacy", def: false),
            };

            var output = new List<object>(browsers.Count);
            int idx = 0;
            foreach (var b in browsers)
            {
                idx++;
                EmitProgress(reqId, "browser_scan", idx, browsers.Count, $"Analisando {b.Name}...");

                var cats = new List<object>(catSpecs.Length);
                long browserTotal = 0;
                foreach (var cs in catSpecs)
                {
                    var targets = GetBrowserCategoryTargets(b, cs.id);
                    long tb = 0; int tc = 0;
                    foreach (var (tp, pat) in targets)
                    {
                        var (mb, mc) = MeasureFileOrPattern(tp, pat);
                        tb += mb;
                        tc += mc;
                    }
                    browserTotal += tb;
                    cats.Add(new
                    {
                        id = $"{b.Id}:{cs.id}",
                        categoryId = cs.id,
                        name = cs.name,
                        safety = cs.safety,
                        defaultChecked = cs.def,
                        sizeBytes = tb,
                        fileCount = tc
                    });
                }

                output.Add(new
                {
                    id = b.Id,
                    name = b.Name,
                    processName = b.ProcessName,
                    isRunning = runningNames.Contains(b.ProcessName),
                    profileCount = Math.Max(1, b.ProfileRoots.Count - (b.Engine == "chromium" ? 1 : 0)),
                    totalSizeBytes = browserTotal,
                    categories = cats
                });
            }
            return output;
        }

        private static object HandleCleanBrowsers(string reqId, JsonElement payload)
        {
            var keys = payload.TryGetProperty("keys", out var kEl)
                ? kEl.EnumerateArray().Select(x => x.GetString()).Where(x => x != null).ToHashSet()
                : new HashSet<string>();

            var browsers = GetBrowserDefs().Where(b => b.ProfileRoots.Count > 0).ToList();
            long totalFreed = 0;
            int totalDeleted = 0;
            int totalSkipped = 0;
            int idx = 0;
            foreach (var b in browsers)
            {
                idx++;
                EmitProgress(reqId, "browser_clean", idx, browsers.Count, $"Limpando {b.Name}...");
                foreach (var catId in new[] { "cache", "crash_logs", "cookies", "history", "sessions", "autofill" })
                {
                    if (!keys.Contains($"{b.Id}:{catId}")) continue;
                    foreach (var (tp, pat) in GetBrowserCategoryTargets(b, catId))
                    {
                        var r = CleanPathTarget(tp, false, pat);
                        totalFreed += r.freedBytes;
                        totalDeleted += r.deletedCount;
                        totalSkipped += r.skippedCount;
                    }
                }
            }
            return new { freedBytes = totalFreed, deletedCount = totalDeleted, skippedCount = totalSkipped };
        }

        private static object HandleCloseBrowser(JsonElement payload)
        {
            var procName = GetStr(payload, "processName");
            if (string.IsNullOrWhiteSpace(procName)) return new { closed = 0 };
            int closed = 0;
            foreach (var p in Process.GetProcessesByName(procName))
            {
                try { p.Kill(); closed++; } catch { } finally { p.Dispose(); }
            }
            return new { closed };
        }

        private sealed class RunningProcessDto
        {
            public int Pid { get; set; }
            public string Name { get; set; }
            public string ExePath { get; set; }
        }

        private sealed class AppDto
        {
            public string Id { get; set; }
            public string DisplayName { get; set; }
            public string Publisher { get; set; }
            public string Version { get; set; }
            public string InstallDate { get; set; }
            public long EstimatedSizeBytes { get; set; }
            public string InstallLocation { get; set; }
            public string UninstallerLocation { get; set; }
            public string UninstallString { get; set; }
            public string QuietUninstallString { get; set; }
            public string ModifyPath { get; set; }
            public bool ModifyPossible { get; set; }
            public bool QuietPossible { get; set; }
            public bool UninstallPossible { get; set; }
            public bool IsValid { get; set; }
            public bool HasMsiGuid { get; set; }
            public string MsiGuid { get; set; }
            public string UninstallerKind { get; set; }
            public string Category { get; set; }
            public bool IsSystemComponent { get; set; }
            public bool IsProtected { get; set; }
            public bool Is64Bit { get; set; }
            public bool IsOrphaned { get; set; }
            public bool IsUpdate { get; set; }
            public string RegistryPath { get; set; }
            public string AboutUrl { get; set; }
            public string Comment { get; set; }
            public int StartupCount { get; set; }
            public string IconBase64 { get; set; }
        }
    }
}
