import React, { useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import {
  ArrowLeft,
  Crosshair,
  FolderOpen,
  Lock,
  Power,
  Radar,
  Skull,
  Trash2,
  Unlock,
  X,
  Zap,
} from "lucide-react";
import { api } from "../api";
import type { HunterMatch, HunterTargetInfo } from "../types";

export const HunterOverlay: React.FC = () => {
  const [tracking, setTracking] = useState(true);
  const [target, setTarget] = useState<HunterTargetInfo | null>(null);
  const [match, setMatch] = useState<HunterMatch | null>(null);
  const [matching, setMatching] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const lastExeRef = useRef<string>("");

  // Poll cursor target in real time while tracking
  useEffect(() => {
    if (!tracking) return;
    let cancelled = false;

    const timer = setInterval(async () => {
      try {
        const info = await api.hunterInspectCursor();
        if (!cancelled && info) {
          setTarget(info);
        }
      } catch {
        // ignore transient errors
      }
    }, 110);

    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [tracking]);

  // Match targeted process with BCU when locked
  useEffect(() => {
    if (tracking || !target) return;
    if (lastExeRef.current === target.exePath && match) return;
    lastExeRef.current = target.exePath;

    setMatching(true);
    api
      .matchProcess(target.exePath, target.processName)
      .then((res) => setMatch(res))
      .catch(() => setMatch(null))
      .finally(() => setMatching(false));
  }, [tracking, target]);

  // Spacebar locks/unlocks target quickly
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code === "Space") {
        e.preventDefault();
        setTracking((t) => !t);
      } else if (e.code === "Escape") {
        api.hunterExit();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const handleKill = async () => {
    if (!target) return;
    try {
      await api.hunterKillProcess(target.pid);
      setStatusMsg(`Processo ${target.processName} (PID ${target.pid}) encerrado.`);
    } catch (e: unknown) {
      setStatusMsg(String(e));
    }
  };

  const handleOpenExplorer = async () => {
    if (!target?.exePath) return;
    try {
      await api.hunterOpenInExplorer(target.exePath);
    } catch (e: unknown) {
      setStatusMsg(String(e));
    }
  };

  const handleUninstallTarget = async (silent: boolean) => {
    if (!match?.app) return;
    await api.hunterSendActionToMain({
      type: "uninstall",
      appId: match.app.id,
      silent,
    });
  };

  const handleRemoveStartup = async (id: string) => {
    try {
      await api.deleteStartup(id);
      setStatusMsg("Entrada removida da inicialização!");
      setMatch((prev) =>
        prev
          ? { ...prev, startupEntries: prev.startupEntries.filter((s) => s.id !== id) }
          : prev
      );
    } catch (e: unknown) {
      setStatusMsg(String(e));
    }
  };

  return (
    <div className="w-full h-full p-2 bg-transparent">
      <div className="w-full h-full rounded-2xl bg-[#060608]/95 border border-white/20 shadow-[0_20px_60px_rgba(0,0,0,0.95)] backdrop-blur-2xl flex flex-col overflow-hidden text-white">
        {/* Draggable HUD Header */}
        <div
          data-tauri-drag-region
          className="px-3.5 py-2.5 border-b border-white/[0.08] flex items-center justify-between bg-white/[0.03] cursor-move"
        >
          <div data-tauri-drag-region className="flex items-center gap-2">
            <div className="relative w-5 h-5 flex items-center justify-center">
              <Crosshair
                className={`w-4 h-4 ${tracking ? "text-white animate-pulse" : "text-emerald-400"}`}
              />
            </div>
            <span className="font-mono text-[11px] font-semibold tracking-[0.18em] chrome-text">
              MODO DE CAÇA
            </span>
          </div>

          <div className="flex items-center gap-1">
            <button
              onClick={() => api.hunterExit()}
              title="Voltar ao D4LETE"
              className="w-6 h-6 rounded-md flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/10 transition-colors"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={() => api.hunterExit()}
              title="Fechar (ESC)"
              className="w-6 h-6 rounded-md flex items-center justify-center text-zinc-400 hover:text-red-400 hover:bg-red-500/10 transition-colors"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Reticle & Lock Control */}
        <div className="p-3.5 flex flex-col gap-3 flex-1 overflow-y-auto">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span
                className={`w-2 h-2 rounded-full ${
                  tracking ? "bg-white animate-ping" : "bg-emerald-400"
                }`}
              />
              <span className="text-[11px] font-mono text-zinc-300">
                {tracking ? "PASSE O MOUSE SOBRE UMA JANELA" : "ALVO TRAVADO"}
              </span>
            </div>

            <button
              onClick={() => setTracking(!tracking)}
              className={`px-2.5 py-1 rounded-lg text-[10px] font-mono font-semibold flex items-center gap-1 transition-all ${
                tracking
                  ? "metallic-btn"
                  : "bg-white/10 border border-white/20 text-white hover:bg-white/15"
              }`}
            >
              {tracking ? (
                <>
                  <Lock className="w-3 h-3" />
                  <span>TRAVAR (ESPAÇO)</span>
                </>
              ) : (
                <>
                  <Unlock className="w-3 h-3" />
                  <span>RASTREAR</span>
                </>
              )}
            </button>
          </div>

          {/* Target Telemetry Card */}
          <motion.div
            layout
            className="p-3 rounded-xl bg-black/60 border border-white/[0.09] space-y-1.5"
          >
            {target ? (
              <>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-semibold text-white truncate">
                    {target.processName}
                  </span>
                  <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.08] text-zinc-300 shrink-0">
                    PID {target.pid}
                  </span>
                </div>
                <div className="text-[11px] text-zinc-400 truncate">
                  {target.windowTitle || "(Sem título)"}
                </div>
                <div className="text-[10px] font-mono text-zinc-500 break-all line-clamp-2">
                  {target.exePath || "Caminho protegido pelo sistema"}
                </div>
              </>
            ) : (
              <div className="py-4 flex flex-col items-center justify-center text-zinc-500 gap-1.5">
                <Radar className="w-5 h-5 animate-spin opacity-60" />
                <span className="text-[11px] font-mono">Aguardando alvo...</span>
              </div>
            )}
          </motion.div>

          {/* Matched BCU App & Actions (when locked) */}
          {!tracking && target && (
            <div className="space-y-2">
              {matching ? (
                <div className="text-[11px] font-mono text-zinc-400 text-center py-2">
                  Consultando motor BCU...
                </div>
              ) : match?.app ? (
                <div className="p-2.5 rounded-xl bg-white/[0.06] border border-white/15 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-mono text-emerald-400">
                      PROGRAMA IDENTIFICADO
                    </span>
                  </div>
                  <div className="text-xs font-semibold text-white truncate">
                    {match.app.displayName}
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      onClick={() => handleUninstallTarget(false)}
                      className="py-1.5 rounded-lg text-[11px] font-semibold metallic-btn flex items-center justify-center gap-1"
                    >
                      <Trash2 className="w-3 h-3" />
                      <span>Desinstalar</span>
                    </button>
                    <button
                      disabled={!match.app.quietPossible}
                      onClick={() => handleUninstallTarget(true)}
                      className="py-1.5 rounded-lg text-[11px] font-medium bg-white/10 hover:bg-white/15 text-white flex items-center justify-center gap-1 disabled:opacity-35"
                    >
                      <Zap className="w-3 h-3" />
                      <span>Silencioso</span>
                    </button>
                  </div>
                </div>
              ) : (
                <div className="p-2 rounded-lg bg-white/[0.03] border border-white/[0.06] text-[10px] text-zinc-400 text-center">
                  Nenhum desinstalador registrado vinculado diretamente a este executável.
                </div>
              )}

              {/* Direct Process Actions */}
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  onClick={handleKill}
                  className="py-2 rounded-xl bg-red-500/15 hover:bg-red-500/25 border border-red-500/30 text-[11px] font-medium text-red-200 flex items-center justify-center gap-1.5 transition-colors"
                >
                  <Skull className="w-3.5 h-3.5" />
                  <span>Encerrar Processo</span>
                </button>
                <button
                  disabled={!target.exePath}
                  onClick={handleOpenExplorer}
                  className="py-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 text-[11px] font-medium text-zinc-200 flex items-center justify-center gap-1.5 transition-colors disabled:opacity-40"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  <span>Abrir Pasta</span>
                </button>
              </div>

              {/* Matched Startup Entries */}
              {match && match.startupEntries.length > 0 && (
                <div className="space-y-1">
                  {match.startupEntries.map((st) => (
                    <button
                      key={st.id}
                      onClick={() => handleRemoveStartup(st.id)}
                      className="w-full py-1.5 px-2.5 rounded-lg bg-amber-500/10 hover:bg-amber-500/20 border border-amber-500/25 text-[11px] text-amber-200 flex items-center justify-between transition-colors"
                    >
                      <span className="flex items-center gap-1.5 truncate">
                        <Power className="w-3 h-3 shrink-0" />
                        <span className="truncate">Remover da Inicialização: {st.programName}</span>
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {statusMsg && (
            <div className="p-2 rounded-lg bg-white/[0.06] border border-white/10 text-[10px] font-mono text-zinc-200">
              {statusMsg}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
export default HunterOverlay;
