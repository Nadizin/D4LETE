use egui::{
    pos2, vec2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Id, Margin, Rect, ResizeDirection, Response, RichText, Sense, Stroke, StrokeKind,
    Style, TextStyle, ThemePreference, Ui, Visuals, ViewportCommand,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Obsidian,
    #[serde(alias = "FluentDark")]
    Graphite,
    #[serde(alias = "FluentLight")]
    SilverLight,
    System,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Obsidian => "Obsidian",
            ThemeMode::Graphite => "Graphite",
            ThemeMode::SilverLight => "Light",
            ThemeMode::System => "Sistema",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            ThemeMode::Obsidian => "Obsidian Black (Padrão)",
            ThemeMode::Graphite => "Graphite & Emerald",
            ThemeMode::SilverLight => "Silver Light",
            ThemeMode::System => "Seguir Sistema",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub is_dark: bool,
    pub canvas: Color32,
    pub bg_panel: Color32,
    pub surface: Color32,
    pub surface_subtle: Color32,
    pub raised: Color32,
    pub sunken: Color32,
    pub input_bg: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub stripe: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub divider: Color32,
    pub control_border: Color32,
    pub control_border_hover: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub accent_fg: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub selection: Color32,
    pub focus: Color32,
    pub chip_on_bg: Color32,
    pub chip_on_border: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub success_border: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub warning_border: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub danger_border: Color32,
    pub overlay_hover: Color32,
    pub overlay_pressed: Color32,
    pub accent_tint: Color32,
    // Status badges & rails
    pub badge_signed_fg: Color32,
    pub badge_signed_bg: Color32,
    pub badge_signed_border: Color32,
    pub badge_unsigned_fg: Color32,
    pub badge_unsigned_bg: Color32,
    pub badge_unsigned_border: Color32,
    pub badge_orphan_fg: Color32,
    pub badge_orphan_bg: Color32,
    pub badge_orphan_border: Color32,
    pub badge_invalid_fg: Color32,
    pub badge_invalid_bg: Color32,
    pub badge_invalid_border: Color32,
    pub badge_protected_fg: Color32,
    pub badge_protected_bg: Color32,
    pub badge_protected_border: Color32,
}

pub const OBSIDIAN: Tokens = Tokens {
    is_dark: true,
    canvas: Color32::from_rgb(8, 8, 10),
    bg_panel: Color32::from_rgb(12, 12, 15),
    surface: Color32::from_rgb(18, 18, 22),
    surface_subtle: Color32::from_rgb(22, 22, 28),
    raised: Color32::from_rgb(28, 28, 36),
    sunken: Color32::from_rgb(5, 5, 7),
    input_bg: Color32::from_rgb(14, 14, 18),
    hover: Color32::from_rgb(27, 27, 35),
    pressed: Color32::from_rgb(38, 38, 48),
    stripe: Color32::from_rgb(13, 13, 17),
    border: Color32::from_rgb(34, 34, 42),
    border_strong: Color32::from_rgb(54, 54, 68),
    divider: Color32::from_rgb(26, 26, 33),
    control_border: Color32::from_rgb(76, 76, 92),
    control_border_hover: Color32::from_rgb(116, 116, 136),
    text: Color32::from_rgb(244, 244, 248),
    text_muted: Color32::from_rgb(176, 176, 188),
    text_faint: Color32::from_rgb(126, 126, 142),
    accent: Color32::from_rgb(242, 242, 247),
    accent_hover: Color32::from_rgb(255, 255, 255),
    accent_pressed: Color32::from_rgb(212, 212, 224),
    accent_fg: Color32::from_rgb(10, 10, 14),
    accent_text: Color32::from_rgb(236, 236, 244),
    accent_soft: Color32::from_rgb(32, 32, 42),
    accent_border: Color32::from_rgb(86, 86, 104),
    selection: Color32::from_rgb(30, 30, 39),
    focus: Color32::from_rgb(224, 224, 236),
    chip_on_bg: Color32::from_rgb(34, 34, 44),
    chip_on_border: Color32::from_rgb(112, 112, 132),
    success: Color32::from_rgb(52, 211, 153),
    success_soft: Color32::from_rgb(14, 38, 30),
    success_border: Color32::from_rgb(34, 92, 70),
    warning: Color32::from_rgb(251, 191, 36),
    warning_soft: Color32::from_rgb(44, 32, 12),
    warning_border: Color32::from_rgb(112, 82, 24),
    danger: Color32::from_rgb(248, 113, 113),
    danger_soft: Color32::from_rgb(48, 18, 20),
    danger_border: Color32::from_rgb(120, 44, 48),
    overlay_hover: Color32::from_rgba_premultiplied(16, 16, 16, 16),
    overlay_pressed: Color32::from_rgba_premultiplied(28, 28, 28, 28),
    accent_tint: Color32::from_rgba_premultiplied(28, 28, 28, 28),
    badge_signed_fg: Color32::from_rgb(52, 211, 153),
    badge_signed_bg: Color32::from_rgb(14, 38, 30),
    badge_signed_border: Color32::from_rgb(34, 92, 70),
    badge_unsigned_fg: Color32::from_rgb(251, 191, 36),
    badge_unsigned_bg: Color32::from_rgb(44, 32, 12),
    badge_unsigned_border: Color32::from_rgb(112, 82, 24),
    badge_orphan_fg: Color32::from_rgb(251, 191, 36),
    badge_orphan_bg: Color32::from_rgb(44, 32, 12),
    badge_orphan_border: Color32::from_rgb(112, 82, 24),
    badge_invalid_fg: Color32::from_rgb(248, 113, 113),
    badge_invalid_bg: Color32::from_rgb(48, 18, 20),
    badge_invalid_border: Color32::from_rgb(120, 44, 48),
    badge_protected_fg: Color32::from_rgb(212, 212, 228),
    badge_protected_bg: Color32::from_rgb(32, 32, 44),
    badge_protected_border: Color32::from_rgb(82, 82, 102),
};

pub const GRAPHITE: Tokens = Tokens {
    is_dark: true,
    canvas: Color32::from_rgb(20, 20, 23),
    bg_panel: Color32::from_rgb(25, 25, 29),
    surface: Color32::from_rgb(31, 31, 36),
    surface_subtle: Color32::from_rgb(37, 37, 44),
    raised: Color32::from_rgb(44, 44, 52),
    sunken: Color32::from_rgb(15, 15, 18),
    input_bg: Color32::from_rgb(23, 23, 27),
    hover: Color32::from_rgb(42, 42, 50),
    pressed: Color32::from_rgb(52, 52, 62),
    stripe: Color32::from_rgb(26, 26, 31),
    border: Color32::from_rgb(46, 46, 54),
    border_strong: Color32::from_rgb(68, 68, 80),
    divider: Color32::from_rgb(38, 38, 46),
    control_border: Color32::from_rgb(92, 92, 106),
    control_border_hover: Color32::from_rgb(128, 128, 144),
    text: Color32::from_rgb(240, 240, 244),
    text_muted: Color32::from_rgb(174, 174, 186),
    text_faint: Color32::from_rgb(132, 132, 148),
    accent: Color32::from_rgb(16, 185, 129),
    accent_hover: Color32::from_rgb(52, 211, 153),
    accent_pressed: Color32::from_rgb(5, 150, 105),
    accent_fg: Color32::from_rgb(8, 16, 12),
    accent_text: Color32::from_rgb(52, 211, 153),
    accent_soft: Color32::from_rgb(18, 44, 36),
    accent_border: Color32::from_rgb(38, 96, 76),
    selection: Color32::from_rgb(28, 40, 37),
    focus: Color32::from_rgb(52, 211, 153),
    chip_on_bg: Color32::from_rgb(30, 48, 42),
    chip_on_border: Color32::from_rgb(52, 140, 110),
    success: Color32::from_rgb(52, 211, 153),
    success_soft: Color32::from_rgb(18, 44, 36),
    success_border: Color32::from_rgb(38, 96, 76),
    warning: Color32::from_rgb(251, 191, 36),
    warning_soft: Color32::from_rgb(50, 38, 16),
    warning_border: Color32::from_rgb(112, 82, 26),
    danger: Color32::from_rgb(248, 113, 113),
    danger_soft: Color32::from_rgb(54, 24, 26),
    danger_border: Color32::from_rgb(118, 50, 54),
    overlay_hover: Color32::from_rgba_premultiplied(16, 16, 16, 16),
    overlay_pressed: Color32::from_rgba_premultiplied(28, 28, 28, 28),
    accent_tint: Color32::from_rgba_premultiplied(3, 36, 25, 50),
    badge_signed_fg: Color32::from_rgb(52, 211, 153),
    badge_signed_bg: Color32::from_rgb(18, 44, 36),
    badge_signed_border: Color32::from_rgb(38, 96, 76),
    badge_unsigned_fg: Color32::from_rgb(251, 191, 36),
    badge_unsigned_bg: Color32::from_rgb(50, 38, 16),
    badge_unsigned_border: Color32::from_rgb(112, 82, 26),
    badge_orphan_fg: Color32::from_rgb(251, 191, 36),
    badge_orphan_bg: Color32::from_rgb(50, 38, 16),
    badge_orphan_border: Color32::from_rgb(112, 82, 26),
    badge_invalid_fg: Color32::from_rgb(248, 113, 113),
    badge_invalid_bg: Color32::from_rgb(54, 24, 26),
    badge_invalid_border: Color32::from_rgb(118, 50, 54),
    badge_protected_fg: Color32::from_rgb(196, 181, 253),
    badge_protected_bg: Color32::from_rgb(42, 34, 62),
    badge_protected_border: Color32::from_rgb(86, 68, 128),
};

pub const SILVER_LIGHT: Tokens = Tokens {
    is_dark: false,
    canvas: Color32::from_rgb(244, 244, 246),
    bg_panel: Color32::from_rgb(249, 249, 251),
    surface: Color32::from_rgb(255, 255, 255),
    surface_subtle: Color32::from_rgb(246, 246, 249),
    raised: Color32::from_rgb(255, 255, 255),
    sunken: Color32::from_rgb(234, 234, 239),
    input_bg: Color32::from_rgb(255, 255, 255),
    hover: Color32::from_rgb(238, 238, 243),
    pressed: Color32::from_rgb(228, 228, 235),
    stripe: Color32::from_rgb(248, 248, 251),
    border: Color32::from_rgb(224, 224, 232),
    border_strong: Color32::from_rgb(196, 196, 208),
    divider: Color32::from_rgb(235, 235, 240),
    control_border: Color32::from_rgb(126, 126, 140),
    control_border_hover: Color32::from_rgb(82, 82, 94),
    text: Color32::from_rgb(24, 24, 27),
    text_muted: Color32::from_rgb(82, 82, 94),
    text_faint: Color32::from_rgb(113, 113, 126),
    accent: Color32::from_rgb(24, 24, 27),
    accent_hover: Color32::from_rgb(44, 44, 50),
    accent_pressed: Color32::from_rgb(12, 12, 15),
    accent_fg: Color32::WHITE,
    accent_text: Color32::from_rgb(24, 24, 27),
    accent_soft: Color32::from_rgb(235, 235, 240),
    accent_border: Color32::from_rgb(180, 180, 192),
    selection: Color32::from_rgb(235, 235, 242),
    focus: Color32::from_rgb(39, 39, 42),
    chip_on_bg: Color32::from_rgb(255, 255, 255),
    chip_on_border: Color32::from_rgb(120, 120, 134),
    success: Color32::from_rgb(5, 122, 85),
    success_soft: Color32::from_rgb(230, 246, 239),
    success_border: Color32::from_rgb(164, 218, 194),
    warning: Color32::from_rgb(146, 64, 14),
    warning_soft: Color32::from_rgb(254, 243, 199),
    warning_border: Color32::from_rgb(238, 200, 118),
    danger: Color32::from_rgb(185, 28, 28),
    danger_soft: Color32::from_rgb(254, 235, 235),
    danger_border: Color32::from_rgb(242, 184, 184),
    overlay_hover: Color32::from_rgba_premultiplied(1, 1, 2, 14),
    overlay_pressed: Color32::from_rgba_premultiplied(2, 2, 3, 24),
    accent_tint: Color32::from_rgba_premultiplied(2, 2, 3, 22),
    badge_signed_fg: Color32::from_rgb(5, 122, 85),
    badge_signed_bg: Color32::from_rgb(230, 246, 239),
    badge_signed_border: Color32::from_rgb(164, 218, 194),
    badge_unsigned_fg: Color32::from_rgb(146, 64, 14),
    badge_unsigned_bg: Color32::from_rgb(254, 243, 199),
    badge_unsigned_border: Color32::from_rgb(238, 200, 118),
    badge_orphan_fg: Color32::from_rgb(146, 64, 14),
    badge_orphan_bg: Color32::from_rgb(254, 243, 199),
    badge_orphan_border: Color32::from_rgb(238, 200, 118),
    badge_invalid_fg: Color32::from_rgb(185, 28, 28),
    badge_invalid_bg: Color32::from_rgb(254, 235, 235),
    badge_invalid_border: Color32::from_rgb(242, 184, 184),
    badge_protected_fg: Color32::from_rgb(63, 63, 74),
    badge_protected_bg: Color32::from_rgb(234, 234, 240),
    badge_protected_border: Color32::from_rgb(180, 180, 192),
};

// Backwards-compatible aliases (legacy Obsidian palette constants)
#[allow(dead_code)]
pub const BG_OBSIDIAN: Color32 = Color32::from_rgb(6, 6, 8);
#[allow(dead_code)]
pub const BG_PANEL: Color32 = Color32::from_rgb(11, 11, 14);
#[allow(dead_code)]
pub const BG_CARD: Color32 = Color32::from_rgb(16, 16, 20);
#[allow(dead_code)]
pub const BG_SELECTED: Color32 = Color32::from_rgb(30, 30, 38);
#[allow(dead_code)]
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(30, 30, 36);
#[allow(dead_code)]
pub const BORDER_STRONG: Color32 = Color32::from_rgb(64, 64, 78);
#[allow(dead_code)]
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 248);
#[allow(dead_code)]
pub const TEXT_SILVER: Color32 = Color32::from_rgb(176, 176, 188);
#[allow(dead_code)]
pub const TEXT_MUTED: Color32 = Color32::from_rgb(116, 116, 130);
#[allow(dead_code)]
pub const ACCENT_WHITE: Color32 = Color32::from_rgb(244, 244, 248);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(52, 211, 153);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);
pub const ACCENT_SKY: Color32 = Color32::from_rgb(96, 165, 250);

fn tokens_id() -> Id {
    static ID: OnceLock<Id> = OnceLock::new();
    *ID.get_or_init(|| Id::new("d4lete.active_tokens"))
}

static CURRENT_TOKENS: std::sync::RwLock<Tokens> = std::sync::RwLock::new(OBSIDIAN);

pub fn current() -> Tokens {
    CURRENT_TOKENS.read().map(|g| *g).unwrap_or(OBSIDIAN)
}

pub fn tokens_ctx(ctx: &Context) -> Tokens {
    ctx.data(|d| d.get_temp::<Tokens>(tokens_id()))
        .unwrap_or_else(current)
}

pub fn tokens(ui: &Ui) -> Tokens {
    tokens_ctx(ui.ctx())
}

pub fn tokens_for_mode(mode: ThemeMode, system_dark: bool) -> Tokens {
    match mode {
        ThemeMode::Obsidian => OBSIDIAN,
        ThemeMode::Graphite => GRAPHITE,
        ThemeMode::SilverLight => SILVER_LIGHT,
        ThemeMode::System => {
            if system_dark {
                OBSIDIAN
            } else {
                SILVER_LIGHT
            }
        }
    }
}

pub fn semibold_family() -> FontFamily {
    static SEMIBOLD: OnceLock<FontFamily> = OnceLock::new();
    SEMIBOLD
        .get_or_init(|| FontFamily::Name(Arc::from("semibold")))
        .clone()
}

pub fn semibold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, semibold_family()))
}

#[derive(Clone, Copy)]
struct IconTint {
    bg: Color32,
    fg: Color32,
}

const ICON_TINTS_LIGHT: [IconTint; 8] = [
    IconTint { bg: Color32::from_rgb(227, 238, 250), fg: Color32::from_rgb(29, 78, 122) },
    IconTint { bg: Color32::from_rgb(224, 241, 238), fg: Color32::from_rgb(20, 88, 79) },
    IconTint { bg: Color32::from_rgb(230, 242, 226), fg: Color32::from_rgb(44, 91, 34) },
    IconTint { bg: Color32::from_rgb(247, 238, 220), fg: Color32::from_rgb(107, 74, 16) },
    IconTint { bg: Color32::from_rgb(248, 231, 233), fg: Color32::from_rgb(122, 47, 59) },
    IconTint { bg: Color32::from_rgb(237, 232, 247), fg: Color32::from_rgb(74, 58, 120) },
    IconTint { bg: Color32::from_rgb(232, 237, 244), fg: Color32::from_rgb(51, 70, 92) },
    IconTint { bg: Color32::from_rgb(242, 236, 227), fg: Color32::from_rgb(90, 74, 51) },
];

const ICON_TINTS_DARK: [IconTint; 8] = [
    IconTint { bg: Color32::from_rgb(30, 52, 74), fg: Color32::from_rgb(168, 205, 239) },
    IconTint { bg: Color32::from_rgb(24, 58, 54), fg: Color32::from_rgb(143, 212, 200) },
    IconTint { bg: Color32::from_rgb(35, 58, 36), fg: Color32::from_rgb(168, 210, 161) },
    IconTint { bg: Color32::from_rgb(58, 47, 27), fg: Color32::from_rgb(226, 196, 142) },
    IconTint { bg: Color32::from_rgb(61, 36, 41), fg: Color32::from_rgb(235, 166, 175) },
    IconTint { bg: Color32::from_rgb(46, 39, 69), fg: Color32::from_rgb(193, 178, 232) },
    IconTint { bg: Color32::from_rgb(35, 47, 61), fg: Color32::from_rgb(174, 194, 216) },
    IconTint { bg: Color32::from_rgb(51, 44, 35), fg: Color32::from_rgb(214, 195, 165) },
];

pub fn icon_tint(dark: bool, name: &str) -> (Color32, Color32) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let palette = if dark { &ICON_TINTS_DARK } else { &ICON_TINTS_LIGHT };
    let t = palette[(hash % palette.len() as u64) as usize];
    (t.bg, t.fg)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreemapTint {
    pub background: Color32,
    pub border: Color32,
    pub foreground: Color32,
}

/// 0: Registry, 1: MSI, 2: Store, 3: Game Launchers, 4: Package Managers, 5: Orphaned, 6: Other
pub const TREEMAP_LIGHT: [TreemapTint; 7] = [
    TreemapTint { background: Color32::from_rgb(235, 235, 240), border: Color32::from_rgb(198, 198, 210), foreground: Color32::from_rgb(39, 39, 46) },
    TreemapTint { background: Color32::from_rgb(220, 242, 234), border: Color32::from_rgb(164, 214, 196), foreground: Color32::from_rgb(12, 92, 68) },
    TreemapTint { background: Color32::from_rgb(238, 232, 248), border: Color32::from_rgb(200, 186, 226), foreground: Color32::from_rgb(76, 48, 120) },
    TreemapTint { background: Color32::from_rgb(252, 238, 210), border: Color32::from_rgb(228, 196, 134), foreground: Color32::from_rgb(120, 68, 12) },
    TreemapTint { background: Color32::from_rgb(228, 240, 236), border: Color32::from_rgb(176, 208, 198), foreground: Color32::from_rgb(24, 78, 66) },
    TreemapTint { background: Color32::from_rgb(252, 228, 228), border: Color32::from_rgb(232, 180, 180), foreground: Color32::from_rgb(138, 32, 32) },
    TreemapTint { background: Color32::from_rgb(232, 232, 238), border: Color32::from_rgb(196, 196, 206), foreground: Color32::from_rgb(64, 64, 74) },
];

pub const TREEMAP_DARK: [TreemapTint; 7] = [
    TreemapTint { background: Color32::from_rgb(32, 32, 40), border: Color32::from_rgb(58, 58, 72), foreground: Color32::from_rgb(228, 228, 238) },
    TreemapTint { background: Color32::from_rgb(16, 44, 36), border: Color32::from_rgb(34, 92, 74), foreground: Color32::from_rgb(138, 226, 192) },
    TreemapTint { background: Color32::from_rgb(40, 32, 58), border: Color32::from_rgb(76, 58, 110), foreground: Color32::from_rgb(206, 188, 242) },
    TreemapTint { background: Color32::from_rgb(50, 38, 16), border: Color32::from_rgb(98, 74, 28), foreground: Color32::from_rgb(246, 208, 128) },
    TreemapTint { background: Color32::from_rgb(24, 42, 40), border: Color32::from_rgb(48, 84, 78), foreground: Color32::from_rgb(164, 218, 206) },
    TreemapTint { background: Color32::from_rgb(54, 24, 26), border: Color32::from_rgb(104, 46, 50), foreground: Color32::from_rgb(246, 168, 168) },
    TreemapTint { background: Color32::from_rgb(26, 26, 33), border: Color32::from_rgb(48, 48, 60), foreground: Color32::from_rgb(186, 186, 200) },
];

pub fn treemap_tints(dark: bool) -> &'static [TreemapTint; 7] {
    if dark { &TREEMAP_DARK } else { &TREEMAP_LIGHT }
}

pub fn treemap_hover(dark: bool, fill: Color32) -> Color32 {
    if dark {
        fill.lerp_to_gamma(Color32::WHITE, 0.10)
    } else {
        fill.lerp_to_gamma(Color32::BLACK, 0.06)
    }
}

fn font_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(windir) = std::env::var_os("WINDIR") {
        dirs.push(PathBuf::from(windir).join("Fonts"));
    } else {
        dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft").join("Windows").join("Fonts"));
    }
    dirs
}

fn load_first_font(names: &[&str]) -> Option<Vec<u8>> {
    for dir in font_directories() {
        for name in names {
            let p = dir.join(name);
            if let Ok(bytes) = fs::read(&p) {
                if !bytes.is_empty() {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

pub fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let regular = load_first_font(&["segoeui.ttf"]);
    let semibold = load_first_font(&["seguisb.ttf", "segoeuib.ttf"]);
    let mono = load_first_font(&["CascadiaMono.ttf", "consola.ttf"]);

    if let Some(bytes) = regular {
        fonts.font_data.insert("d4-segoe".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "d4-segoe".to_owned());
    }

    if let Some(bytes) = mono {
        fonts.font_data.insert("d4-mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "d4-mono".to_owned());
    }

    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut semi_chain = Vec::new();
    if let Some(bytes) = semibold {
        fonts.font_data.insert("d4-segoe-sb".to_owned(), Arc::new(FontData::from_owned(bytes)));
        semi_chain.push("d4-segoe-sb".to_owned());
    }
    if fonts.font_data.contains_key("d4-segoe") {
        semi_chain.push("d4-segoe".to_owned());
    }
    semi_chain.extend(fallback);
    fonts.families.insert(semibold_family(), semi_chain);

    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &Context, mode: ThemeMode) {
    ctx.set_theme(match mode {
        ThemeMode::Obsidian | ThemeMode::Graphite => ThemePreference::Dark,
        ThemeMode::SilverLight => ThemePreference::Light,
        ThemeMode::System => ThemePreference::System,
    });

    let sys_dark = ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true);
    let t = tokens_for_mode(mode, sys_dark);

    if let Ok(mut g) = CURRENT_TOKENS.write() {
        *g = t;
    }
    ctx.data_mut(|d| d.insert_temp(tokens_id(), t));

    let mut style = Style::default();
    let mut visuals = if t.is_dark { Visuals::dark() } else { Visuals::light() };

    visuals.dark_mode = t.is_dark;
    visuals.panel_fill = t.canvas;
    visuals.window_fill = t.surface;
    visuals.faint_bg_color = t.stripe;
    visuals.extreme_bg_color = t.sunken;
    visuals.code_bg_color = t.sunken;
    visuals.override_text_color = Some(t.text);
    visuals.hyperlink_color = t.accent_text;
    visuals.warn_fg_color = t.warning;
    visuals.error_fg_color = t.danger;

    visuals.window_stroke = Stroke::new(1.0_f32, t.border);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if t.is_dark { 110 } else { 36 }),
    };

    visuals.widgets.noninteractive.bg_fill = t.surface;
    visuals.widgets.noninteractive.weak_bg_fill = t.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text_muted);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = t.surface_subtle;
    visuals.widgets.inactive.weak_bg_fill = t.surface_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = t.hover;
    visuals.widgets.hovered.weak_bg_fill = t.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.control_border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = t.pressed;
    visuals.widgets.active.weak_bg_fill = t.pressed;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.focus);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, t.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = t.hover;
    visuals.widgets.open.weak_bg_fill = t.hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, t.focus);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, t.text);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = t.selection;
    visuals.selection.stroke = Stroke::new(1.0_f32, t.focus);

    style.visuals = visuals;
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size = vec2(32.0, 24.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.indent = 14.0;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.tooltip_width = 280.0;
    style.interaction.tooltip_delay = 0.55;
    style.interaction.show_tooltips_only_when_still = true;

    style.text_styles.insert(TextStyle::Heading, FontId::new(16.0, semibold_family()));
    style.text_styles.insert(TextStyle::Body, FontId::new(12.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(12.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(11.0, FontFamily::Monospace));

    ctx.set_style(style);
}

#[allow(dead_code)]
pub fn apply_obsidian_theme(ctx: &Context) {
    configure_fonts(ctx);
    apply_theme(ctx, ThemeMode::Obsidian);
}

/// Interactive 8-edge/corner resize border for frameless window.
pub fn handle_frameless_resize(ctx: &Context, enabled: bool) {
    if !enabled {
        return;
    }
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }

    let screen = ctx.screen_rect();
    let border = 5.0_f32;
    let corner = 10.0_f32;

    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };

    // Never steal clicks from top-right window controls (3 * 46px)
    if pos.y <= screen.top() + 42.0 && pos.x >= screen.right() - 140.0 {
        return;
    }

    let left = pos.x <= screen.left() + corner;
    let right = pos.x >= screen.right() - corner;
    let top = pos.y <= screen.top() + corner;
    let bottom = pos.y >= screen.bottom() - corner;

    let on_left = pos.x <= screen.left() + border;
    let on_right = pos.x >= screen.right() - border;
    let on_top = pos.y <= screen.top() + border;
    let on_bottom = pos.y >= screen.bottom() - border;

    let dir = if left && top && (on_left || on_top) {
        Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe))
    } else if right && top && (on_right || on_top) {
        Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw))
    } else if left && bottom && (on_left || on_bottom) {
        Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw))
    } else if right && bottom && (on_right || on_bottom) {
        Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe))
    } else if on_left {
        Some((ResizeDirection::West, CursorIcon::ResizeHorizontal))
    } else if on_right {
        Some((ResizeDirection::East, CursorIcon::ResizeHorizontal))
    } else if on_top {
        Some((ResizeDirection::North, CursorIcon::ResizeVertical))
    } else if on_bottom {
        Some((ResizeDirection::South, CursorIcon::ResizeVertical))
    } else {
        None
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Indeterminate,
    Checked,
}

/// Crisp Fluent checkbox that adapts to active theme tokens.
pub fn tri_checkbox(ui: &mut Ui, state: CheckState) -> Response {
    let t = tokens(ui);
    let size = vec2(16.0, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (bg, border, glyph_col) = match state {
            CheckState::Checked | CheckState::Indeterminate => {
                (
                    if hovered { t.accent_hover } else { t.accent },
                    if hovered { t.accent_hover } else { t.accent },
                    t.accent_fg,
                )
            }
            CheckState::Unchecked => (
                if hovered { t.hover } else { t.input_bg },
                if hovered { t.control_border_hover } else { t.control_border },
                t.accent_fg,
            ),
        };

        ui.painter().rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.2_f32, border),
            StrokeKind::Inside,
        );

        let p = ui.painter();
        match state {
            CheckState::Checked => {
                let p1 = pos2(rect.left() + 3.6, rect.center().y + 0.3);
                let p2 = pos2(rect.left() + 6.6, rect.bottom() - 3.9);
                let p3 = pos2(rect.right() - 3.3, rect.top() + 4.1);
                p.line_segment([p1, p2], Stroke::new(1.9_f32, glyph_col));
                p.line_segment([p2, p3], Stroke::new(1.9_f32, glyph_col));
            }
            CheckState::Indeterminate => {
                let p1 = pos2(rect.left() + 3.8, rect.center().y);
                let p2 = pos2(rect.right() - 3.8, rect.center().y);
                p.line_segment([p1, p2], Stroke::new(1.9_f32, glyph_col));
            }
            CheckState::Unchecked => {}
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(1.5),
                CornerRadius::same(5),
                Stroke::new(1.5_f32, t.focus),
                StrokeKind::Outside,
            );
        }
    }
    response
}

pub fn checkbox(ui: &mut Ui, checked: &mut bool) -> bool {
    let state = if *checked { CheckState::Checked } else { CheckState::Unchecked };
    let resp = tri_checkbox(ui, state);
    if resp.clicked() {
        *checked = !*checked;
        return true;
    }
    false
}

pub fn checkbox_tip(ui: &mut Ui, checked: &mut bool, tip: &str) -> bool {
    let state = if *checked { CheckState::Checked } else { CheckState::Unchecked };
    let resp = tri_checkbox(ui, state).on_hover_text(tip);
    if resp.clicked() {
        *checked = !*checked;
        return true;
    }
    false
}

pub fn labeled_checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> bool {
    let t = tokens(ui);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        if checkbox(ui, checked) {
            changed = true;
        }
        let lbl = ui
            .add(
                egui::Label::new(
                    RichText::new(label)
                        .size(12.0)
                        .color(if *checked { t.text } else { t.text_muted }),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if lbl.clicked() {
            *checked = !*checked;
            changed = true;
        }
    });
    changed
}

pub fn labeled_checkbox_tip(
    ui: &mut Ui,
    checked: &mut bool,
    label: &str,
    tip: &str,
) -> bool {
    let t = tokens(ui);
    let mut changed = false;
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            if checkbox(ui, checked) {
                changed = true;
            }
            let lbl = ui
                .add(
                    egui::Label::new(
                        RichText::new(label)
                            .size(12.0)
                            .color(if *checked { t.text } else { t.text_muted }),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            if lbl.clicked() {
                *checked = !*checked;
                changed = true;
            }
        })
        .response;
    r.on_hover_text(tip);
    changed
}

pub fn radio_circle(ui: &mut Ui, selected: bool, accent: Color32) -> Response {
    let t = tokens(ui);
    let size = vec2(15.0, 15.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let center = rect.center();
        let radius = rect.width() * 0.5 - 0.5;
        let fill = if hovered { t.hover } else { t.input_bg };
        let border = if selected {
            accent
        } else if hovered {
            t.control_border_hover
        } else {
            t.control_border
        };
        let p = ui.painter();
        p.circle(center, radius, fill, Stroke::new(1.3_f32, border));
        if selected {
            p.circle_filled(center, radius * 0.48, accent);
        }
    }
    response
}

pub fn labeled_radio(
    ui: &mut Ui,
    selected: bool,
    accent: Color32,
    label: &str,
) -> Response {
    let t = tokens(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let r1 = radio_circle(ui, selected, accent);
        let r2 = ui
            .add(
                egui::Label::new(
                    RichText::new(label)
                        .size(11.5)
                        .color(if selected { accent } else { t.text_muted }),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        r1.union(r2)
    })
    .inner
}

pub fn toggle_switch(ui: &mut Ui, on: bool) -> Response {
    let t = tokens(ui);
    let desired_size = vec2(36.0, 18.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, on);
        let radius = rect.height() * 0.5;
        let hovered = response.hovered();
        let bg = if on {
            if hovered { t.accent_hover } else { t.accent }
        } else if hovered {
            t.hover
        } else {
            t.sunken
        };
        let border = if on {
            if hovered { t.accent_hover } else { t.accent }
        } else if hovered {
            t.control_border_hover
        } else {
            t.control_border
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(radius as u8),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = pos2(circle_x, rect.center().y);
        let knob_color = if on { t.accent_fg } else { t.text_muted };
        ui.painter().circle_filled(center, radius - 3.0, knob_color);
    }
    response
}

pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    let t = tokens(ui);
    let enabled = ui.is_enabled();
    let btn = egui::Button::new(
        RichText::new(label)
            .font(FontId::new(12.0, semibold_family()))
            .color(if enabled { t.accent_fg } else { t.text_faint }),
    )
    .fill(if enabled { t.accent } else { t.sunken })
    .stroke(Stroke::new(1.0_f32, if enabled { t.accent } else { t.border }))
    .min_size(vec2(0.0, 28.0))
    .corner_radius(CornerRadius::same(6));
    let r = ui.add(btn);
    if enabled { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
}

pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let t = tokens(ui);
    let enabled = ui.is_enabled();
    let btn = egui::Button::new(
        RichText::new(label)
            .size(12.0)
            .color(if enabled { t.text } else { t.text_faint }),
    )
    .fill(if enabled { t.surface } else { t.sunken })
    .stroke(Stroke::new(1.0_f32, if enabled { t.border_strong } else { t.border }))
    .min_size(vec2(0.0, 28.0))
    .corner_radius(CornerRadius::same(6));
    let r = ui.add(btn);
    if enabled { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
}

pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
    let t = tokens(ui);
    let enabled = ui.is_enabled();
    let btn = egui::Button::new(
        RichText::new(label)
            .font(FontId::new(12.0, semibold_family()))
            .color(if enabled { t.danger } else { t.text_faint }),
    )
    .fill(if enabled { t.danger_soft } else { t.sunken })
    .stroke(Stroke::new(1.0_f32, if enabled { t.danger_border } else { t.border }))
    .min_size(vec2(0.0, 28.0))
    .corner_radius(CornerRadius::same(6));
    let r = ui.add(btn);
    if enabled { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
}

/// Custom drawn icon button (e.g. window controls or row actions).
pub fn icon_button(
    ui: &mut Ui,
    size: egui::Vec2,
    danger_hover: bool,
    draw_fn: impl FnOnce(&egui::Painter, Rect, Color32),
) -> Response {
    let t = tokens(ui);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let (bg, fg) = if resp.hovered() {
            if danger_hover {
                (Color32::from_rgb(196, 43, 28), Color32::WHITE)
            } else {
                (t.overlay_hover, t.text)
            }
        } else {
            (Color32::TRANSPARENT, t.text_muted)
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(15.0, 15.0));
        draw_fn(ui.painter(), icon_rect, fg);
    }
    resp
}

pub fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return "—".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 || i == 0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}
