import React from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Crosshair, Minus, ShieldCheck, Square, X } from "lucide-react";

interface TitleBarProps {
  isElevated: boolean;
  onLaunchHunter: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({ isElevated, onLaunchHunter }) => {
  const win = getCurrentWindow();

  return (
    <header
      data-tauri-drag-region
      className="h-12 px-4 flex items-center justify-between border-b border-white/[0.07] bg-black/40 backdrop-blur-md shrink-0 select-none"
    >
      {/* Left Brand */}
      <div data-tauri-drag-region className="flex items-center gap-3">
        <div className="w-7 h-7 rounded-lg bg-gradient-to-b from-white/15 to-white/[0.03] border border-white/15 flex items-center justify-center shadow-[0_0_16px_rgba(255,255,255,0.08)]">
          <span className="font-mono text-[11px] font-bold tracking-tighter text-white">D4</span>
        </div>
        <div data-tauri-drag-region className="flex items-baseline gap-2">
          <span className="font-mono text-sm font-semibold tracking-[0.22em] chrome-text">
            D4LETE
          </span>
          <span className="text-[10px] font-mono uppercase tracking-[0.18em] text-zinc-500">
            BCU Engine
          </span>
        </div>

        {isElevated && (
          <div className="ml-1 flex items-center gap-1 px-2 py-0.5 rounded-full bg-white/[0.06] border border-white/10 text-[10px] font-mono text-zinc-300">
            <ShieldCheck className="w-3 h-3 text-emerald-400" />
            <span>ADMIN</span>
          </div>
        )}
      </div>

      {/* Right Actions + Window Controls */}
      <div className="flex items-center gap-2">
        <button
          onClick={onLaunchHunter}
          title="Ativar Modo de Caça (Estilo Revo)"
          className="group flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.12] border border-white/10 hover:border-white/25 text-xs font-medium text-zinc-200 hover:text-white transition-all duration-200"
        >
          <Crosshair className="w-3.5 h-3.5 text-zinc-300 group-hover:text-white group-hover:rotate-90 transition-transform duration-300" />
          <span>Modo de Caça</span>
        </button>

        <div className="w-px h-4 bg-white/10 mx-1" />

        <button
          onClick={() => win.minimize()}
          className="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/[0.08] transition-colors"
          title="Minimizar"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => win.toggleMaximize()}
          className="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/[0.08] transition-colors"
          title="Maximizar"
        >
          <Square className="w-3 h-3" />
        </button>
        <button
          onClick={() => win.close()}
          className="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-400 hover:text-red-400 hover:bg-red-500/10 transition-colors"
          title="Fechar"
        >
          <X className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
};
