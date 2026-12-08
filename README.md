# D4LETE

Desinstalador nativo e utilitário de limpeza para Windows (64-bit `x64`), com interface minimalista em **Obsidian Black & Silver**, construído em **Rust (`eframe`/`egui`)** + motor auxiliar **.NET 8 (`BcuBridge`)**.

## Recursos principais

- **Desinstalador Completo**:
  - Lista aplicativos tradicionais, Microsoft Store e jogos (Steam / Epic / Xbox), além de entradas órfãs.
  - Desinstalação em fila com **ordenação inteligente**, **modo silencioso** (quando suportado), fallback automático para modo normal, encerramento automático de processos ativos e backup opcional do Registro (`.reg`).
  - **Limpeza em 2 etapas** após desinstalar: primeiro **Arquivos e Pastas**, depois **Chaves e Valores do Registro**, com seletor de nível (**Leve**, **Moderado**, **Agressivo**).
- **Gerenciador de Inicialização**:
  - Paridade com o Gerenciador de Tarefas do Windows por padrão (com opção de exibir Tarefas Agendadas e Serviços), ativação/desativação por checkbox, execução, encerramento de processo e remoção.
- **Limpar Windows**:
  - Varredura e limpeza de `%TEMP%`, `Windows\Temp`, caches de miniaturas/ícones, DirectX/NVIDIA/AMD shader caches, relatórios de erro (WER), dumps, logs, Windows Update Download, Delivery Optimization, Prefetch, Lixeira e `ipconfig /flushdns`.
- **Limpar Navegadores**:
  - Suporte a Chrome, Edge, Brave, Opera, Opera GX, Vivaldi e Firefox (Cache/GPU, Logs/Crash, Cookies, Histórico, Sessões e Preenchimento Automático), com detecção de navegador aberto.
- **Modo de Caça (Mirinha)**:
  - Mirinha flutuante sobre a tela com detecção de janelas, ícones da Área de Trabalho, atalhos `.lnk`, processos e busca manual por caminho.

## Downloads (Windows 64-bit `x64`)

Acesse a aba **[Releases](../../releases)** para baixar:

- **`D4LETE-v2.0.0-win-x64-Setup.exe`** — Instalador completo para Windows (Menu Iniciar, opção de atalho na Área de Trabalho e desinstalador no Painel de Controle).
- **`D4LETE-v2.0.0-win-x64-Portable.zip`** — Versão portátil (extraia e execute `D4LETE.exe`, sem instalação).

> Ambos os pacotes já incluem as dependências necessárias (self-contained `win-x64`).

## Compilando do código-fonte

Pré-requisitos:
- Rust (`x86_64-pc-windows-gnu` ou MSVC)
- .NET 8 SDK
- [Bulk-Crap-Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) clonado em `./Bulk-Crap-Uninstaller` (referenciado por `D4LETE/BcuBridge/BcuBridge.csproj`)
- Inno Setup 6 (opcional, para gerar o Setup `.exe` a partir de `D4LETE/installer/D4LETE.iss`)

```powershell
# 1. Publicar BcuBridge (x64 self-contained)
dotnet publish D4LETE\BcuBridge\BcuBridge.csproj -c Release -r win-x64 --self-contained true -o D4LETE\Release\BcuBridge

# 2. Compilar D4LETE (Rust)
cd D4LETE-Native
cargo build --release
copy target\release\d4lete.exe ..\D4LETE\Release\D4LETE.exe
```

## Licença e Créditos

- O motor auxiliar `BcuBridge` utiliza bibliotecas do projeto open-source [Bulk-Crap-Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) (Apache-2.0 / GPL-3.0).
