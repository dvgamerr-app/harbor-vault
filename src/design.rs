//! Bitwarden's refreshed light-theme tokens, shared by both native renderers.
pub const HEADING: u32 = 0x0f172b;
pub const BODY: u32 = 0x45556c;
pub const MUTED: u32 = 0x62748e;
pub const BORDER: u32 = 0xd5dde8;
pub const BACKGROUND: u32 = 0xf7f9fa;
pub const BRAND: u32 = 0x175ddc;
/// Text on a disabled control.
pub const DISABLED: u32 = 0x8a99ae;
pub const DANGER: u32 = 0xc62828;
pub const BRAND_SOFT: u32 = 0xeef6ff;
/// Hover and pressed fill of quiet controls, visible on white and on [`BACKGROUND`].
pub const HOVER: u32 = 0xe8eef6;
pub const PRESSED: u32 = 0xd9e3ef;
/// List rows: under the pointer, and the open one.
pub const ROW_HOVER: u32 = 0xf1f5f9;
pub const ROW_OPEN: u32 = 0xdbeafe;
pub const SUCCESS: u32 = 0x15803d;
pub const NAV: u32 = 0x162455;
pub const NAV_SELECTED: u32 = 0x0d43af;
/// Counts and headings on the dark navigation.
pub const NAV_MUTED: u32 = 0xb4c2d4;
pub const INTER: &[u8] = include_bytes!("../assets/fonts/Inter.ttf");

/// Four-pixel spacing scale shared by both renderers.
pub const SPACE_1: f32 = 4.;
pub const SPACE_2: f32 = 8.;
pub const SPACE_3: f32 = 12.;
pub const SPACE_4: f32 = 16.;
pub const SPACE_6: f32 = 24.;
pub const SPACE_8: f32 = 32.;
/// Minimum field height; multiline fields grow with their content.
pub const CONTROL_HEIGHT: f32 = 40.;
/// Controls inside table rows, cards and fields.
pub const ROW_CONTROL_HEIGHT: f32 = 32.;
/// Field and panel corner radii in logical pixels.
pub const CONTROL_RADIUS: f32 = 8.;
pub const PANEL_RADIUS: f32 = 12.;
/// Typography sizes in logical pixels, independent of inherited rem sizes.
pub const FONT_CAPTION: f32 = 12.;
pub const FONT_LABEL: f32 = 13.;
pub const FONT_BODY: f32 = 14.;
pub const FONT_SECTION: f32 = 16.;
pub const FONT_SUBHEADING: f32 = 20.;
pub const FONT_HEADING: f32 = 24.;
pub const FONT_TITLE: f32 = 28.;
/// Fixed navigation width also bounds the account trigger's inner content.
pub const SIDEBAR_WIDTH: f32 = 260.;
/// The item list between the navigation and the open item.
pub const LIST_WIDTH: f32 = 380.;
/// Keeps values and their actions close together in a wide window.
pub const DETAILS_MAX_WIDTH: f32 = 900.;

#[cfg(feature = "gpui-preview")]
pub struct NativeAssets;
#[cfg(feature = "gpui-preview")]
impl gpui::AssetSource for NativeAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let svg:&'static [u8]=match path {
            "icons/chevron-down.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m6 9 6 6 6-6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/chevron-up.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m6 15 6-6 6 6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/plus.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/minus.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 12h14" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/check.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m5 12 4 4L19 6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/folder.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 7V5a1 1 0 0 1 1-1h5l2 3h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7Z" fill="none" stroke="black" stroke-width="2" stroke-linejoin="round"/></svg>"#,
            "icons/chevron-right.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/eye.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7S2 12 2 12Z" fill="none" stroke="black" stroke-width="2"/><circle cx="12" cy="12" r="3" fill="none" stroke="black" stroke-width="2"/></svg>"#,
            "icons/eye-off.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m3 3 18 18M10 5.2A12 12 0 0 1 12 5c7 0 10 7 10 7a19 19 0 0 1-3 4M6 6C3.3 8.2 2 12 2 12s3 7 10 7a12 12 0 0 0 5-1M10 10a3 3 0 0 0 4 4" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/search.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="11" cy="11" r="7" fill="none" stroke="black" stroke-width="2"/><path d="m20 20-3.5-3.5" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
            "icons/loader.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 2v4m0 12v4M2 12h4m12 0h4M4.9 4.9l2.8 2.8m8.6 8.6 2.8 2.8M4.9 19.1l2.8-2.8m8.6-8.6 2.8-2.8" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
            "icons/inbox.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m3 14 3-9h12l3 9v6H3Zm0 0h5l2 3h4l2-3h5" fill="none" stroke="black" stroke-width="2" stroke-linejoin="round"/></svg>"#,
            "icons/info.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="none" stroke="black" stroke-width="2"/><path d="M12 16v-4M12 8h.01" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
            "icons/triangle-alert.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 3 2 21h20ZM12 9v5m0 3h.01" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/close.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
            "icons/refresh.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M20 11a8 8 0 0 0-14.3-4L3 10m0-6v6h6M4 13a8 8 0 0 0 14.3 4l2.7-3m0 6v-6h-6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/lock.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="5" y="10" width="14" height="11" rx="2" fill="none" stroke="black" stroke-width="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
            "icons/keyboard.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2" y="5" width="20" height="14" rx="2" fill="none" stroke="black" stroke-width="2"/><path d="M6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 12h.01M10 12h.01M14 12h.01M18 12h.01M8 15.5h8" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
            "icons/shield.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6Zm-4 9 3 3 5-6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/download.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/row-copy.svg"=>include_bytes!("../assets/icons/row-copy.svg"),
            "icons/row-external-link.svg"=>include_bytes!("../assets/icons/row-external-link.svg"),
            "icons/row-user.svg"=>include_bytes!("../assets/icons/row-user.svg"),
            "icons/row-key.svg"=>include_bytes!("../assets/icons/row-key.svg"),
            "icons/row-clock.svg"=>include_bytes!("../assets/icons/row-clock.svg"),
            "icons/row-hashtag.svg"=>include_bytes!("../assets/icons/row-hashtag.svg"),
            "icons/row-menu-more-vertical.svg"=>include_bytes!("../assets/icons/row-menu-more-vertical.svg"),
            "icons/row-menu-star.svg"=>include_bytes!("../assets/icons/row-menu-star.svg"),
            "icons/row-menu-edit.svg"=>include_bytes!("../assets/icons/row-menu-edit.svg"),
            "icons/row-menu-attach.svg"=>include_bytes!("../assets/icons/row-menu-attach.svg"),
            "icons/row-menu-duplicate.svg"=>include_bytes!("../assets/icons/row-menu-duplicate.svg"),
            "icons/row-menu-collection.svg"=>include_bytes!("../assets/icons/row-menu-collection.svg"),
            "icons/row-menu-archive.svg"=>include_bytes!("../assets/icons/row-menu-archive.svg"),
            "icons/row-menu-unarchive.svg"=>include_bytes!("../assets/icons/row-menu-unarchive.svg"),
            "icons/row-menu-undo.svg"=>include_bytes!("../assets/icons/row-menu-undo.svg"),
            "icons/row-menu-delete.svg"=>include_bytes!("../assets/icons/row-menu-delete.svg"),
            "icons/nav-vaults.svg"=>include_bytes!("../assets/icons/nav-vaults.svg"),
            "icons/nav-person.svg"=>include_bytes!("../assets/icons/nav-person.svg"),
            "icons/nav-organization.svg"=>include_bytes!("../assets/icons/nav-organization.svg"),
            "icons/nav-collection.svg"=>include_bytes!("../assets/icons/nav-collection.svg"),
            "icons/nav-all.svg"=>include_bytes!("../assets/icons/nav-all.svg"),
            "icons/nav-favorites.svg"=>include_bytes!("../assets/icons/nav-favorites.svg"),
            "icons/nav-login.svg"=>include_bytes!("../assets/icons/nav-login.svg"),
            "icons/nav-note.svg"=>include_bytes!("../assets/icons/nav-note.svg"),
            "icons/nav-card.svg"=>include_bytes!("../assets/icons/nav-card.svg"),
            "icons/nav-identity.svg"=>include_bytes!("../assets/icons/nav-identity.svg"),
            "icons/nav-ssh.svg"=>include_bytes!("../assets/icons/nav-ssh.svg"),
            "icons/nav-archive.svg"=>include_bytes!("../assets/icons/nav-archive.svg"),
            "icons/nav-trash.svg"=>include_bytes!("../assets/icons/nav-trash.svg"),
            "icons/nav-send.svg"=>include_bytes!("../assets/icons/nav-send.svg"),
            "icons/nav-generator.svg"=>include_bytes!("../assets/icons/nav-generator.svg"),
            "icons/nav-history.svg"=>include_bytes!("../assets/icons/nav-history.svg"),
            "icons/nav-import.svg"=>include_bytes!("../assets/icons/nav-import.svg"),
            "icons/nav-export.svg"=>include_bytes!("../assets/icons/nav-export.svg"),
            "icons/nav-settings.svg"=>include_bytes!("../assets/icons/nav-settings.svg"),
            "icons/nav-sign-out.svg"=>include_bytes!("../assets/icons/nav-sign-out.svg"),
            _=>return Ok(None),
        };
        Ok(Some(std::borrow::Cow::Borrowed(svg)))
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<gpui::SharedString>> {
        Ok([
            "icons/chevron-down.svg",
            "icons/chevron-up.svg",
            "icons/plus.svg",
            "icons/minus.svg",
            "icons/check.svg",
            "icons/folder.svg",
            "icons/chevron-right.svg",
            "icons/eye.svg",
            "icons/eye-off.svg",
            "icons/search.svg",
            "icons/loader.svg",
            "icons/inbox.svg",
            "icons/info.svg",
            "icons/triangle-alert.svg",
            "icons/close.svg",
            "icons/refresh.svg",
            "icons/lock.svg",
            "icons/keyboard.svg",
            "icons/shield.svg",
            "icons/download.svg",
            "icons/row-copy.svg",
            "icons/row-external-link.svg",
            "icons/row-user.svg",
            "icons/row-key.svg",
            "icons/row-clock.svg",
            "icons/row-hashtag.svg",
            "icons/row-menu-more-vertical.svg",
            "icons/row-menu-star.svg",
            "icons/row-menu-edit.svg",
            "icons/row-menu-attach.svg",
            "icons/row-menu-duplicate.svg",
            "icons/row-menu-collection.svg",
            "icons/row-menu-archive.svg",
            "icons/row-menu-unarchive.svg",
            "icons/row-menu-undo.svg",
            "icons/row-menu-delete.svg",
            "icons/nav-vaults.svg",
            "icons/nav-person.svg",
            "icons/nav-organization.svg",
            "icons/nav-collection.svg",
            "icons/nav-all.svg",
            "icons/nav-favorites.svg",
            "icons/nav-login.svg",
            "icons/nav-note.svg",
            "icons/nav-card.svg",
            "icons/nav-identity.svg",
            "icons/nav-ssh.svg",
            "icons/nav-archive.svg",
            "icons/nav-trash.svg",
            "icons/nav-send.svg",
            "icons/nav-generator.svg",
            "icons/nav-history.svg",
            "icons/nav-import.svg",
            "icons/nav-export.svg",
            "icons/nav-settings.svg",
            "icons/nav-sign-out.svg",
        ]
        .into_iter()
        .filter(|name| name.starts_with(path))
        .map(Into::into)
        .collect())
    }
}

pub fn color(value: u32) -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

pub fn configure_egui(ctx: &eframe::egui::Context) {
    use eframe::egui::{self, Color32, FontData, FontFamily, FontId, Stroke, TextStyle};
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("Inter".into(), FontData::from_static(INTER).into());
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .expect("default proportional family")
        .insert(0, "Inter".into());
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.override_text_color = Some(color(BODY));
    style.visuals.panel_fill = Color32::WHITE;
    style.visuals.extreme_bg_color = color(BACKGROUND);
    style.visuals.selection.bg_fill = color(BRAND);
    style.visuals.selection.stroke = Stroke::new(1., Color32::WHITE);
    style.visuals.widgets.inactive.bg_fill = Color32::WHITE;
    style.visuals.widgets.inactive.weak_bg_fill = Color32::WHITE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1., color(BORDER));
    style.visuals.widgets.hovered.bg_fill = color(BRAND_SOFT);
    style.visuals.widgets.hovered.weak_bg_fill = color(BRAND_SOFT);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1., color(BRAND));
    style.visuals.widgets.active.bg_stroke = Stroke::new(2., color(HEADING));
    style.visuals.window_corner_radius = (PANEL_RADIUS as u8).into();
    for widgets in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.noninteractive,
    ] {
        widgets.corner_radius = (CONTROL_RADIUS as u8).into();
    }
    style.spacing.item_spacing = egui::vec2(SPACE_4, SPACE_2);
    style.spacing.button_padding = egui::vec2(SPACE_3, SPACE_2);
    style.spacing.interact_size.y = CONTROL_HEIGHT;
    for (kind, size) in [
        (TextStyle::Small, FONT_CAPTION),
        (TextStyle::Body, FONT_BODY),
        (TextStyle::Button, FONT_BODY),
        (TextStyle::Monospace, FONT_BODY),
        (TextStyle::Heading, FONT_HEADING),
    ] {
        let font = if kind == TextStyle::Monospace {
            FontId::monospace(size)
        } else {
            FontId::proportional(size)
        };
        style.text_styles.insert(kind, font);
    }
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.set_style_of(egui::Theme::Light, style);
}

#[cfg(feature = "gpui-preview")]
pub fn configure_gpui(cx: &mut gpui::App) -> anyhow::Result<()> {
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Borrowed(INTER)])?;
    apply_theme(cx);
    Ok(())
}

/// Gives the component library the zoom and colors of [`crate::look`].
#[cfg(feature = "gpui-preview")]
pub fn apply_theme(cx: &mut gpui::App) {
    use crate::look::{fill, is_dark, px, rgb, surface};
    use gpui_component::{Theme, ThemeMode};
    let mode = if is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = "Inter".into();
    theme.font_size = px(FONT_BODY);
    theme.radius = px(CONTROL_RADIUS);
    theme.radius_lg = px(PANEL_RADIUS);
    theme.colors.background = surface().into();
    theme.colors.popover = surface().into();
    theme.colors.popover_foreground = rgb(BODY).into();
    theme.colors.foreground = rgb(BODY).into();
    theme.colors.border = rgb(BORDER).into();
    theme.colors.input = rgb(BORDER).into();
    theme.colors.primary = fill(BRAND).into();
    theme.colors.primary_hover = fill(NAV_SELECTED).into();
    theme.colors.primary_active = fill(NAV).into();
    theme.colors.primary_foreground = rgb(0xffffff).into();
    theme.colors.danger = fill(DANGER).into();
    theme.colors.danger_hover = rgb(0xa91f1f).into();
    theme.colors.danger_active = rgb(0x8c1919).into();
    theme.colors.danger_foreground = rgb(0xffffff).into();
    theme.colors.secondary_hover = rgb(BRAND_SOFT).into();
    theme.colors.secondary_active = rgb(ROW_OPEN).into();
    theme.colors.secondary_foreground = rgb(BODY).into();
    theme.colors.ring = rgb(BRAND).into();
    theme.colors.accent = rgb(BRAND_SOFT).into();
    theme.colors.muted = rgb(BACKGROUND).into();
    theme.colors.muted_foreground = rgb(MUTED).into();
    // One translucent slate reads as quiet on the dark navigation and on white.
    theme.colors.scrollbar_thumb = gpui::rgba((DISABLED << 8) | 0x73).into();
    theme.colors.scrollbar_thumb_hover = gpui::rgba((DISABLED << 8) | 0xcc).into();
}
