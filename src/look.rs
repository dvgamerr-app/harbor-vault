//! The zoom and color theme that every native view draws with.
use crate::design;
use gpui::{Pixels, Rgba};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

static ZOOM: AtomicU32 = AtomicU32::new(1f32.to_bits());
static DARK: AtomicBool = AtomicBool::new(false);

pub fn zoom() -> f32 {
    f32::from_bits(ZOOM.load(Relaxed))
}

pub fn is_dark() -> bool {
    DARK.load(Relaxed)
}

/// Draws the next frames with these, after [`design::apply_theme`].
pub fn set(zoom: f32, dark: bool) {
    ZOOM.store(zoom.to_bits(), Relaxed);
    DARK.store(dark, Relaxed);
}

/// A size at 100%, in the current zoom.
pub fn px(size: f32) -> Pixels {
    gpui::px(size * zoom())
}

/// A light-theme color, or its counterpart in the dark theme.
pub fn rgb(color: u32) -> Rgba {
    gpui::rgb(if is_dark() { dark(color) } else { color })
}

/// A background that is the same in both themes, for white text.
pub fn fill(color: u32) -> Rgba {
    gpui::rgb(color)
}

/// The background of pages, cards and fields.
pub fn surface() -> Rgba {
    gpui::rgb(if is_dark() { 0x111827 } else { 0xffffff })
}

fn dark(color: u32) -> u32 {
    match color {
        design::HEADING => 0xf1f5f9,
        design::BODY | 0x1b2029 => 0xcbd5e1,
        design::MUTED | 0x64748b => 0x94a3b8,
        design::BORDER => 0x2b3a52,
        design::BACKGROUND => 0x0b1120,
        design::BRAND => 0x6ea8fe,
        design::DISABLED => 0x64748b,
        design::BRAND_SOFT => 0x1a2c4e,
        design::HOVER | 0xe6e9ef => 0x1f2a3d,
        design::PRESSED => 0x2a3850,
        design::ROW_HOVER => 0x182235,
        design::ROW_OPEN => 0x1e3a6b,
        design::NAV_SELECTED => 0xbfdbfe,
        design::SUCCESS | 0x16803c => 0x4ade80,
        design::DANGER | 0xa13333 | 0xcb263a | 0xb91c1c => 0xf87171,
        0xfff3cd | 0xfef3c7 => 0x43330f,
        0x92400e | 0xb45309 => 0xfcd34d,
        other => other,
    }
}
