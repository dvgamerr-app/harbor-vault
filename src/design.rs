//! Bitwarden's refreshed light-theme tokens, shared by both native renderers.
pub const HEADING: u32 = 0x0f172b;
pub const BODY: u32 = 0x45556c;
pub const MUTED: u32 = 0x62748e;
pub const BORDER: u32 = 0xd5dde8;
pub const BACKGROUND: u32 = 0xf7f9fa;
pub const BRAND: u32 = 0x175ddc;
pub const BRAND_SOFT: u32 = 0xeef6ff;
pub const NAV: u32 = 0x162455;
pub const NAV_SELECTED: u32 = 0x0d43af;
pub const INTER: &[u8] = include_bytes!("../assets/fonts/Inter.ttf");

#[cfg(feature = "gpui-preview")]
pub struct NativeAssets;
#[cfg(feature = "gpui-preview")]
impl gpui::AssetSource for NativeAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let svg:&'static [u8]=match path {
            "icons/chevron-down.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m6 9 6 6 6-6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/check.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m5 12 4 4L19 6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/folder.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 7V5a1 1 0 0 1 1-1h5l2 3h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7Z" fill="none" stroke="black" stroke-width="2" stroke-linejoin="round"/></svg>"#,
            "icons/chevron-right.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/eye.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7S2 12 2 12Z" fill="none" stroke="black" stroke-width="2"/><circle cx="12" cy="12" r="3" fill="none" stroke="black" stroke-width="2"/></svg>"#,
            "icons/eye-off.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m3 3 18 18M10 5.2A12 12 0 0 1 12 5c7 0 10 7 10 7a19 19 0 0 1-3 4M6 6C3.3 8.2 2 12 2 12s3 7 10 7a12 12 0 0 0 5-1M10 10a3 3 0 0 0 4 4" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            "icons/info.svg"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="none" stroke="black" stroke-width="2"/><path d="M12 16v-4M12 8h.01" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#,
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
            _=>return Ok(None),
        };
        Ok(Some(std::borrow::Cow::Borrowed(svg)))
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<gpui::SharedString>> {
        Ok([
            "icons/chevron-down.svg",
            "icons/check.svg",
            "icons/folder.svg",
            "icons/chevron-right.svg",
            "icons/eye.svg",
            "icons/eye-off.svg",
            "icons/info.svg",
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
    style.visuals.window_corner_radius = 16.into();
    style.spacing.item_spacing = egui::vec2(12., 12.);
    style.spacing.button_padding = egui::vec2(16., 10.);
    style.spacing.interact_size.y = 36.;
    for (kind, size) in [
        (TextStyle::Body, 14.),
        (TextStyle::Button, 14.),
        (TextStyle::Heading, 24.),
    ] {
        style.text_styles.insert(kind, FontId::proportional(size));
    }
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.set_style_of(egui::Theme::Light, style);
}

#[cfg(feature = "gpui-preview")]
pub fn configure_gpui(cx: &mut gpui::App) -> anyhow::Result<()> {
    use gpui::{px, rgb};
    use gpui_component::{Theme, ThemeMode};
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Borrowed(INTER)])?;
    Theme::change(ThemeMode::Light, None, cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = "Inter".into();
    theme.font_size = px(14.);
    theme.radius = px(12.);
    theme.colors.background = rgb(0xffffff).into();
    theme.colors.foreground = rgb(BODY).into();
    theme.colors.border = rgb(BORDER).into();
    theme.colors.input = rgb(BORDER).into();
    theme.colors.primary = rgb(BRAND).into();
    theme.colors.primary_hover = rgb(0x0d43af).into();
    theme.colors.primary_active = rgb(NAV).into();
    theme.colors.primary_foreground = rgb(0xffffff).into();
    theme.colors.ring = rgb(HEADING).into();
    theme.colors.accent = rgb(BRAND_SOFT).into();
    theme.colors.muted = rgb(BACKGROUND).into();
    theme.colors.muted_foreground = rgb(MUTED).into();
    Ok(())
}
