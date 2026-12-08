import React, { useMemo, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  AppWindow,
  ArrowUpDown,
  Box,
  Check,
  FolderOpen,
  Gamepad2,
  HardDrive,
  Layers,
  Loader2,
  Power,
  RefreshCw,
  Search,
  Shield,
  Sparkles,
  Trash2,
  Zap,
} from "lucide-react";
import { api, formatBytes } from "../api";
import type { AppCategory, AppEntry, ProgressEvent } from "../types";

interface ProgramsViewProps {
  apps: AppEntry[];
  loading: boolean;
  progress: ProgressEvent | null;
  includeSystem: boolean;
  onToggleIncludeSystem: () => void;
  onRefresh: () => void;
  onStartUninstall: (targets: AppEntry[], silent: boolean, cleanJunk: boolean) => void;
  onNotify: (msg: string, tone?: "info" | "error") => void;
}

type FilterTab = "all" | AppCategory;
type SortKey = "name" | "size" | "date";

export const ProgramsView: React.FC<ProgramsViewProps> = ({
  apps,
  loading,
  progress,
  includeSystem,
  onToggleIncludeSystem,
  onRefresh,
  onStartUninstall,
  onNotify,
}) => {
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState<FilterTab>("all");
  const [sortBy, setSortBy] = useState<SortKey>("name");
  const [sortAsc, setSortAsc] = useState(true);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [focusedId, setFocusedId] = useState<string | null>(null);
  const [bulkSilent, setBulkSilent] = useState(false);
  const [bulkCleanJunk, setBulkCleanJunk] = useState(true);

  const counts = useMemo(() => {
    const c = { all: apps.length, desktop: 0, store: 0, game: 0, system: 0 };
    for (const a of apps) c[a.category] = (c[a.category] || 0) + 1;
    return c;
  }, [apps]);

  const totalSize = useMemo(
    () => apps.reduce((acc, a) => acc + (a.estimatedSizeBytes || 0), 0),
    [apps]
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    const list = apps.filter((a) => {
      if (category !== "all" && a.category !== category) return false;
      if (!q) return true;
      return (
        a.displayName.toLowerCase().includes(q) ||
        a.publisher.toLowerCase().includes(q) ||
        a.uninstallerKind.toLowerCase().includes(q)
      );
    });

    return [...list].sort((a, b) => {
      let cmp = 0;
      if (sortBy === "name") cmp = a.displayName.localeCompare(b.displayName);
      else if (sortBy === "size") cmp = (a.estimatedSizeBytes || 0) - (b.estimatedSizeBytes || 0);
      else if (sortBy === "date") cmp = (a.installDate || "").localeCompare(b.installDate || "");
      return sortAsc ? cmp : -cmp;
    });
  }, [apps, search, category, sortBy, sortAsc]);

  const focusedApp = useMemo(
    () => apps.find((a) => a.id === focusedId) || null,
    [apps, focusedId]
  );

  const selectedApps = useMemo(
    () => apps.filter((a) => selectedIds.has(a.id)),
    [apps, selectedIds]
  );

  const toggleSelect = (id: string, e: React.MouseEvent) => {
    e.stopPropagation();
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleSort = (key: SortKey) => {
    if (sortBy === key) setSortAsc(!sortAsc);
    else {
      setSortBy(key);
      setSortAsc(key === "name");
    }
  };

  const handleOpenFolder = async (id: string) => {
    try {
      await api.openInstallLocation(id);
    } catch (e: unknown) {
      onNotify(String(e), "error");
    }
  };

  const tabs: { id: FilterTab; label: string; icon: React.ElementType; count: number }[] = [
    { id: "all", label: "Todos", icon: Layers, count: counts.all },
    { id: "desktop", label: "Desktop", icon: AppWindow, count: counts.desktop },
    { id: "store", label: "Microsoft Store", icon: Box, count: counts.store },
    { id: "game", label: "Jogos", icon: Gamepad2, count: counts.game },
  ];

  const categoryBadge = (cat: AppCategory) => {
    if (cat === "store") return "UWP";
    if (cat === "game") return "JOGO";
    if (cat === "system") return "SISTEMA";
    return "WIN32";
  };

  return (
    <div className="flex-1 flex flex-col min-h-0 p-6 gap-4 relative">
      {/* Header & Telemetry */}
      <div className="flex items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight chrome-text">Programas Instalados</h1>
          <p className="text-xs text-zinc-500 mt-0.5">
            Desinstalação limpa com varredura de resíduos e modo silencioso via motor BCU.
          </p>
        </div>

        <div className="flex items-center gap-2.5">
          <div className="px-3.5 py-2 rounded-xl bg-white/[0.03] border border-white/[0.07] flex items-center gap-3.5">
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                Apps
              </div>
              <div className="text-sm font-mono font-semibold text-white">{apps.length}</div>
            </div>
            <div className="w-px h-6 bg-white/10" />
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                Espaço Est.
              </div>
              <div className="text-sm font-mono font-semibold text-zinc-300">
                {formatBytes(totalSize)}
              </div>
            </div>
          </div>

          <button
            onClick={onToggleIncludeSystem}
            className={`h-10 px-3 rounded-xl border text-xs font-medium flex items-center gap-1.5 transition-all ${
              includeSystem
                ? "bg-white/[0.1] border-white/25 text-white"
                : "bg-white/[0.03] border-white/[0.08] text-zinc-400 hover:text-zinc-200"
            }`}
            title="Mostrar componentes do sistema"
          >
            <Shield className="w-3.5 h-3.5" />
            <span>Sistema</span>
          </button>

          <button
            onClick={onRefresh}
            disabled={loading}
            className="h-10 px-3.5 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] border border-white/10 text-xs font-medium text-zinc-200 flex items-center gap-2 transition-colors disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Reescanear</span>
          </button>
        </div>
      </div>

      {/* Filter Bar + Search + Sort */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1 p-1 rounded-xl bg-white/[0.03] border border-white/[0.07]">
          {tabs.map((tab) => {
            const active = category === tab.id;
            const Icon = tab.icon;
            return (
              <button
                key={tab.id}
                onClick={() => setCategory(tab.id)}
                className={`relative px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition-colors ${
                  active ? "text-black" : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {active && (
                  <motion.div
                    layoutId="apps-category-pill"
                    transition={{ type: "spring", stiffness: 450, damping: 34 }}
                    className="absolute inset-0 rounded-lg bg-white shadow-[0_0_16px_rgba(255,255,255,0.2)]"
                  />
                )}
                <Icon className="w-3.5 h-3.5 relative z-10" />
                <span className="relative z-10">{tab.label}</span>
                <span
                  className={`relative z-10 text-[10px] font-mono px-1 rounded ${
                    active ? "bg-black/15 text-black" : "text-zinc-500"
                  }`}
                >
                  {tab.count}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          <div className="relative w-64">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Buscar programa ou fabricante..."
              className="w-full h-9 pl-9 pr-3 rounded-xl bg-white/[0.04] border border-white/[0.08] focus:border-white/25 focus:outline-none text-xs text-white placeholder:text-zinc-600 transition-colors"
            />
          </div>

          <div className="flex items-center rounded-xl bg-white/[0.03] border border-white/[0.08] p-0.5 text-[11px]">
            {(
              [
                { k: "name", l: "Nome" },
                { k: "size", l: "Tamanho" },
                { k: "date", l: "Data" },
              ] as { k: SortKey; l: string }[]
            ).map((s) => (
              <button
                key={s.k}
                onClick={() => handleSort(s.k)}
                className={`px-2.5 py-1.5 rounded-lg flex items-center gap-1 transition-colors ${
                  sortBy === s.k ? "bg-white/10 text-white" : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                <span>{s.l}</span>
                {sortBy === s.k && <ArrowUpDown className="w-3 h-3 opacity-70" />}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Main Content Split: App List + Inspector */}
      <div className="flex-1 min-h-0 flex gap-4">
        {/* List Container */}
        <div className="flex-1 min-w-0 rounded-2xl glass-panel overflow-hidden flex flex-col">
          {loading && apps.length === 0 ? (
            <div className="flex-1 flex flex-col items-center justify-center gap-4 text-center p-8">
              <div className="relative w-14 h-14 flex items-center justify-center">
                <div className="absolute inset-0 rounded-full border border-white/15 animate-ping opacity-25" />
                <Loader2 className="w-7 h-7 text-white animate-spin" />
              </div>
              <div>
                <div className="text-sm font-medium text-white">
                  {progress?.message || "Mapeando programas instalados..."}
                </div>
                <div className="text-[11px] font-mono text-zinc-500 mt-1">
                  WIN32 • MICROSOFT STORE • STEAM • OCULUS
                </div>
              </div>
            </div>
          ) : filtered.length === 0 ? (
            <div className="flex-1 flex items-center justify-center text-xs text-zinc-500">
              Nenhum programa encontrado para esse filtro.
            </div>
          ) : (
            <div className="flex-1 overflow-y-auto divide-y divide-white/[0.045]">
              {filtered.map((app) => {
                const isSelected = selectedIds.has(app.id);
                const isFocused = focusedId === app.id;

                return (
                  <div
                    key={app.id}
                    onClick={() => setFocusedId(app.id)}
                    className={`group px-4 py-2.5 flex items-center gap-3.5 cursor-pointer transition-all ${
                      isFocused
                        ? "bg-white/[0.08]"
                        : isSelected
                        ? "bg-white/[0.05]"
                        : "hover:bg-white/[0.03]"
                    }`}
                  >
                    {/* Checkbox */}
                    <button
                      onClick={(e) => toggleSelect(app.id, e)}
                      className={`w-4 h-4 rounded flex items-center justify-center border shrink-0 transition-all ${
                        isSelected
                          ? "bg-white border-white text-black"
                          : "border-zinc-700 group-hover:border-zinc-500"
                      }`}
                    >
                      {isSelected && <Check className="w-3 h-3 stroke-[3]" />}
                    </button>

                    {/* App Icon */}
                    <div className="w-8 h-8 rounded-lg bg-white/[0.05] border border-white/[0.07] flex items-center justify-center shrink-0 overflow-hidden">
                      {app.iconBase64 ? (
                        <img src={app.iconBase64} alt="" className="w-5 h-5" />
                      ) : (
                        <AppWindow className="w-4 h-4 text-zinc-500" />
                      )}
                    </div>

                    {/* Name & Publisher */}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="text-xs font-medium text-white truncate">
                          {app.displayName}
                        </span>
                        {app.version && (
                          <span className="text-[10px] font-mono text-zinc-500 shrink-0">
                            v{app.version}
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] text-zinc-500 truncate">
                        {app.publisher || "Fabricante desconhecido"}
                      </div>
                    </div>

                    {/* Tags */}
                    <div className="hidden lg:flex items-center gap-1.5 shrink-0">
                      <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.05] text-zinc-400 border border-white/[0.06]">
                        {categoryBadge(app.category)}
                      </span>
                      {app.quietPossible && (
                        <span
                          title="Suporta desinstalação silenciosa"
                          className="p-1 rounded bg-white/[0.05] text-zinc-300 border border-white/[0.06]"
                        >
                          <Zap className="w-3 h-3" />
                        </span>
                      )}
                    </div>

                    {/* Size & Date */}
                    <div className="w-20 text-right shrink-0">
                      <div className="text-xs font-mono text-zinc-300">
                        {formatBytes(app.estimatedSizeBytes)}
                      </div>
                      <div className="text-[10px] font-mono text-zinc-600">
                        {app.installDate || "—"}
                      </div>
                    </div>

                    {/* Quick Uninstall */}
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onStartUninstall([app], false, true);
                      }}
                      title="Desinstalar"
                      className="opacity-0 group-hover:opacity-100 w-8 h-8 rounded-lg flex items-center justify-center text-zinc-400 hover:text-red-400 hover:bg-red-500/10 transition-all shrink-0"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Right Inspector Panel */}
        <AnimatePresence>
          {focusedApp && (
            <motion.aside
              initial={{ opacity: 0, x: 20, width: 0 }}
              animate={{ opacity: 1, x: 0, width: 310 }}
              exit={{ opacity: 0, x: 20, width: 0 }}
              transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
              className="rounded-2xl glass-panel overflow-hidden flex flex-col shrink-0"
            >
              <div className="p-5 border-b border-white/[0.06]">
                <div className="flex items-start gap-3.5">
                  <div className="w-12 h-12 rounded-xl bg-white/[0.06] border border-white/10 flex items-center justify-center shrink-0">
                    {focusedApp.iconBase64 ? (
                      <img src={focusedApp.iconBase64} alt="" className="w-7 h-7" />
                    ) : (
                      <AppWindow className="w-6 h-6 text-zinc-400" />
                    )}
                  </div>
                  <div className="min-w-0">
                    <h2 className="text-sm font-semibold text-white leading-snug line-clamp-2">
                      {focusedApp.displayName}
                    </h2>
                    <p className="text-xs text-zinc-400 truncate mt-0.5">
                      {focusedApp.publisher || "Sem fabricante"}
                    </p>
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-2 mt-4">
                  <button
                    onClick={() => onStartUninstall([focusedApp], false, true)}
                    className="py-2 rounded-xl text-xs font-semibold metallic-btn flex items-center justify-center gap-1.5 transition-all"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                    <span>Desinstalar</span>
                  </button>
                  <button
                    disabled={!focusedApp.quietPossible}
                    onClick={() => onStartUninstall([focusedApp], true, true)}
                    className="py-2 rounded-xl text-xs font-medium bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 text-zinc-200 flex items-center justify-center gap-1.5 transition-colors disabled:opacity-35 disabled:cursor-not-allowed"
                  >
                    <Zap className="w-3.5 h-3.5" />
                    <span>Silencioso</span>
                  </button>
                </div>
              </div>

              <div className="p-5 space-y-3.5 overflow-y-auto flex-1 text-xs">
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="p-2.5 rounded-xl bg-white/[0.025] border border-white/[0.05]">
                    <div className="text-[10px] font-mono text-zinc-500">TAMANHO</div>
                    <div className="font-mono text-zinc-200 mt-0.5 flex items-center gap-1">
                      <HardDrive className="w-3 h-3 text-zinc-500" />
                      {formatBytes(focusedApp.estimatedSizeBytes)}
                    </div>
                  </div>
                  <div className="p-2.5 rounded-xl bg-white/[0.025] border border-white/[0.05]">
                    <div className="text-[10px] font-mono text-zinc-500">TIPO</div>
                    <div className="font-mono text-zinc-200 mt-0.5 truncate">
                      {focusedApp.uninstallerKind}
                    </div>
                  </div>
                  <div className="p-2.5 rounded-xl bg-white/[0.025] border border-white/[0.05]">
                    <div className="text-[10px] font-mono text-zinc-500">VERSÃO</div>
                    <div className="font-mono text-zinc-200 mt-0.5 truncate">
                      {focusedApp.version || "—"}
                    </div>
                  </div>
                  <div className="p-2.5 rounded-xl bg-white/[0.025] border border-white/[0.05]">
                    <div className="text-[10px] font-mono text-zinc-500">INICIALIZAÇÃO</div>
                    <div className="font-mono text-zinc-200 mt-0.5 flex items-center gap-1">
                      <Power className="w-3 h-3 text-zinc-500" />
                      {focusedApp.startupCount} entrada(s)
                    </div>
                  </div>
                </div>

                {focusedApp.installLocation && (
                  <div>
                    <div className="text-[10px] font-mono uppercase text-zinc-500 mb-1">
                      Local de Instalação
                    </div>
                    <div className="p-2.5 rounded-xl bg-black/50 border border-white/[0.06] font-mono text-[11px] text-zinc-300 break-all">
                      {focusedApp.installLocation}
                    </div>
                  </div>
                )}

                {focusedApp.uninstallString && (
                  <div>
                    <div className="text-[10px] font-mono uppercase text-zinc-500 mb-1">
                      Comando de Desinstalação
                    </div>
                    <div className="p-2.5 rounded-xl bg-black/50 border border-white/[0.06] font-mono text-[10px] text-zinc-400 break-all">
                      {focusedApp.uninstallString}
                    </div>
                  </div>
                )}

                <button
                  onClick={() => handleOpenFolder(focusedApp.id)}
                  className="w-full py-2.5 rounded-xl bg-white/[0.04] hover:bg-white/[0.09] border border-white/[0.08] text-xs text-zinc-300 hover:text-white flex items-center justify-center gap-2 transition-colors"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  <span>Abrir Pasta no Explorer</span>
                </button>
              </div>
            </motion.aside>
          )}
        </AnimatePresence>
      </div>

      {/* Floating Bulk Action Dock */}
      <AnimatePresence>
        {selectedIds.size > 0 && (
          <motion.div
            initial={{ opacity: 0, y: 24, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 24, scale: 0.96 }}
            transition={{ type: "spring", stiffness: 420, damping: 32 }}
            className="absolute bottom-6 left-1/2 -translate-x-1/2 z-30 px-4 py-2.5 rounded-2xl bg-[#0C0C0F]/95 border border-white/20 shadow-[0_20px_60px_rgba(0,0,0,0.9)] backdrop-blur-xl flex items-center gap-4"
          >
            <div className="flex items-center gap-2">
              <span className="w-6 h-6 rounded-lg bg-white text-black font-mono text-xs font-bold flex items-center justify-center">
                {selectedIds.size}
              </span>
              <span className="text-xs font-medium text-zinc-200">selecionado(s)</span>
            </div>

            <div className="w-px h-5 bg-white/10" />

            <button
              onClick={() => setBulkSilent(!bulkSilent)}
              className={`px-2.5 py-1.5 rounded-lg text-[11px] font-medium flex items-center gap-1.5 border transition-colors ${
                bulkSilent
                  ? "bg-white/15 border-white/30 text-white"
                  : "bg-white/[0.03] border-white/10 text-zinc-400"
              }`}
            >
              <Zap className="w-3 h-3" />
              <span>Silencioso</span>
            </button>

            <button
              onClick={() => setBulkCleanJunk(!bulkCleanJunk)}
              className={`px-2.5 py-1.5 rounded-lg text-[11px] font-medium flex items-center gap-1.5 border transition-colors ${
                bulkCleanJunk
                  ? "bg-white/15 border-white/30 text-white"
                  : "bg-white/[0.03] border-white/10 text-zinc-400"
              }`}
            >
              <Sparkles className="w-3 h-3" />
              <span>Limpar Sobras</span>
            </button>

            <button
              onClick={() => setSelectedIds(new Set())}
              className="text-xs text-zinc-500 hover:text-zinc-200 px-1.5"
            >
              Limpar
            </button>

            <button
              onClick={() => onStartUninstall(selectedApps, bulkSilent, bulkCleanJunk)}
              className="px-4 py-2 rounded-xl text-xs font-semibold metallic-btn flex items-center gap-1.5 transition-all"
            >
              <Trash2 className="w-3.5 h-3.5" />
              <span>Desinstalar ({selectedIds.size})</span>
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
