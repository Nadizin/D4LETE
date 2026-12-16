# D4LETE

Desinstalador nativo e utilitário de limpeza para Windows (64-bit `x64`), com interface minimalista em **Obsidian Black & Silver**, construído em **Rust (`eframe`/`egui`)** + motor auxiliar **.NET 8 (`BcuBridge`)**.

## Correções da v2.1.3

- **Espera real pelo desinstalador**: o motor agora monitora toda a árvore de processos do desinstalador (capturando instaladores multi-processo como NSIS, Inno Setup, Electron e MSI) e exibe a tela **Aguardando Desinstalação** antes de varrer as sobras, evitando erros com chaves ou arquivos que o próprio programa ainda ia apagar.
- **Exclusão idempotente no Registro e arquivos**: chaves, valores e arquivos já removidos pelo desinstalador durante o processo não geram mais falha nem ficam listados na varredura, e eventuais erros reais no Registro exibem o motivo detalhado.
- **Lista de programas com paridade ao Revo Uninstaller / Windows**: oculta entradas internas sem `DisplayName` (como subcomponentes internos da Adobe e chaves ocultas do sistema), pacotes `NonRemovable` do Windows, extensões MSIX esparsas e pacotes de idioma, mantendo a opção **Sistema** para usuários avançados que desejem ver tudo.

## Correções da v2.1.2

- Pastas de jogos em outros discos ou com arquivos em uso agora mostram o **erro real** e oferecem **Excluir permanentemente**.
- Quando o caminho contém `\steamapps\`, aparece o botão **Fechar Steam e tentar**, que encerra a Steam e repete a remoção.
- Itens que já não existem mais no disco são removidos da lista em vez de ficarem presos como "falha".
- A exclusão permanente limpa atributos **somente-leitura** antes de apagar.

## Correções da v2.1.1

- O D4LETE agora **solicita elevação ao abrir**, para conseguir apagar chaves em `HKEY_LOCAL_MACHINE`.
- A etapa do Registro mostra um aviso e um botão **Reiniciar como Administrador** quando o app não está elevado.
- O botão de concluir sem itens selecionados agora diz **Finalizar sem apagar**, deixando claro que nada será removido.

## Novidades da v2.1.0

- **Remoção reformulada em 2 etapas**: primeiro as sobras de **arquivos e pastas**, depois as sobras do **Registro**, como no Revo Uninstaller.
- **Tabela de arquivos** com caminho, tamanho, data de modificação e nível de confiança.
- **Árvore do Registro** expansível, com checkbox tri-state por chave, caminho completo e contagem de chaves/valores.
- **Modos Seguro, Moderado e Avançado** agora controlam de verdade o que é exibido e pré-selecionado, com aviso de itens ocultos e opção de aprofundar.
- **Padrão configurável** em Configurações e proteção contra exclusões duplicadas de filhos ao apagar uma pasta ou chave pai.
- Itens que falham ao ser removidos permanecem na lista para nova tentativa.

## Recursos principais

- **Desinstalador Completo**:
  - Lista aplicativos tradicionais, Microsoft Store e jogos (Steam / Epic / Xbox), além de entradas órfãs.
  - Desinstalação em fila com **ordenação inteligente**, **modo silencioso** (quando suportado), fallback automático para modo normal, encerramento automático de processos ativos e backup opcional do Registro (`.reg`).
- **Limpeza em 2 etapas (estilo Revo Uninstaller)**:
  - Primeiro uma **tabela de arquivos e pastas** com caminho, tamanho, data e confiança.
  - Depois uma **árvore do Registro** com chaves e valores, caminho completo e contagem de chaves/valores.
  - Seletor de profundidade **Seguro**, **Moderado** e **Avançado**: o modo filtra o que aparece e já vem marcado, mostrando quantos itens ficaram ocultos.
  - Exclusão em lote com envio para a Lixeira, backup `.reg` opcional e remoção automática de itens filhos já cobertos por uma pasta ou chave pai.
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

- **`D4LETE-v2.1.3-win-x64-Setup.exe`** — Instalador completo para Windows (Menu Iniciar, opção de atalho na Área de Trabalho e desinstalador no Painel de Controle).
- **`D4LETE-v2.1.3-win-x64-Portable.zip`** — Versão portátil (extraia e execute `D4LETE.exe`, sem instalação).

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
