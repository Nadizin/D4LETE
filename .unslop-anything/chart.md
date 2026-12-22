# D4LETE UI Chart

- **Product:** D4LETE v3.0 — Windows bulk uninstaller, startup manager, disk cleaner, and Revo-style Hunter Mode utility.
- **Stack:** Rust + `eframe`/`egui 0.31` + `egui_extras 0.31` + prebuilt .NET 8 `BcuBridge` (Windows x64).
- **Use:** Desktop workstation utility used at a mouse-and-keyboard desk to scan, filter, inspect, and safely uninstall apps plus remove leftovers.
- **Character:** Direct, dense, restrained.
- **Bright spot:** Disk footprint treemap (`Mapa de Disco`) and the active selection / destructive uninstall action.
- **Signature:** Obsidian Black & Silver palette (`#08080A` canvas, `#F2F2F7` silver foreground, `#34D399` emerald accent) paired with the transparent floating crosshair (`Mirinha`) that morphs into a compact Revo-style action menu on release.

## Brand & Tokens

- **Obsidian (default):** `#08080A` background, `#F2F2F7` primary text, `#34D399` emerald status/accent.
- **Graphite:** Dark neutral slate with `#10B981` emerald accent (`#[serde(alias = "FluentDark")]`).
- **Silver Light:** High-contrast light surface with `#18181B` charcoal accent (`#[serde(alias = "FluentLight")]`).
- **Type:** Segoe UI / Segoe UI Semibold / Cascadia Mono.

## Top Tasks

1. Find, filter, group, and bulk-uninstall installed software with leftover cleanup.
2. Inspect disk footprint via the squarified `Mapa de Disco` treemap with hover sync to table rows.
3. Target any open window on the desktop with the compact transparent `Mirinha` crosshair and act from the popup menu.

## Accepted

- **Desktop-only Windows chrome & `ADMIN` pill:** Standard Windows 11 custom titlebar controls and an elevated `ADMIN` indicator are expected for a system uninstaller.
- **6px row status dots:** Kept for high table density, backed by hover tooltips and the explicit `Certificado` text column so color is never the only signal.
- **Legacy `BcuBridge` JSON contract:** Unchanged because `BcuBridge.exe` is prebuilt from v2.1.3.

## Visits

- Visits: on
