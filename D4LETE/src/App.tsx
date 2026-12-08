import React, { useCallback, useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Crosshair, Layers, Power } from "lucide-react";
import { api } from "./api";
import { TitleBar } from "./components/TitleBar";
import { ProgramsView } from "./components/ProgramsView";
import { StartupView } from "./components/StartupView";
import { HunterView } from "./components/HunterView";
import { UninstallModal } from "./components/UninstallModal";
import type { AppEntry, ProgressEvent, StartupEntry } from "./types";

type NavSection = "programs" | "startup" | "hunter";

export function App() {
  const [section, setSection] = useState<NavSection>("programs");
  const [isElevated, setIsElevated] = useState(false);

  const [apps, setApps] = useState<AppEntry[]>([]);
  const [appsLoading, setAppsLoading] = useState(true);
  const [includeSystem, setIncludeSystem] = useState(false);
  const [progress, setProgress] = useState<ProgressEvent | null>(null);

  const [startupItems, setStartupItems] = useState<StartupEntry[]>([]);
  const [startupLoading, setStartupLoading] = useState(false);
  const [startupLoaded, setStartupLoaded] = useState(false);

  const [uninstallQueue, setUninstallQueue] = useState<{
    apps: AppEntry[];
    silent: boolean;
    cleanJunk: boolean;
  } | null>(null);

  const [toast, setToast] = useState<{ msg: string; tone: "info" | "error" } | null>(null);

  const notify = useCallback((msg: string, tone: "info" | "error" = "info") => {
    setToast({ msg, tone });
    setTimeout(() => {
      setToast((prev) => (prev?.msg === msg ? null : prev));
    }, 3800);
  }, []);

  const loadApps = useCallback(
    async (incSys = includeSystem) => {
      setAppsLoading(true);
      try {
        const list = await api.listApps(incSys);
        setApps(list);
      } catch (e: unknown) {
        notify(`Falha ao carregar programas: ${String(e)}`, "error");
      } finally {
        setAppsLoading(false);
        setProgress(null);
      }
    },
    [includeSystem, notify]
  );

  const loadStartup = useCallback(async () => {
    setStartupLoading(true);
    try {
      const list = await api.listStartup();
      setStartupItems(list);
      setStartupLoaded(true);
    } catch (e: unknown) {
      notify(`Falha ao carregar inicialização: ${String(e)}`, "error");
    } finally {
      setStartupLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    api.isElevated().then(setIsElevated).catch(() => {});
    loadApps(false);
    loadStartup();
  }, []);

  useEffect(() => {
    let unlistenProg: (() => void) | null = null;
    let unlistenHunter: (() => void) | null = null;

    api.onProgress((ev) => setProgress(ev)).then((fn) => {
      unlistenProg = fn;
    });

    api
      .onHunterAction((action) => {
        if (action.type === "uninstall") {
          setSection("programs");
          setApps((currentApps) => {
            const found = currentApps.find((a) => a.id === action.appId);
            if (found) {
              setUninstallQueue({
                apps: [found],
                silent: action.silent,
                cleanJunk: true,
              });
            }
            return currentApps;
          });
        }
      })
      .then((fn) => {
        unlistenHunter = fn;
      });

    return () => {
      if (unlistenProg) unlistenProg();
      if (unlistenHunter) unlistenHunter();
    };
  }, []);

  const handleToggleIncludeSystem = () => {
    const next = !includeSystem;
    setIncludeSystem(next);
    loadApps(next);
  };

  const handleLaunchHunter = async () => {
    try {
      await api.hunterEnter();
    } catch (e: unknown) {
      notify(`Erro ao iniciar Modo de Caça: ${String(e)}`, "error");
    }
  };

  const navItems: { id: NavSection; label: string; icon: React.ElementType; badge?: number }[] = [
    { id: "programs", label: "Programas", icon: Layers, badge: apps.length || undefined },
    {
      id: "startup",
      label: "Inicialização",
      icon: Power,
      badge: startupLoaded ? startupItems.filter((i) => !i.disabled).length : undefined,
    },
    { id: "hunter", label: "Modo de Caça", icon: Crosshair },
  ];

  return (
    <div className="w-full h-full rounded-2xl app-shell flex flex-col overflow-hidden text-white relative">
      <TitleBar isElevated={isElevated} onLaunchHunter={handleLaunchHunter} />

      <div className="flex-1 min-h-0 flex">
        {/* Sidebar */}
        <aside className="w-56 border-r border-white/[0.06] bg-black/35 p-3.5 flex flex-col justify-between shrink-0">
          <nav className="space-y-1">
            {navItems.map((item) => {
              const active = section === item.id;
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  onClick={() => {
                    setSection(item.id);
                    if (item.id === "startup" && !startupLoaded) loadStartup();
                  }}
                  className={`relative w-full px-3.5 py-2.5 rounded-xl text-xs font-medium flex items-center justify-between transition-colors ${
                    active ? "text-white" : "text-zinc-400 hover:text-zinc-200 hover:bg-white/[0.03]"
                  }`}
                >
                  {active && (
                    <motion.div
                      layoutId="sidebar-active-bg"
                      transition={{ type: "spring", stiffness: 420, damping: 32 }}
                      className="absolute inset-0 rounded-xl bg-white/[0.08] border border-white/[0.12] shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]"
                    />
                  )}
                  <span className="relative z-10 flex items-center gap-2.5">
                    <Icon className={`w-4 h-4 ${active ? "text-white" : "text-zinc-500"}`} />
                    <span>{item.label}</span>
                  </span>
                  {item.badge !== undefined && (
                    <span
                      className={`relative z-10 text-[10px] font-mono px-1.5 py-0.5 rounded-md ${
                        active ? "bg-white/15 text-white" : "bg-white/[0.04] text-zinc-500"
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>

          {/* Footer Badge */}
          <div className="p-3 rounded-xl bg-white/[0.025] border border-white/[0.06] space-y-1">
            <div className="flex items-center justify-between">
              <span className="text-[10px] font-mono uppercase tracking-widest text-zinc-400">
                D4LETE v1.0
              </span>
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]" />
            </div>
            <p className="text-[10px] text-zinc-500 leading-snug">
              Rust Core + Motor Bulk Crap Uninstaller (.NET 8)
            </p>
          </div>
        </aside>

        {/* Active View */}
        <main className="flex-1 min-w-0 min-h-0 flex flex-col">
          {section === "programs" && (
            <ProgramsView
              apps={apps}
              loading={appsLoading}
              progress={progress}
              includeSystem={includeSystem}
              onToggleIncludeSystem={handleToggleIncludeSystem}
              onRefresh={() => loadApps(includeSystem)}
              onStartUninstall={(targets, silent, cleanJunk) =>
                setUninstallQueue({ apps: targets, silent, cleanJunk })
              }
              onNotify={notify}
            />
          )}

          {section === "startup" && (
            <StartupView
              items={startupItems}
              loading={startupLoading}
              onRefresh={loadStartup}
              onUpdateItem={(id, disabled) =>
                setStartupItems((prev) =>
                  prev.map((i) => (i.id === id ? { ...i, disabled } : i))
                )
              }
              onRemoveItem={(id) =>
                setStartupItems((prev) => prev.filter((i) => i.id !== id))
              }
              onNotify={notify}
            />
          )}

          {section === "hunter" && <HunterView onLaunchHunter={handleLaunchHunter} />}
        </main>
      </div>

      {/* Uninstall & Junk Cleanup Modal */}
      {uninstallQueue && (
        <UninstallModal
          apps={uninstallQueue.apps}
          initialSilent={uninstallQueue.silent}
          initialCleanJunk={uninstallQueue.cleanJunk}
          onClose={() => setUninstallQueue(null)}
          onCompleted={() => {
            setUninstallQueue(null);
            loadApps(includeSystem);
            loadStartup();
          }}
        />
      )}

      {/* Toast Notification */}
      <AnimatePresence>
        {toast && (
          <motion.div
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 16 }}
            className={`fixed bottom-5 right-5 z-50 px-4 py-2.5 rounded-xl border backdrop-blur-xl text-xs font-medium shadow-2xl ${
              toast.tone === "error"
                ? "bg-red-950/90 border-red-500/35 text-red-200"
                : "bg-[#111114]/95 border-white/15 text-zinc-100"
            }`}
          >
            {toast.msg}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default App;
