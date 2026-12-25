use cpui::{Color, Theme};

pub const TEXT_SECONDARY: Color = Color::hex(0x475569);
pub const TEXT_MUTED: Color = Color::hex(0x64748b);
pub const BORDER: Color = Color::hex(0xe2e8f0);
pub const ACCENT: Color = Color::hex(0x2563eb);
pub const ON_ACCENT: Color = Color::hex(0xffffff);
pub const SELECTED: Color = Color::hex(0xe6efff);
pub const SUCCESS: Color = Color::hex(0x059669);
pub const WARNING: Color = Color::hex(0xd97706);
pub const WARNING_TEXT: Color = Color::hex(0xb45309);
pub const WARNING_BG: Color = Color::hex(0xfef3c7);
pub const INACTIVE: Color = Color::hex(0x94a3b8);
pub const DANGER: Color = Color::hex(0xdc2626);
pub const DANGER_TEXT: Color = Color::hex(0xb91c1c);
pub const DANGER_BG: Color = Color::hex(0xfee2e2);
pub const DANGER_BG_HOVER: Color = Color::hex(0xfecaca);

pub fn light() -> Theme {
    Theme {
        background: Color::hex(0xf3f6fa),
        foreground: Color::hex(0x1e293b),
        muted: Color::hex(0xf1f5f9),
        muted_foreground: TEXT_MUTED,
        secondary: Color::hex(0xeaf0f7),
        secondary_foreground: TEXT_SECONDARY,
        border: BORDER,
        border_strong: Color::hex(0xcbd5e1),
        shadow: Color::hex(0x1e3a5f).alpha(0.08),
        accent_foreground: ON_ACCENT,
        success: SUCCESS,
        warning: WARNING,
        danger: DANGER,
        danger_hover: DANGER_TEXT,
        ..Theme::light().with_accent(ACCENT)
    }
}

pub fn rgb8(color: Color) -> [u8; 3] {
    [color.r, color.g, color.b].map(|v| (v * 255.).round() as u8)
}
