import React from "react";
import { motion } from "framer-motion";
import { Crosshair, FolderOpen, Power, Skull, Trash2 } from "lucide-react";

interface HunterViewProps {
  onLaunchHunter: () => void;
}

export const HunterView: React.FC<HunterViewProps> = ({ onLaunchHunter }) => {
  return (
    <div className="flex-1 flex flex-col items-center justify-center p-8 text-center relative overflow-hidden">
      {/* Subtle radial glow */}
      <div className="pointer-events-none absolute w-[460px] h-[460px] rounded-full bg-white/[0.03] blur-3xl" />

      <motion.div
        initial={{ opacity: 0, y: 16 }}
        animate={{ opacity: 1, y: 0 }}
        className="relative z-10 max-w-lg flex flex-col items-center"
      >
        {/* Animated Reticle */}
        <div className="relative w-28 h-28 flex items-center justify-center mb-6">
          <div className="absolute inset-0 rounded-full border border-dashed border-white/20 animate-radar" />
          <div className="absolute inset-3 rounded-full border border-white/10" />
          <div className="w-16 h-16 rounded-2xl bg-gradient-to-b from-white/15 to-white/[0.03] border border-white/20 flex items-center justify-center shadow-[0_0_40px_rgba(255,255,255,0.1)]">
            <Crosshair className="w-8 h-8 text-white" />
          </div>
        </div>

        <span className="text-[10px] font-mono uppercase tracking-[0.28em] text-zinc-500 mb-2">
          ENGINE NATIVA RUST • WIN32
        </span>
        <h1 className="text-3xl font-semibold tracking-tight chrome-text">Modo de Caça</h1>
        <p className="text-sm text-zinc-400 mt-3 leading-relaxed">
          Inspirado no Revo Uninstaller: minimize o D4LETE para uma mira flutuante translúcida,
          aponte para qualquer janela aberta no Windows e identifique instantaneamente o programa
          para desinstalar, encerrar ou remover da inicialização.
        </p>

        <button
          onClick={onLaunchHunter}
          className="mt-7 px-7 py-3.5 rounded-2xl text-sm font-semibold metallic-btn flex items-center gap-2.5 transition-all active:scale-95"
        >
          <Crosshair className="w-4 h-4" />
          <span>Ativar Mira Flutuante</span>
        </button>

        <div className="grid grid-cols-2 gap-3 mt-9 w-full text-left">
          {[
            { icon: Trash2, title: "Desinstalar Alvo", desc: "Cruza o executável com o motor BCU" },
            { icon: Skull, title: "Encerrar Processo", desc: "Finalização imediata via Win32" },
            { icon: Power, title: "Limpar Inicialização", desc: "Detecta entradas vinculadas" },
            { icon: FolderOpen, title: "Abrir Local", desc: "Destaca o .exe no Explorer" },
          ].map((feat) => (
            <div
              key={feat.title}
              className="p-3.5 rounded-xl bg-white/[0.025] border border-white/[0.06] flex items-start gap-3"
            >
              <feat.icon className="w-4 h-4 text-zinc-300 mt-0.5 shrink-0" />
              <div>
                <div className="text-xs font-medium text-zinc-200">{feat.title}</div>
                <div className="text-[11px] text-zinc-500 mt-0.5">{feat.desc}</div>
              </div>
            </div>
          ))}
        </div>
      </motion.div>
    </div>
  );
};
