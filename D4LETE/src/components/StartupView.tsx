import React, { useMemo, useState } from "react";
import { motion } from "framer-motion";
import {
  Clock,
  Cpu,
  Database,
  Folder,
  FolderOpen,
  Globe,
  Loader2,
  Power,
  RefreshCw,
  Search,
  Trash2,
} from "lucide-react";
import { api } from "../api";
import type { StartupEntry } from "../types";

interface StartupViewProps {
  items: StartupEntry[];
  loading: boolean;
  onRefresh: () => void;
  onUpdateItem: (id: string, disabled: boolean) => void;
  onRemoveItem: (id: string) => void;
  onNotify: (msg: string, tone?: "info" | "error") => void;
}

type KindFilter = "all" | "registry" | "task" | "service" | "folder";

export const StartupView: React.FC<StartupViewProps> = ({
  items,
  loading,
  onRefresh,
  onUpdateItem,
  onRemoveItem,
  onNotify,
}) => {
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<KindFilter>("all");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return items.filter((item) => {
      if (filter !== "all" && item.kind !== filter) return false;
      if (!q) return true;
      return (
        item.programName.toLowerCase().includes(q) ||
        item.company.toLowerCase().includes(q) ||
        item.command.toLowerCase().includes(q) ||
        item.parentShortName.toLowerCase().includes(q)
      );
    });
  }, [items, search, filter]);

  const activeCount = useMemo(() => items.filter((i) => !i.disabled).length, [items]);

  const handleToggle = async (item: StartupEntry) => {
    setBusyId(item.id);
    try {
      const res = await api.toggleStartup(item.id, !item.disabled);
      onUpdateItem(item.id, res.disabled);
      onNotify(
        res.disabled
          ? `"${item.programName}" desativado na inicialização.`
          : `"${item.programName}" ativado na inicialização.`
      );
    } catch (e: unknown) {
      onNotify(`Erro ao alterar entrada: ${String(e)}`, "error");
    } finally {
      setBusyId(null);
    }
  };

  const handleDelete = async (item: StartupEntry) => {
    setBusyId(item.id);
    try {
      await api.deleteStartup(item.id);
      onRemoveItem(item.id);
      setConfirmDeleteId(null);
      onNotify(`Entrada "${item.programName}" removida permanentemente.`);
    } catch (e: unknown) {
      onNotify(`Erro ao remover entrada: ${String(e)}`, "error");
    } finally {
      setBusyId(null);
    }
  };

  const handleOpenLocation = async (item: StartupEntry) => {
    try {
      await api.openStartupLocation(item.id);
    } catch (e: unknown) {
      onNotify(`Não foi possível abrir local: ${String(e)}`, "error");
    }
  };

  const kindLabel = (kind: StartupEntry["kind"]) => {
    switch (kind) {
      case "registry":
        return { label: "Registro", icon: Database };
      case "task":
        return { label: "Tarefa", icon: Clock };
      case "service":
        return { label: "Serviço", icon: Cpu };
      case "folder":
        return { label: "Pasta", icon: Folder };
      case "browser":
        return { label: "Browser", icon: Globe };
      default:
        return { label: "Sistema", icon: Power };
    }
  };

  const filters: { id: KindFilter; label: string }[] = [
    { id: "all", label: "Todas" },
    { id: "registry", label: "Registro" },
    { id: "task", label: "Tarefas" },
    { id: "service", label: "Serviços" },
    { id: "folder", label: "Pasta Inicializar" },
  ];

  return (
    <div className="flex-1 flex flex-col min-h-0 p-6 gap-5">
      {/* Header & Telemetry */}
      <div className="flex items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight chrome-text">
            Gerenciador de Inicialização
          </h1>
          <p className="text-xs text-zinc-500 mt-0.5">
            Controle o que inicia com o Windows — desative ou remova entradas com segurança.
          </p>
        </div>

        <div className="flex items-center gap-3">
          <div className="px-3.5 py-2 rounded-xl bg-white/[0.03] border border-white/[0.07] flex items-center gap-3">
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                Ativas
              </div>
              <div className="text-sm font-mono font-semibold text-white">{activeCount}</div>
            </div>
            <div className="w-px h-6 bg-white/10" />
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                Total
              </div>
              <div className="text-sm font-mono font-semibold text-zinc-400">{items.length}</div>
            </div>
          </div>

          <button
            onClick={onRefresh}
            disabled={loading}
            className="h-10 px-3.5 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] border border-white/10 text-xs font-medium text-zinc-200 flex items-center gap-2 transition-colors disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Atualizar</span>
          </button>
        </div>
      </div>

      {/* Filters & Search */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1 p-1 rounded-xl bg-white/[0.03] border border-white/[0.07]">
          {filters.map((f) => (
            <button
              key={f.id}
              onClick={() => setFilter(f.id)}
              className={`relative px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                filter === f.id ? "text-black" : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {filter === f.id && (
                <motion.div
                  layoutId="startup-filter-pill"
                  transition={{ type: "spring", stiffness: 450, damping: 34 }}
                  className="absolute inset-0 rounded-lg bg-white shadow-[0_0_16px_rgba(255,255,255,0.2)]"
                />
              )}
              <span className="relative z-10">{f.label}</span>
            </button>
          ))}
        </div>

        <div className="relative w-72">
          <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filtrar entradas, caminhos..."
            className="w-full h-9 pl-9 pr-3 rounded-xl bg-white/[0.04] border border-white/[0.08] focus:border-white/25 focus:outline-none text-xs text-white placeholder:text-zinc-600 transition-colors"
          />
        </div>
      </div>

      {/* List */}
      <div className="flex-1 min-h-0 rounded-2xl glass-panel overflow-hidden flex flex-col">
        {loading && items.length === 0 ? (
          <div className="flex-1 flex flex-col items-center justify-center gap-3 text-zinc-400">
            <Loader2 className="w-6 h-6 animate-spin text-white" />
            <span className="text-xs font-mono">Lendo entradas de inicialização...</span>
          </div>
        ) : filtered.length === 0 ? (
          <div className="flex-1 flex flex-col items-center justify-center text-zinc-500 text-xs">
            Nenhuma entrada encontrada.
          </div>
        ) : (
          <div className="flex-1 overflow-y-auto divide-y divide-white/[0.05]">
            {filtered.map((item) => {
              const meta = kindLabel(item.kind);
              const Icon = meta.icon;
              const isBusy = busyId === item.id;
              const confirming = confirmDeleteId === item.id;

              return (
                <div
                  key={item.id}
                  className={`px-4 py-3 flex items-center gap-4 hover:bg-white/[0.03] transition-colors ${
                    item.disabled ? "opacity-55" : ""
                  }`}
                >
                  {/* Icon */}
                  <div className="w-9 h-9 rounded-xl bg-white/[0.05] border border-white/[0.08] flex items-center justify-center shrink-0 overflow-hidden">
                    {item.iconBase64 ? (
                      <img src={item.iconBase64} alt="" className="w-5 h-5" />
                    ) : (
                      <Icon className="w-4 h-4 text-zinc-400" />
                    )}
                  </div>

                  {/* Info */}
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-semibold text-white truncate">
                        {item.programName}
                      </span>
                      <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-zinc-400 border border-white/[0.07] shrink-0">
                        {meta.label}
                      </span>
                      {item.company && (
                        <span className="text-[11px] text-zinc-500 truncate">• {item.company}</span>
                      )}
                    </div>
                    <div className="text-[11px] font-mono text-zinc-500 truncate mt-0.5">
                      {item.command || item.fullLongName}
                    </div>
                  </div>

                  {/* Actions */}
                  <div className="flex items-center gap-2 shrink-0">
                    {/* Toggle Switch */}
                    <button
                      disabled={isBusy}
                      onClick={() => handleToggle(item)}
                      title={item.disabled ? "Ativar na inicialização" : "Desativar na inicialização"}
                      className={`w-10 h-5 rounded-full p-0.5 transition-colors relative ${
                        !item.disabled ? "bg-white" : "bg-white/15"
                      }`}
                    >
                      <motion.div
                        layout
                        transition={{ type: "spring", stiffness: 500, damping: 32 }}
                        className={`w-4 h-4 rounded-full ${
                          !item.disabled ? "bg-black ml-auto" : "bg-zinc-400"
                        }`}
                      />
                    </button>

                    <button
                      onClick={() => handleOpenLocation(item)}
                      title="Abrir local (Regedit / Explorer / Tarefas)"
                      className="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/[0.08] transition-colors"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                    </button>

                    {confirming ? (
                      <div className="flex items-center gap-1">
                        <button
                          disabled={isBusy}
                          onClick={() => handleDelete(item)}
                          className="px-2.5 py-1 rounded-lg bg-red-500/20 border border-red-500/40 text-[11px] font-medium text-red-300 hover:bg-red-500/30 transition-colors"
                        >
                          Remover
                        </button>
                        <button
                          onClick={() => setConfirmDeleteId(null)}
                          className="px-2 py-1 rounded-lg bg-white/[0.06] text-[11px] text-zinc-400 hover:text-white"
                        >
                          Não
                        </button>
                      </div>
                    ) : (
                      <button
                        disabled={isBusy}
                        onClick={() => setConfirmDeleteId(item.id)}
                        title="Remover entrada permanentemente"
                        className="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-500 hover:text-red-400 hover:bg-red-500/10 transition-colors"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
