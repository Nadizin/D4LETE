import React, { useEffect, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Database,
  FileText,
  Folder,
  Loader2,
  Sparkles,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import { api } from "../api";
import type {
  AppEntry,
  DeleteJunkResponse,
  JunkItem,
  ProgressEvent,
  UninstallBatchResponse,
} from "../types";

interface UninstallModalProps {
  apps: AppEntry[];
  initialSilent: boolean;
  initialCleanJunk: boolean;
  onClose: () => void;
  onCompleted: () => void;
}

type Stage = "confirm" | "uninstalling" | "scanning_junk" | "review_junk" | "cleaning_junk" | "done";

export const UninstallModal: React.FC<UninstallModalProps> = ({
  apps,
  initialSilent,
  initialCleanJunk,
  onClose,
  onCompleted,
}) => {
  const [stage, setStage] = useState<Stage>("confirm");
  const [silent, setSilent] = useState(initialSilent);
  const [scanLeftovers, setScanLeftovers] = useState(initialCleanJunk);
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [uninstallResult, setUninstallResult] = useState<UninstallBatchResponse | null>(null);
  const [junkItems, setJunkItems] = useState<JunkItem[]>([]);
  const [selectedJunk, setSelectedJunk] = useState<Set<string>>(new Set());
  const [cleanResult, setCleanResult] = useState<DeleteJunkResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    api.onProgress((ev) => setProgress(ev)).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleStart = async () => {
    setError(null);
    setStage("uninstalling");
    try {
      const ids = apps.map((a) => a.id);
      const res = await api.uninstallApps(ids, silent, false);
      setUninstallResult(res);

      if (scanLeftovers && res.succeededIds.length > 0) {
        setStage("scanning_junk");
        const junk = await api.scanJunk(res.succeededIds);
        setJunkItems(junk);
        const autoChecked = new Set(junk.filter((j) => j.recommended).map((j) => j.id));
        setSelectedJunk(autoChecked);
        if (junk.length > 0) {
          setStage("review_junk");
        } else {
          setStage("done");
        }
      } else {
        setStage("done");
      }
    } catch (e: unknown) {
      setError(String(e));
      setStage("done");
    }
  };

  const handleCleanJunk = async () => {
    const ids = Array.from(selectedJunk);
    if (ids.length === 0) {
      setStage("done");
      return;
    }
    setStage("cleaning_junk");
    try {
      const res = await api.deleteJunk(ids);
      setCleanResult(res);
    } catch (e: unknown) {
      setError(String(e));
    }
    setStage("done");
  };

  const toggleJunk = (id: string) => {
    setSelectedJunk((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const confidenceBadge = (conf: string) => {
    if (conf === "VeryGood")
      return "bg-emerald-500/15 text-emerald-300 border-emerald-500/30";
    if (conf === "Good")
      return "bg-white/10 text-zinc-200 border-white/20";
    if (conf === "Questionable")
      return "bg-amber-500/15 text-amber-300 border-amber-500/30";
    return "bg-red-500/15 text-red-300 border-red-500/30";
  };

  const kindIcon = (kind: JunkItem["kind"]) => {
    if (kind === "folder") return <Folder className="w-3.5 h-3.5 text-zinc-300" />;
    if (kind === "file") return <FileText className="w-3.5 h-3.5 text-zinc-400" />;
    if (kind === "registry") return <Database className="w-3.5 h-3.5 text-zinc-300" />;
    return <Sparkles className="w-3.5 h-3.5 text-zinc-400" />;
  };

  const canClose = stage === "confirm" || stage === "review_junk" || stage === "done";

  return (
    <AnimatePresence>
      <motion.div
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-md p-6"
      >
        <motion.div
          initial={{ scale: 0.94, opacity: 0, y: 12 }}
          animate={{ scale: 1, opacity: 1, y: 0 }}
          exit={{ scale: 0.95, opacity: 0 }}
          transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
          className="w-full max-w-2xl rounded-2xl bg-[#09090B] border border-white/[0.12] shadow-[0_32px_100px_rgba(0,0,0,0.9)] overflow-hidden flex flex-col max-h-[82vh]"
        >
          {/* Header */}
          <div className="px-6 py-4 border-b border-white/[0.07] flex items-center justify-between bg-white/[0.02]">
            <div className="flex items-center gap-3">
              <div className="w-8 h-8 rounded-lg bg-white/[0.06] border border-white/10 flex items-center justify-center">
                <Trash2 className="w-4 h-4 text-white" />
              </div>
              <div>
                <h3 className="text-sm font-semibold text-white tracking-wide">
                  {stage === "confirm" && "Confirmar Desinstalação"}
                  {stage === "uninstalling" && "Desinstalando Programas"}
                  {stage === "scanning_junk" && "Varrendo Sobras e Resíduos"}
                  {stage === "review_junk" && "Resíduos Encontrados (BCU Junk Scanner)"}
                  {stage === "cleaning_junk" && "Removendo Resíduos"}
                  {stage === "done" && "Operação Concluída"}
                </h3>
                <p className="text-[11px] font-mono text-zinc-500">
                  {apps.length} {apps.length === 1 ? "programa selecionado" : "programas selecionados"}
                </p>
              </div>
            </div>
            {canClose && (
              <button
                onClick={stage === "done" ? onCompleted : onClose}
                className="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/[0.08] transition-colors"
              >
                <X className="w-4 h-4" />
              </button>
            )}
          </div>

          {/* Body */}
          <div className="p-6 overflow-y-auto flex-1">
            {stage === "confirm" && (
              <div className="space-y-5">
                <div className="max-h-48 overflow-y-auto space-y-1.5 pr-1">
                  {apps.map((app) => (
                    <div
                      key={app.id}
                      className="flex items-center justify-between px-3 py-2 rounded-xl bg-white/[0.03] border border-white/[0.06]"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        {app.iconBase64 ? (
                          <img src={app.iconBase64} alt="" className="w-5 h-5 rounded" />
                        ) : (
                          <div className="w-5 h-5 rounded bg-white/10" />
                        )}
                        <div className="truncate">
                          <div className="text-xs font-medium text-white truncate">
                            {app.displayName}
                          </div>
                          <div className="text-[10px] text-zinc-500 truncate">
                            {app.publisher || app.uninstallerKind}
                          </div>
                        </div>
                      </div>
                      {app.quietPossible && (
                        <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-white/[0.07] text-zinc-300 shrink-0">
                          SILENCIOSO OK
                        </span>
                      )}
                    </div>
                  ))}
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <button
                    onClick={() => setSilent(!silent)}
                    className={`p-3.5 rounded-xl border text-left transition-all ${
                      silent
                        ? "bg-white/[0.09] border-white/30"
                        : "bg-white/[0.02] border-white/[0.07] hover:border-white/15"
                    }`}
                  >
                    <div className="flex items-center justify-between mb-1">
                      <Zap className={`w-4 h-4 ${silent ? "text-white" : "text-zinc-500"}`} />
                      <div
                        className={`w-4 h-4 rounded-full border flex items-center justify-center ${
                          silent ? "bg-white border-white text-black" : "border-zinc-600"
                        }`}
                      >
                        {silent && <Check className="w-3 h-3 stroke-[3]" />}
                      </div>
                    </div>
                    <div className="text-xs font-semibold text-white">Modo Silencioso</div>
                    <div className="text-[11px] text-zinc-400 mt-0.5">
                      Desinstala sem janelas interativas quando suportado.
                    </div>
                  </button>

                  <button
                    onClick={() => setScanLeftovers(!scanLeftovers)}
                    className={`p-3.5 rounded-xl border text-left transition-all ${
                      scanLeftovers
                        ? "bg-white/[0.09] border-white/30"
                        : "bg-white/[0.02] border-white/[0.07] hover:border-white/15"
                    }`}
                  >
                    <div className="flex items-center justify-between mb-1">
                      <Sparkles
                        className={`w-4 h-4 ${scanLeftovers ? "text-white" : "text-zinc-500"}`}
                      />
                      <div
                        className={`w-4 h-4 rounded-full border flex items-center justify-center ${
                          scanLeftovers ? "bg-white border-white text-black" : "border-zinc-600"
                        }`}
                      >
                        {scanLeftovers && <Check className="w-3 h-3 stroke-[3]" />}
                      </div>
                    </div>
                    <div className="text-xs font-semibold text-white">Limpar Sobras (BCU)</div>
                    <div className="text-[11px] text-zinc-400 mt-0.5">
                      Varre pastas, arquivos e chaves de registro residuais.
                    </div>
                  </button>
                </div>
              </div>
            )}

            {(stage === "uninstalling" || stage === "scanning_junk" || stage === "cleaning_junk") && (
              <div className="py-10 flex flex-col items-center justify-center text-center space-y-5">
                <div className="relative w-16 h-16 flex items-center justify-center">
                  <div className="absolute inset-0 rounded-full border border-white/15 animate-ping opacity-30" />
                  <div className="w-16 h-16 rounded-full border border-white/20 bg-white/[0.03] flex items-center justify-center">
                    <Loader2 className="w-7 h-7 text-white animate-spin" />
                  </div>
                </div>
                <div>
                  <div className="text-sm font-medium text-white">
                    {progress?.message ||
                      (stage === "uninstalling"
                        ? "Executando desinstalador..."
                        : stage === "scanning_junk"
                        ? "Analisando arquivos e chaves de registro residuais..."
                        : "Removendo resíduos selecionados...")}
                  </div>
                  <div className="text-[11px] font-mono text-zinc-500 mt-1">
                    {progress && progress.total > 0
                      ? `ETAPA ${progress.current} / ${progress.total}`
                      : "MOTOR BCU ATIVO"}
                  </div>
                </div>
                <div className="w-full max-w-md h-1 bg-white/[0.08] rounded-full overflow-hidden">
                  <motion.div
                    className="h-full bg-gradient-to-r from-zinc-400 via-white to-zinc-300"
                    initial={{ width: "15%" }}
                    animate={{
                      width:
                        progress && progress.total > 0
                          ? `${Math.min(100, Math.round((progress.current / progress.total) * 100))}%`
                          : "75%",
                    }}
                    transition={{ duration: 0.3 }}
                  />
                </div>
              </div>
            )}

            {stage === "review_junk" && (
              <div className="space-y-4">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-zinc-400">
                    Foram encontrados <strong className="text-white">{junkItems.length}</strong>{" "}
                    resíduos. Itens seguros já estão pré-selecionados.
                  </span>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => setSelectedJunk(new Set(junkItems.map((j) => j.id)))}
                      className="text-zinc-300 hover:text-white underline-offset-2 hover:underline"
                    >
                      Todos
                    </button>
                    <span className="text-zinc-600">•</span>
                    <button
                      onClick={() =>
                        setSelectedJunk(new Set(junkItems.filter((j) => j.recommended).map((j) => j.id)))
                      }
                      className="text-zinc-300 hover:text-white underline-offset-2 hover:underline"
                    >
                      Seguros
                    </button>
                    <span className="text-zinc-600">•</span>
                    <button
                      onClick={() => setSelectedJunk(new Set())}
                      className="text-zinc-300 hover:text-white underline-offset-2 hover:underline"
                    >
                      Nenhum
                    </button>
                  </div>
                </div>

                <div className="max-h-72 overflow-y-auto space-y-1.5 pr-1">
                  {junkItems.map((item) => {
                    const checked = selectedJunk.has(item.id);
                    return (
                      <div
                        key={item.id}
                        onClick={() => toggleJunk(item.id)}
                        className={`flex items-center gap-3 px-3 py-2.5 rounded-xl border cursor-pointer transition-all ${
                          checked
                            ? "bg-white/[0.07] border-white/25"
                            : "bg-white/[0.02] border-white/[0.05] hover:border-white/15"
                        }`}
                      >
                        <div
                          className={`w-4 h-4 rounded flex items-center justify-center border shrink-0 ${
                            checked ? "bg-white border-white text-black" : "border-zinc-600"
                          }`}
                        >
                          {checked && <Check className="w-3 h-3 stroke-[3]" />}
                        </div>
                        {kindIcon(item.kind)}
                        <div className="min-w-0 flex-1">
                          <div className="text-xs font-mono text-zinc-100 truncate">{item.name}</div>
                          <div className="text-[10px] text-zinc-500 truncate">
                            {item.category} • {item.appName}
                          </div>
                        </div>
                        <span
                          className={`text-[10px] font-mono px-2 py-0.5 rounded border shrink-0 ${confidenceBadge(
                            item.confidence
                          )}`}
                        >
                          {item.confidence === "VeryGood"
                            ? "SEGURA"
                            : item.confidence === "Good"
                            ? "BOA"
                            : item.confidence === "Questionable"
                            ? "REVISAR"
                            : item.confidence}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {stage === "done" && (
              <div className="py-4 space-y-4">
                <div className="flex items-center gap-3 p-4 rounded-xl bg-white/[0.04] border border-white/10">
                  {error ? (
                    <AlertTriangle className="w-6 h-6 text-amber-400 shrink-0" />
                  ) : (
                    <CheckCircle2 className="w-6 h-6 text-emerald-400 shrink-0" />
                  )}
                  <div>
                    <div className="text-sm font-semibold text-white">
                      {error ? "Concluído com avisos" : "Desinstalação finalizada com sucesso"}
                    </div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      {uninstallResult
                        ? `${uninstallResult.succeededIds.length} de ${uninstallResult.results.length} programa(s) processado(s).`
                        : ""}
                      {cleanResult ? ` ${cleanResult.deleted} resíduo(s) removido(s).` : ""}
                    </div>
                  </div>
                </div>

                {error && (
                  <div className="p-3 rounded-xl bg-red-500/10 border border-red-500/25 text-xs font-mono text-red-300">
                    {error}
                  </div>
                )}

                {uninstallResult && uninstallResult.results.some((r) => !r.success) && (
                  <div className="space-y-1.5">
                    <div className="text-[11px] font-mono uppercase tracking-wider text-zinc-500">
                      Falhas reportadas
                    </div>
                    {uninstallResult.results
                      .filter((r) => !r.success)
                      .map((r) => (
                        <div
                          key={r.id}
                          className="p-2.5 rounded-lg bg-red-500/10 border border-red-500/20 text-xs text-red-200"
                        >
                          <strong>{r.name}:</strong> {r.error}
                        </div>
                      ))}
                  </div>
                )}
              </div>
            )}
          </div>

          {/* Footer */}
          <div className="px-6 py-4 border-t border-white/[0.07] bg-black/40 flex items-center justify-end gap-2.5">
            {stage === "confirm" && (
              <>
                <button
                  onClick={onClose}
                  className="px-4 py-2 rounded-xl text-xs font-medium text-zinc-400 hover:text-white hover:bg-white/[0.06] transition-colors"
                >
                  Cancelar
                </button>
                <button
                  onClick={handleStart}
                  className="px-5 py-2 rounded-xl text-xs font-semibold metallic-btn transition-all flex items-center gap-2"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                  <span>Iniciar Desinstalação</span>
                </button>
              </>
            )}

            {stage === "review_junk" && (
              <>
                <button
                  onClick={() => setStage("done")}
                  className="px-4 py-2 rounded-xl text-xs font-medium text-zinc-400 hover:text-white hover:bg-white/[0.06] transition-colors"
                >
                  Pular Limpeza
                </button>
                <button
                  onClick={handleCleanJunk}
                  className="px-5 py-2 rounded-xl text-xs font-semibold metallic-btn transition-all flex items-center gap-2"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  <span>Limpar ({selectedJunk.size}) Resíduos</span>
                </button>
              </>
            )}

            {stage === "done" && (
              <button
                onClick={onCompleted}
                className="px-5 py-2 rounded-xl text-xs font-semibold metallic-btn transition-all"
              >
                Concluir e Atualizar Lista
              </button>
            )}
          </div>
        </motion.div>
      </motion.div>
    </AnimatePresence>
  );
};
