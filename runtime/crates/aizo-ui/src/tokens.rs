//! AiZO OS Design System tokens: semantic colors (Dark & Light), 4-point spacing,
//! rounded geometry, elevation shadows, opacity, and interaction states.
//!
//! Predominantly monochromatic with blue reserved for selection, focus, and primary
//! interactions. Green is never used as a branding or decorative color.

/// Packed `0x00RRGGBB` XRGB8888 color value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Color(pub u32);

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    pub const fn hex(v: u32) -> Self {
        Self(v & 0x00FF_FFFF)
    }

    #[inline]
    pub const fn r(self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }

    #[inline]
    pub const fn g(self) -> u8 {
        ((self.0 >> 8) & 0xFF) as u8
    }

    #[inline]
    pub const fn b(self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    /// Alpha-blend `src` over `dst` with coverage/opacity `alpha` in `0..=255`.
    #[inline]
    pub const fn blend_over(dst: u32, src: Color, alpha: u8) -> u32 {
        if alpha == 0 {
            return dst;
        }
        if alpha == 255 {
            return src.0;
        }
        // Red and blue share one word in 16-bit lanes; each lane holds at most
        // 255 * 255 + 127, and (x + (x >> 8) + 1) >> 8 equals x / 255 there.
        let a = alpha as u32;
        let inv = 255 - a;
        let rb = (dst & 0x00FF_00FF) * inv + (src.0 & 0x00FF_00FF) * a + 0x007F_007F;
        let rb = ((rb + ((rb >> 8) & 0x00FF_00FF) + 0x0001_0001) >> 8) & 0x00FF_00FF;
        let g = ((dst >> 8) & 0xFF) * inv + ((src.0 >> 8) & 0xFF) * a + 127;
        let g = (g + (g >> 8) + 1) >> 8;
        rb | (g << 8)
    }

    /// Linearly interpolate between `self` and `other` (`t` in `0..=255`).
    #[inline]
    pub const fn lerp(self, other: Color, t: u8) -> Color {
        Color(Self::blend_over(self.0, other, t))
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:06X}", self.0 & 0x00FF_FFFF)
    }
}

/// Appearance mode supported through shared semantic tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub const fn toggle(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
        }
    }
}

/// Semantic color palette shared across all components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    // Core semantic tokens (exact specification)
    pub canvas: Color,
    pub surface: Color,
    pub elevated: Color,
    pub text_primary: Color,
    pub accent: Color,

    // Derived monochrome hierarchy
    pub surface_subtle: Color,
    pub surface_inactive: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_on_accent: Color,

    // Borders & hairlines
    pub border_subtle: Color,
    pub border_strong: Color,
    pub border_inactive: Color,
    pub separator: Color,

    // Interactive state fills
    pub hover_fill: Color,
    pub pressed_fill: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_subtle: Color,
    pub disabled_fill: Color,
    pub disabled_text: Color,

    // Window & desktop chrome
    pub titlebar_active: Color,
    pub titlebar_inactive: Color,
    pub shadow_color: Color,
    pub wallpaper_tint: Color,

    // Restrained semantic destructive tint (never green)
    pub danger_text: Color,
}

impl Palette {
    pub const DARK: Self = Self {
        canvas: Color::hex(0x0C0C0E),
        surface: Color::hex(0x1C1C20),
        elevated: Color::hex(0x2C2C32),
        text_primary: Color::hex(0xF2F2F5),
        accent: Color::hex(0x587CFF),

        surface_subtle: Color::hex(0x141418),
        surface_inactive: Color::hex(0x16161A),
        text_secondary: Color::hex(0x9E9EAA),
        text_muted: Color::hex(0x6E6E7A),
        text_on_accent: Color::hex(0xFFFFFF),

        border_subtle: Color::hex(0x2A2A32),
        border_strong: Color::hex(0x3D3D48),
        border_inactive: Color::hex(0x222228),
        separator: Color::hex(0x27272E),

        hover_fill: Color::hex(0x34343C),
        pressed_fill: Color::hex(0x3E3E48),
        accent_hover: Color::hex(0x6B8BFF),
        accent_pressed: Color::hex(0x4668E8),
        accent_subtle: Color::hex(0x232B45),
        disabled_fill: Color::hex(0x18181C),
        disabled_text: Color::hex(0x565662),

        titlebar_active: Color::hex(0x232329),
        titlebar_inactive: Color::hex(0x18181C),
        shadow_color: Color::hex(0x000000),
        wallpaper_tint: Color::hex(0x1A2038),

        danger_text: Color::hex(0xE06C75),
    };

    pub const LIGHT: Self = Self {
        canvas: Color::hex(0xF5F5F7),
        surface: Color::hex(0xFFFFFF),
        elevated: Color::hex(0xE6E6EB),
        text_primary: Color::hex(0x18181B),
        accent: Color::hex(0x345DE6),

        surface_subtle: Color::hex(0xEFEFF2),
        surface_inactive: Color::hex(0xF8F8FA),
        text_secondary: Color::hex(0x52525C),
        text_muted: Color::hex(0x7C7C88),
        text_on_accent: Color::hex(0xFFFFFF),

        border_subtle: Color::hex(0xDCDCE3),
        border_strong: Color::hex(0xC2C2CC),
        border_inactive: Color::hex(0xE4E4EA),
        separator: Color::hex(0xE2E2E8),

        hover_fill: Color::hex(0xDDDDE4),
        pressed_fill: Color::hex(0xCFCFD8),
        accent_hover: Color::hex(0x456CF0),
        accent_pressed: Color::hex(0x274CC9),
        accent_subtle: Color::hex(0xDCE5FF),
        disabled_fill: Color::hex(0xEFEFF2),
        disabled_text: Color::hex(0xA4A4B0),

        titlebar_active: Color::hex(0xECECF0),
        titlebar_inactive: Color::hex(0xF5F5F8),
        shadow_color: Color::hex(0x000000),
        wallpaper_tint: Color::hex(0xD8E0F6),

        danger_text: Color::hex(0xC83E4D),
    };

    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::DARK,
            ThemeMode::Light => Self::LIGHT,
        }
    }
}

/// 4-point spacing scale.
pub struct Spacing;
impl Spacing {
    pub const XS: i32 = 4;
    pub const SM: i32 = 8;
    pub const MD: i32 = 12;
    pub const LG: i32 = 16;
    pub const XL: i32 = 20;
    pub const XXL: i32 = 24;
    pub const XXXL: i32 = 32;
}

/// Consistent rounded corner radii.
pub struct Radius;
impl Radius {
    pub const NONE: i32 = 0;
    pub const SM: i32 = 6;
    pub const MD: i32 = 8;
    pub const LG: i32 = 12;
    pub const PILL: i32 = 999;
}

/// Restrained shadow specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elevation {
    pub offset_y: i32,
    pub spread: i32,
    pub max_alpha: u8,
}

impl Elevation {
    pub const NONE: Self = Self {
        offset_y: 0,
        spread: 0,
        max_alpha: 0,
    };
    pub const SUBTLE: Self = Self {
        offset_y: 2,
        spread: 6,
        max_alpha: 42,
    };
    pub const WINDOW_INACTIVE: Self = Self {
        offset_y: 4,
        spread: 10,
        max_alpha: 54,
    };
    pub const WINDOW_ACTIVE: Self = Self {
        offset_y: 8,
        spread: 16,
        max_alpha: 92,
    };
    pub const POPOVER: Self = Self {
        offset_y: 8,
        spread: 14,
        max_alpha: 96,
    };
}

/// Shared opacity tokens for translucent materials and states.
pub struct Opacity;
impl Opacity {
    pub const OPAQUE: u8 = 255;
    pub const CHROME_TRANSLUCENT_DARK: u8 = 216;
    pub const CHROME_TRANSLUCENT_LIGHT: u8 = 224;
    pub const CHROME_BLUR_TINT_DARK: u8 = 188;
    pub const CHROME_BLUR_TINT_LIGHT: u8 = 196;
    pub const MATERIAL_CARD_TRANSLUCENT: u8 = 190;
    pub const MATERIAL_CARD_BLUR_TINT: u8 = 160;
    /// Tint opacity of the semantic backdrop materials, by depth and
    /// appearance. Each step changes the mean by more than a just-noticeable
    /// difference over the Gallery backdrop (see `material_contrast`).
    pub const MATERIAL_THIN_DARK: u8 = 100;
    pub const MATERIAL_THIN_LIGHT: u8 = 120;
    pub const MATERIAL_REGULAR_DARK: u8 = 160;
    pub const MATERIAL_REGULAR_LIGHT: u8 = 176;
    pub const MATERIAL_THICK_DARK: u8 = 212;
    pub const MATERIAL_THICK_LIGHT: u8 = 224;
}

/// Complete theme configuration passed to UI components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub colors: Palette,
}

impl Theme {
    pub const fn new(mode: ThemeMode) -> Self {
        Self {
            mode,
            colors: Palette::for_mode(mode),
        }
    }

    pub const fn dark() -> Self {
        Self::new(ThemeMode::Dark)
    }

    pub const fn light() -> Self {
        Self::new(ThemeMode::Light)
    }

    pub const fn chrome_translucent_alpha(&self) -> u8 {
        match self.mode {
            ThemeMode::Dark => Opacity::CHROME_TRANSLUCENT_DARK,
            ThemeMode::Light => Opacity::CHROME_TRANSLUCENT_LIGHT,
        }
    }

    pub const fn chrome_blur_tint_alpha(&self) -> u8 {
        match self.mode {
            ThemeMode::Dark => Opacity::CHROME_BLUR_TINT_DARK,
            ThemeMode::Light => Opacity::CHROME_BLUR_TINT_LIGHT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_semantic_tokens() {
        assert_eq!(Palette::DARK.canvas, Color::hex(0x0C0C0E));
        assert_eq!(Palette::DARK.surface, Color::hex(0x1C1C20));
        assert_eq!(Palette::DARK.elevated, Color::hex(0x2C2C32));
        assert_eq!(Palette::DARK.text_primary, Color::hex(0xF2F2F5));
        assert_eq!(Palette::DARK.accent, Color::hex(0x587CFF));

        assert_eq!(Palette::LIGHT.canvas, Color::hex(0xF5F5F7));
        assert_eq!(Palette::LIGHT.surface, Color::hex(0xFFFFFF));
        assert_eq!(Palette::LIGHT.elevated, Color::hex(0xE6E6EB));
        assert_eq!(Palette::LIGHT.text_primary, Color::hex(0x18181B));
        assert_eq!(Palette::LIGHT.accent, Color::hex(0x345DE6));
    }

    #[test]
    fn lane_blend_equals_per_channel_division() {
        for alpha in 0..=255u32 {
            for d in 0..=255u32 {
                for src in (0..=255u32).step_by(3).chain([254, 255]) {
                    let dst = (d << 16) | ((255 - d) << 8) | (d / 2);
                    let color = Color((src << 16) | ((src / 3) << 8) | (255 - src));
                    let got = Color::blend_over(dst, color, alpha as u8);
                    let chan = |v: u32, s: u32| (s * alpha + v * (255 - alpha) + 127) / 255;
                    assert_eq!(got >> 16, chan(d, src));
                    assert_eq!((got >> 8) & 0xff, chan(255 - d, src / 3));
                    assert_eq!(got & 0xff, chan(d / 2, 255 - src));
                    assert_eq!(got >> 24, 0);
                }
            }
        }
    }

    #[test]
    fn blend_over_endpoints() {
        let dst = 0x0010_2030;
        let src = Color::hex(0x587CFF);
        assert_eq!(Color::blend_over(dst, src, 0), dst);
        assert_eq!(Color::blend_over(dst, src, 255), src.0);
    }
}
