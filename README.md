<a id="readme-top"></a>

[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![Rust][rust-shield]][rust-url]
[![.NET 8][dotnet-shield]][dotnet-url]

<br />
<div align="center">
  <a href="https://github.com/Nadizin/D4LETE">
    <img src="D4LETE/src-tauri/icons/128x128.png" alt="Logo D4LETE" width="80" height="80">
  </a>

  <h3 align="center">D4LETE</h3>

  <p align="center">
    Desinstalador nativo e utilitário de limpeza para Windows 64-bit em Rust + .NET 8.
    <br />
    <a href="https://github.com/Nadizin/D4LETE/releases"><strong>Baixar v3.0.0 »</strong></a>
    <br />
    <br />
    <a href="https://github.com/Nadizin/D4LETE/issues/new?labels=bug">Reportar Bug</a>
    &middot;
    <a href="https://github.com/Nadizin/D4LETE/issues/new?labels=enhancement">Sugerir Melhoria</a>
  </p>
</div>

<details>
  <summary>Índice</summary>
  <ol>
    <li>
      <a href="#sobre-o-projeto">Sobre o Projeto</a>
      <ul>
        <li><a href="#feito-com">Feito Com</a></li>
      </ul>
    </li>
    <li>
      <a href="#comecando">Começando</a>
      <ul>
        <li><a href="#pre-requisitos">Pré-requisitos</a></li>
        <li><a href="#instalacao">Instalação</a></li>
      </ul>
    </li>
    <li><a href="#uso">Uso</a></li>
    <li><a href="#estrutura-do-projeto">Estrutura do Projeto</a></li>
    <li><a href="#licenca">Licença</a></li>
    <li><a href="#contato">Contato</a></li>
  </ol>
</details>

## Sobre o Projeto

[![D4LETE Screenshot][product-screenshot]](https://github.com/Nadizin/D4LETE)

O **D4LETE** é um desinstalador e utilitário de limpeza para Windows (`x64`) com visual **Obsidian Black & Silver**, construído em **Rust (`eframe`/`egui`)** junto ao motor auxiliar **.NET 8 (`BcuBridge`)**.

Na prática, ele reúne em um executável só o que normalmente exige vários programas separados:
- **Desinstalador em fila**: lista programas tradicionais, Microsoft Store, jogos (Steam, Epic e Xbox) e entradas órfãs, com ordenação inteligente, modo silencioso e retorno para o modo normal quando necessário.
- **Limpeza de sobras em 2 etapas**: exibe primeiro a tabela de arquivos e pastas (com caminho, tamanho, data e confiança) e depois a árvore expansível do Registro do Windows, nos modos **Seguro**, **Moderado** e **Avançado**, com envio para a Lixeira e backup `.reg` opcional.
- **Gerenciador de inicialização**: controla itens de inicialização, tarefas agendadas e serviços.
- **Limpeza do Windows e navegadores**: limpa `%TEMP%`, caches de miniaturas e shaders (DirectX, NVIDIA, AMD), logs, Lixeira, `ipconfig /flushdns` e dados de Chrome, Edge, Brave, Opera, Opera GX, Vivaldi e Firefox.
- **Modo de Caça (Mirinha)**: mira flutuante para identificar e desinstalar ou remover janelas, atalhos `.lnk`, ícones da área de trabalho e processos direto na tela.

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

### Feito Com

* [![Rust][rust-shield]][rust-url]
* [![.NET 8][dotnet-shield]][dotnet-url]
* [![Windows][windows-shield]][windows-url]

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

## Começando

### Pré-requisitos

- Windows 10 ou 11 (64-bit `x64`).
- Privilégios de Administrador, solicitados ao abrir para conseguir editar `HKEY_LOCAL_MACHINE`.

### Instalação

Baixe na página de [Releases](https://github.com/Nadizin/D4LETE/releases):
- **`D4LETE-v3.0.0-win-x64-Setup.exe`**: instalador tradicional, com entrada no Menu Iniciar, atalho opcional e desinstalador.
- **`D4LETE-v3.0.0-win-x64-Portable.zip`**: versão portátil, bastando extrair e abrir o `D4LETE.exe`.

Os dois pacotes já trazem todas as dependências embutidas (`self-contained win-x64`).

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

## Uso

1. Abra o `D4LETE.exe` como Administrador.
2. Escolha um ou mais programas para desinstalar (ou use a **Mirinha** para apontar para uma janela ou atalho).
3. Aguarde a tela **Aguardando Desinstalação** concluir o desinstalador oficial.
4. Revise as sobras de arquivos e, em seguida, as chaves do Registro no nível desejado (**Seguro**, **Moderado** ou **Avançado**) antes de confirmar.

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

## Estrutura do Projeto

```text
├── D4LETE/          # Aplicação principal, ícones e instalador
├── D4LETE-Native/   # Componentes nativos e ponte auxiliar (.NET 8)
└── assets/          # Capturas de tela do programa
```

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

## Licença

Projeto pessoal sem arquivo de licença definido no repositório. Consulte o autor antes de redistribuir.

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

## Contato

Nadizin - [GitHub](https://github.com/Nadizin)

Link do Projeto: [https://github.com/Nadizin/D4LETE](https://github.com/Nadizin/D4LETE)

<p align="right">(<a href="#readme-top">voltar ao topo</a>)</p>

<!-- MARKDOWN LINKS & IMAGES -->
[stars-shield]: https://img.shields.io/github/stars/Nadizin/D4LETE.svg?style=for-the-badge
[stars-url]: https://github.com/Nadizin/D4LETE/stargazers
[issues-shield]: https://img.shields.io/github/issues/Nadizin/D4LETE.svg?style=for-the-badge
[issues-url]: https://github.com/Nadizin/D4LETE/issues
[rust-shield]: https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white
[rust-url]: https://www.rust-lang.org/
[dotnet-shield]: https://img.shields.io/badge/.NET%208-512BD4?style=for-the-badge&logo=dotnet&logoColor=white
[dotnet-url]: https://dotnet.microsoft.com/
[windows-shield]: https://img.shields.io/badge/Windows%20x64-0078D6?style=for-the-badge&logo=windows&logoColor=white
[windows-url]: https://www.microsoft.com/windows
[product-screenshot]: assets/screenshot.png
