//! Palette families (data). The render crate turns a family into an indexed
//! palette of at most 255 entries.

use serde::{Deserialize, Serialize};

/// Light or dark rendering of a scene.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

/// An sRGB colour.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn hex(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 0xFF) as u8,
            g: ((v >> 8) & 0xFF) as u8,
            b: (v & 0xFF) as u8,
        }
    }

    /// Linear mix in sRGB space, `t = 0` gives `self`. Rounded, deterministic.
    pub fn mix(self, other: Rgb, t: f64) -> Rgb {
        fn ch(a: u8, b: u8, t: f64) -> u8 {
            let v = f64::from(a) + (f64::from(b) - f64::from(a)) * t;
            v.round().clamp(0.0, 255.0) as u8
        }
        Rgb {
            r: ch(self.r, other.r, t),
            g: ch(self.g, other.g, t),
            b: ch(self.b, other.b, t),
        }
    }
}

/// A hand-tuned palette for one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaletteFamily {
    pub id: &'static str,
    /// The palette it belongs to ([`PALETTES`]): one family per theme, or
    /// two of each in the classic one.
    pub set: &'static str,
    pub theme: Theme,
    /// Background at the screen edges (vignette band 0).
    pub bg_edge: Rgb,
    /// Background at the screen centre (vignette band 3).
    pub bg_center: Rgb,
    /// Glyph ink at full strength.
    pub ink: Rgb,
    /// Warm light: glow bands and glyph tint near light sources.
    pub accent: Rgb,
    /// Ember particle colour.
    pub ember: Rgb,
    /// How far the hottest glow band moves from `bg_center` toward `accent`.
    pub glow_strength: f64,
    /// How far ink in the hottest glow band moves toward `accent`.
    pub tint_strength: f64,
}

/// The palettes a scene can be drawn in: `classic` (Clairlune's own, the
/// only one before 0.32) and the named ones, each a family per theme.
pub const PALETTES: [&str; 22] = [
    "classic",
    "nord",
    "gruvbox",
    "catppuccin",
    "solarized",
    "rose_pine",
    "tokyo_night",
    "phosphor",
    "amber",
    "everforest",
    "kanagawa",
    "dracula",
    "monokai",
    "one_dark",
    "ayu",
    "zenburn",
    "synthwave",
    "flexoki",
    "blueprint",
    "sepia",
    "ink",
    "lcd",
];

/// All palette families. Picks are made by index order, so only append.
pub const FAMILIES: [PaletteFamily; 46] = [
    // The prototype's dark palette: warm near-black, cream ink, orange embers.
    PaletteFamily {
        id: "ember_night",
        set: "classic",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x151412),
        bg_center: Rgb::hex(0x211F1C), // #151412 brightened by 55 %
        ink: Rgb::hex(0xE9E5D7),
        accent: Rgb::hex(0xFF9646),
        ember: Rgb::hex(0xFF9646),
        glow_strength: 0.20,
        tint_strength: 0.70,
    },
    PaletteFamily {
        id: "slate_night",
        set: "classic",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x121416),
        bg_center: Rgb::hex(0x1C1F23),
        ink: Rgb::hex(0xDCE1E4),
        accent: Rgb::hex(0xFF9A52),
        ember: Rgb::hex(0xFFA25E),
        glow_strength: 0.17,
        tint_strength: 0.62,
    },
    // Paper and near-black ink: the daytime look.
    PaletteFamily {
        id: "paper_day",
        set: "classic",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE2DFD4),
        bg_center: Rgb::hex(0xF2EFE6),
        ink: Rgb::hex(0x1C1A17),
        accent: Rgb::hex(0xD9652B),
        ember: Rgb::hex(0xCF5320),
        glow_strength: 0.10,
        tint_strength: 0.55,
    },
    PaletteFamily {
        id: "sand_day",
        set: "classic",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE4DACA),
        bg_center: Rgb::hex(0xF3EBDD),
        ink: Rgb::hex(0x29221C),
        accent: Rgb::hex(0xC8562A),
        ember: Rgb::hex(0xC24E20),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Nord: polar night and snow storm, with the aurora's orange for fire.
    PaletteFamily {
        id: "nord_night",
        set: "nord",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x242933),
        bg_center: Rgb::hex(0x2E3440),
        ink: Rgb::hex(0x88C0D0),
        accent: Rgb::hex(0xD08770),
        ember: Rgb::hex(0xEBCB8B),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "nord_day",
        set: "nord",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xD8DEE9),
        bg_center: Rgb::hex(0xECEFF4),
        ink: Rgb::hex(0x2E3440),
        accent: Rgb::hex(0xD08770),
        ember: Rgb::hex(0xBF616A),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Gruvbox: warm retro browns and cream.
    PaletteFamily {
        id: "gruvbox_night",
        set: "gruvbox",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x1D2021),
        bg_center: Rgb::hex(0x282828),
        ink: Rgb::hex(0xEBDBB2),
        accent: Rgb::hex(0xFE8019),
        ember: Rgb::hex(0xFABD2F),
        glow_strength: 0.20,
        tint_strength: 0.65,
    },
    PaletteFamily {
        id: "gruvbox_day",
        set: "gruvbox",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xEBDBB2),
        bg_center: Rgb::hex(0xFBF1C7),
        ink: Rgb::hex(0x3C3836),
        accent: Rgb::hex(0xD65D0E),
        ember: Rgb::hex(0xAF3A03),
        glow_strength: 0.10,
        tint_strength: 0.55,
    },
    // Catppuccin: Mocha by night, Latte by day; peach for fire.
    PaletteFamily {
        id: "catppuccin_night",
        set: "catppuccin",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x11111B),
        bg_center: Rgb::hex(0x1E1E2E),
        ink: Rgb::hex(0xB4BEFE),
        accent: Rgb::hex(0xFAB387),
        ember: Rgb::hex(0xF9E2AF),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "catppuccin_day",
        set: "catppuccin",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xDCE0E8),
        bg_center: Rgb::hex(0xEFF1F5),
        ink: Rgb::hex(0x4C4F69),
        accent: Rgb::hex(0xFE640B),
        ember: Rgb::hex(0xDF8E1D),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Solarized: its blue-green base and its orange.
    PaletteFamily {
        id: "solarized_night",
        set: "solarized",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x00212B),
        bg_center: Rgb::hex(0x002B36),
        ink: Rgb::hex(0x93A1A1),
        accent: Rgb::hex(0xCB4B16),
        ember: Rgb::hex(0xB58900),
        glow_strength: 0.20,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "solarized_day",
        set: "solarized",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xEEE8D5),
        bg_center: Rgb::hex(0xFDF6E3),
        ink: Rgb::hex(0x3B5058),
        accent: Rgb::hex(0xCB4B16),
        ember: Rgb::hex(0xB58900),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Rosé Pine, and Rosé Pine Dawn by day.
    PaletteFamily {
        id: "rose_pine_night",
        set: "rose_pine",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x16141F),
        bg_center: Rgb::hex(0x191724),
        ink: Rgb::hex(0xEBBCBA),
        accent: Rgb::hex(0xF6C177),
        ember: Rgb::hex(0xEB6F92),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "rose_pine_day",
        set: "rose_pine",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xF2E9E1),
        bg_center: Rgb::hex(0xFAF4ED),
        ink: Rgb::hex(0x575279),
        accent: Rgb::hex(0xD7827E),
        ember: Rgb::hex(0xEA9D34),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Tokyo Night, and its Day variant.
    PaletteFamily {
        id: "tokyo_night_night",
        set: "tokyo_night",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x16161E),
        bg_center: Rgb::hex(0x1A1B26),
        ink: Rgb::hex(0xC0CAF5),
        accent: Rgb::hex(0xFF9E64),
        ember: Rgb::hex(0xE0AF68),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "tokyo_night_day",
        set: "tokyo_night",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xD0D5E3),
        bg_center: Rgb::hex(0xE1E2E7),
        ink: Rgb::hex(0x3760BF),
        accent: Rgb::hex(0xB15C00),
        ember: Rgb::hex(0x8C6C3E),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Phosphor: a green screen; by day, green ink on pale green paper.
    PaletteFamily {
        id: "phosphor_night",
        set: "phosphor",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x020A04),
        bg_center: Rgb::hex(0x061409),
        ink: Rgb::hex(0x33FF66),
        accent: Rgb::hex(0xB8FF6A),
        ember: Rgb::hex(0xD4FF8A),
        glow_strength: 0.22,
        tint_strength: 0.50,
    },
    PaletteFamily {
        id: "phosphor_day",
        set: "phosphor",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xD6ECD8),
        bg_center: Rgb::hex(0xE9F6EA),
        ink: Rgb::hex(0x0E3B1A),
        accent: Rgb::hex(0x2F8F3A),
        ember: Rgb::hex(0x1F7A2C),
        glow_strength: 0.10,
        tint_strength: 0.45,
    },
    // Amber: an amber screen; by day, brown ink on cream.
    PaletteFamily {
        id: "amber_night",
        set: "amber",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x0D0700),
        bg_center: Rgb::hex(0x160C02),
        ink: Rgb::hex(0xFFB000),
        accent: Rgb::hex(0xFFD27A),
        ember: Rgb::hex(0xFFE0A0),
        glow_strength: 0.22,
        tint_strength: 0.50,
    },
    PaletteFamily {
        id: "amber_day",
        set: "amber",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xF1E1C4),
        bg_center: Rgb::hex(0xFBF0DC),
        ink: Rgb::hex(0x4A2A00),
        accent: Rgb::hex(0xC46A00),
        ember: Rgb::hex(0xA35400),
        glow_strength: 0.10,
        tint_strength: 0.45,
    },
    // Everforest: mossy woodland slate by night, warm parchment and sage by day.
    PaletteFamily {
        id: "everforest_night",
        set: "everforest",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x232A2E),
        bg_center: Rgb::hex(0x2D353B),
        ink: Rgb::hex(0xD3C6AA),
        accent: Rgb::hex(0xE69875),
        ember: Rgb::hex(0xDBBC7F),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "everforest_day",
        set: "everforest",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xEFEBD4),
        bg_center: Rgb::hex(0xFDF6E3),
        ink: Rgb::hex(0x465258),
        accent: Rgb::hex(0xF57D26),
        ember: Rgb::hex(0xDFA000),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Kanagawa: sumi ink and old paper (Wave by night, Lotus by day).
    PaletteFamily {
        id: "kanagawa_night",
        set: "kanagawa",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x16161D),
        bg_center: Rgb::hex(0x1F1F28),
        ink: Rgb::hex(0xDCD7BA),
        accent: Rgb::hex(0xFFA066),
        ember: Rgb::hex(0xE6C384),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "kanagawa_day",
        set: "kanagawa",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE5DDB0),
        bg_center: Rgb::hex(0xF2ECBC),
        ink: Rgb::hex(0x43436C),
        accent: Rgb::hex(0xCC6D00),
        ember: Rgb::hex(0xC84053),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Dracula, and Alucard by day.
    PaletteFamily {
        id: "dracula_night",
        set: "dracula",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x1E1F29),
        bg_center: Rgb::hex(0x282A36),
        ink: Rgb::hex(0xBD93F9),
        accent: Rgb::hex(0xFFB86C),
        ember: Rgb::hex(0xFF79C6),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "dracula_day",
        set: "dracula",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xEDEAE0),
        bg_center: Rgb::hex(0xFFFBEB),
        ink: Rgb::hex(0x4D389E),
        accent: Rgb::hex(0xA34D14),
        ember: Rgb::hex(0xCB3A2A),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Monokai: its charcoal, pink fire; by day, the same inks on cream.
    PaletteFamily {
        id: "monokai_night",
        set: "monokai",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x1E1F1A),
        bg_center: Rgb::hex(0x272822),
        ink: Rgb::hex(0xF8F8F2),
        accent: Rgb::hex(0xF92672),
        ember: Rgb::hex(0xFD971F),
        glow_strength: 0.20,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "monokai_day",
        set: "monokai",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xECEBE0),
        bg_center: Rgb::hex(0xFAFAF2),
        ink: Rgb::hex(0x3B3A32),
        accent: Rgb::hex(0xD81E5B),
        ember: Rgb::hex(0xC9700A),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // One Dark, and One Light by day.
    PaletteFamily {
        id: "one_dark_night",
        set: "one_dark",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x21252B),
        bg_center: Rgb::hex(0x282C34),
        ink: Rgb::hex(0xABB2BF),
        accent: Rgb::hex(0xE06C75),
        ember: Rgb::hex(0xE5C07B),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "one_dark_day",
        set: "one_dark",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE6E6E8),
        bg_center: Rgb::hex(0xFAFAFA),
        ink: Rgb::hex(0x383A42),
        accent: Rgb::hex(0xE45649),
        ember: Rgb::hex(0xB87A00),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Ayu: near black and gold; by day, its light grey and orange.
    PaletteFamily {
        id: "ayu_night",
        set: "ayu",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x0A0C11),
        bg_center: Rgb::hex(0x0F131A),
        ink: Rgb::hex(0xBFBDB6),
        accent: Rgb::hex(0xE6B450),
        ember: Rgb::hex(0xFF8F40),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "ayu_day",
        set: "ayu",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE6E9ED),
        bg_center: Rgb::hex(0xF8F9FA),
        ink: Rgb::hex(0x4F555B),
        accent: Rgb::hex(0xF2913A),
        ember: Rgb::hex(0xE0702A),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Zenburn: low, warm greys.
    PaletteFamily {
        id: "zenburn_night",
        set: "zenburn",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x333333),
        bg_center: Rgb::hex(0x3F3F3F),
        ink: Rgb::hex(0xDCDCCC),
        accent: Rgb::hex(0xDFAF8F),
        ember: Rgb::hex(0xF0DFAF),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "zenburn_day",
        set: "zenburn",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE6E2CF),
        bg_center: Rgb::hex(0xF3F0DF),
        ink: Rgb::hex(0x4A4A42),
        accent: Rgb::hex(0xB5714A),
        ember: Rgb::hex(0xA8653C),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Synthwave: neon on violet; by day, violet on candy pink.
    PaletteFamily {
        id: "synthwave_night",
        set: "synthwave",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x171022),
        bg_center: Rgb::hex(0x241B35),
        ink: Rgb::hex(0x36F9F6),
        accent: Rgb::hex(0xFF7EDB),
        ember: Rgb::hex(0xFEDE5D),
        glow_strength: 0.24,
        tint_strength: 0.65,
    },
    PaletteFamily {
        id: "synthwave_day",
        set: "synthwave",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xF3DAEE),
        bg_center: Rgb::hex(0xFDF0FA),
        ink: Rgb::hex(0x3A2E6E),
        accent: Rgb::hex(0xE0318C),
        ember: Rgb::hex(0xC0287A),
        glow_strength: 0.12,
        tint_strength: 0.55,
    },
    // Flexoki: inks on warm paper, and on black.
    PaletteFamily {
        id: "flexoki_night",
        set: "flexoki",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x100F0F),
        bg_center: Rgb::hex(0x1C1B1A),
        ink: Rgb::hex(0xCECDC3),
        accent: Rgb::hex(0xDA702C),
        ember: Rgb::hex(0xD0A215),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "flexoki_day",
        set: "flexoki",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xF2F0E5),
        bg_center: Rgb::hex(0xFFFCF0),
        ink: Rgb::hex(0x282726),
        accent: Rgb::hex(0xBC5215),
        ember: Rgb::hex(0xAF3029),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Blueprint: white lines on blue; by day, blue lines on drafting paper.
    PaletteFamily {
        id: "blueprint_night",
        set: "blueprint",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x08264A),
        bg_center: Rgb::hex(0x0D3766),
        ink: Rgb::hex(0xDCEBFF),
        accent: Rgb::hex(0xFFD166),
        ember: Rgb::hex(0xFFE3A0),
        glow_strength: 0.16,
        tint_strength: 0.55,
    },
    PaletteFamily {
        id: "blueprint_day",
        set: "blueprint",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE1EAF5),
        bg_center: Rgb::hex(0xF3F8FD),
        ink: Rgb::hex(0x1B4F8F),
        accent: Rgb::hex(0xD9642B),
        ember: Rgb::hex(0xC4501C),
        glow_strength: 0.10,
        tint_strength: 0.45,
    },
    // Sepia: an old photograph.
    PaletteFamily {
        id: "sepia_night",
        set: "sepia",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x1A120B),
        bg_center: Rgb::hex(0x261B11),
        ink: Rgb::hex(0xE3C9A0),
        accent: Rgb::hex(0xE08A3C),
        ember: Rgb::hex(0xF2B56B),
        glow_strength: 0.18,
        tint_strength: 0.60,
    },
    PaletteFamily {
        id: "sepia_day",
        set: "sepia",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xE9D8B8),
        bg_center: Rgb::hex(0xF5E8CF),
        ink: Rgb::hex(0x553620),
        accent: Rgb::hex(0xB5562A),
        ember: Rgb::hex(0xA3441C),
        glow_strength: 0.10,
        tint_strength: 0.50,
    },
    // Ink: black and white.
    PaletteFamily {
        id: "ink_night",
        set: "ink",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x000000),
        bg_center: Rgb::hex(0x0B0B0B),
        ink: Rgb::hex(0xF2F2F2),
        accent: Rgb::hex(0xD8D8D8),
        ember: Rgb::hex(0xFFFFFF),
        glow_strength: 0.14,
        tint_strength: 0.40,
    },
    PaletteFamily {
        id: "ink_day",
        set: "ink",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xEDEDED),
        bg_center: Rgb::hex(0xFFFFFF),
        ink: Rgb::hex(0x141414),
        accent: Rgb::hex(0x5A5A5A),
        ember: Rgb::hex(0x2A2A2A),
        glow_strength: 0.10,
        tint_strength: 0.30,
    },
    // LCD: a handheld's four greens.
    PaletteFamily {
        id: "lcd_night",
        set: "lcd",
        theme: Theme::Dark,
        bg_edge: Rgb::hex(0x0A260C),
        bg_center: Rgb::hex(0x10330F),
        ink: Rgb::hex(0x9BBC0F),
        accent: Rgb::hex(0xC8DE4A),
        ember: Rgb::hex(0xE3F29A),
        glow_strength: 0.18,
        tint_strength: 0.55,
    },
    PaletteFamily {
        id: "lcd_day",
        set: "lcd",
        theme: Theme::Light,
        bg_edge: Rgb::hex(0xB4C08C),
        bg_center: Rgb::hex(0xC8D2A4),
        ink: Rgb::hex(0x1F3318),
        accent: Rgb::hex(0x4E6B2A),
        ember: Rgb::hex(0x35521C),
        glow_strength: 0.12,
        tint_strength: 0.40,
    },
];

/// A stand-in for fields that don't travel with saved scenes.
pub(crate) fn fallback_family() -> PaletteFamily {
    FAMILIES[0]
}

/// Looks up a family by id.
pub fn family(id: &str) -> Option<&'static PaletteFamily> {
    FAMILIES.iter().find(|f| f.id == id)
}

/// The classic palette's families for one theme, in table order.
pub fn families_for(theme: Theme) -> impl Iterator<Item = &'static PaletteFamily> {
    families_in("classic", theme)
}

/// One palette's families for one theme, in table order.
pub fn families_in(set: &str, theme: Theme) -> impl Iterator<Item = &'static PaletteFamily> {
    FAMILIES
        .iter()
        .filter(move |f| f.set == set && f.theme == theme)
}
