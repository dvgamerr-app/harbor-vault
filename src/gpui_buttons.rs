//! The buttons of the app. Every labelled or icon button is one of these, so size, colour and the
//! disabled look stay the same on every page.
//!
//! | Button | Use |
//! |---|---|
//! | [`primary_action`] | the main action, one per area |
//! | [`action`] | any other action, including Cancel |
//! | [`danger_action`] | the step that deletes or discards |
//! | [`danger_outline`] | opens the confirmation for such a step |
//! | [`text_link`] | navigation and optional paths |
//! | [`icon_button`] | in rows and fields; [`toolbar_icon`] in headers |
//! | [`segment`] | one choice inside [`segments`] |
use super::*;
use gpui_component::{Icon, Selectable, dialog::Dialog, menu::DropdownMenu};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Primary,
    Secondary,
    Danger,
    DangerOutline,
    /// No fill until hovered.
    Plain,
    Link,
    /// On the dark sidebar.
    Nav,
}

/// A button whose content keeps its colour. The component library turns inherited text red on
/// hover, so the colour is set on the content and not on the button.
#[derive(IntoElement)]
pub(super) struct AppButton {
    button: Button,
    look: Look,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    icon_size: f32,
    trailing_icon: Option<&'static str>,
    tint: Option<u32>,
    disabled: bool,
    children: Vec<gpui::AnyElement>,
}

impl AppButton {
    pub(super) fn new(id: impl Into<gpui::ElementId>, look: Look) -> Self {
        let button = Button::new(id)
            .h(px(design::CONTROL_HEIGHT))
            .text_size(px(design::FONT_BODY));
        Self {
            button: match look {
                Look::Primary => button.primary(),
                Look::Secondary => button.outline(),
                Look::Danger => button.danger(),
                Look::DangerOutline => button.danger().outline(),
                Look::Plain => button.ghost(),
                Look::Link => button.text().px_0(),
                Look::Nav => button.ghost(),
            },
            look,
            label: None,
            icon: None,
            icon_size: 16.,
            trailing_icon: None,
            tint: None,
            disabled: false,
            children: Vec::new(),
        }
    }

    pub(super) fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// An icon before the label, or alone.
    pub(super) fn icon(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }

    pub(super) fn trailing_icon(mut self, path: &'static str) -> Self {
        self.trailing_icon = Some(path);
        self
    }

    pub(super) fn tint(mut self, color: u32) -> Self {
        self.tint = Some(color);
        self
    }

    /// The height for table rows and cards.
    pub(super) fn compact(self) -> Self {
        self.h(px(design::ROW_CONTROL_HEIGHT))
            .px(px(design::SPACE_3))
    }

    pub(super) fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.button = self.button.tooltip(tooltip);
        self
    }

    pub(super) fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.button = self.button.tab_stop(tab_stop);
        self
    }

    pub(super) fn loading(mut self, loading: bool) -> Self {
        self.button = self.button.loading(loading);
        self
    }

    pub(super) fn on_click(
        mut self,
        handler: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.button = self.button.on_click(handler);
        self
    }

    fn color(&self) -> u32 {
        if self.disabled {
            return design::DISABLED;
        }
        self.tint.unwrap_or(match self.look {
            Look::Primary | Look::Danger | Look::Nav => 0xffffff,
            Look::Secondary | Look::Plain => design::BODY,
            Look::DangerOutline => design::DANGER,
            Look::Link => design::BRAND,
        })
    }
}

impl Styled for AppButton {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.button.style()
    }
}
impl ParentElement for AppButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(elements)
    }
}
impl InteractiveElement for AppButton {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.button.interactivity()
    }
}
impl Disableable for AppButton {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl Selectable for AppButton {
    fn selected(mut self, selected: bool) -> Self {
        self.button = self.button.selected(selected);
        self
    }
    fn is_selected(&self) -> bool {
        self.button.is_selected()
    }
}
impl DropdownMenu for AppButton {}

impl RenderOnce for AppButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = rgb(self.color());
        let size = px(self.icon_size);
        let content = div()
            .flex()
            .items_center()
            .gap(px(design::SPACE_2))
            .text_color(color)
            .whitespace_nowrap()
            .children(self.icon.map(|path| Icon::default().path(path).size(size)))
            .children(self.label)
            .children(
                self.trailing_icon
                    .map(|path| Icon::default().path(path).size(px(12.))),
            )
            .children(self.children);
        let button = match self.look {
            Look::Nav => self.button.custom(nav_style(cx)),
            // The library's ghost button turns gray on hover.
            Look::Plain => self.button.custom(
                ButtonCustomVariant::new(cx)
                    .hover(rgb(design::HOVER).into())
                    .active(rgb(design::PRESSED).into()),
            ),
            _ => self.button,
        };
        button.disabled(self.disabled).child(content)
    }
}

pub(super) fn action(id: impl Into<SharedString>, label: impl Into<SharedString>) -> AppButton {
    AppButton::new(id.into(), Look::Secondary).label(label)
}

pub(super) fn primary_action(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> AppButton {
    AppButton::new(id.into(), Look::Primary).label(label)
}

pub(super) fn danger_action(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> AppButton {
    AppButton::new(id.into(), Look::Danger).label(label)
}

pub(super) fn danger_outline(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> AppButton {
    AppButton::new(id.into(), Look::DangerOutline).label(label)
}

/// The confirming button of a dialog: red when the step deletes or discards.
pub(super) fn confirm_action(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    danger: bool,
) -> AppButton {
    if danger {
        danger_action(id, label)
    } else {
        primary_action(id, label)
    }
}

pub(super) fn text_link(id: impl Into<SharedString>, label: impl Into<SharedString>) -> AppButton {
    AppButton::new(id.into(), Look::Link)
        .h(px(design::ROW_CONTROL_HEIGHT))
        .label(label)
}

pub(super) fn icon_button(
    id: impl Into<SharedString>,
    icon: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
) -> AppButton {
    AppButton::new(id.into(), Look::Plain)
        .icon(icon)
        .size(px(design::ROW_CONTROL_HEIGHT))
        .px_0()
        .tooltip(tooltip)
}

pub(super) fn toolbar_icon(
    id: impl Into<SharedString>,
    icon: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
) -> AppButton {
    icon_button(id, icon, tooltip).size(px(design::CONTROL_HEIGHT))
}

pub(super) fn visibility_button(
    id: SharedString,
    visible: bool,
    disabled: bool,
    tooltip: SharedString,
) -> AppButton {
    icon_button(
        id,
        if visible {
            "icons/eye-off.svg"
        } else {
            "icons/eye.svg"
        },
        tooltip,
    )
    .disabled(disabled)
}

/// The track that holds [`segment`]s; it is as tall as a button.
pub(super) fn segments() -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .h(px(design::CONTROL_HEIGHT))
        .items_center()
        .p(px(3.))
        .gap(px(2.))
        .rounded(px(design::CONTROL_RADIUS))
        .bg(rgb(design::BACKGROUND))
        .border_1()
        .border_color(rgb(LINE))
}

pub(super) fn segment(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool,
) -> AppButton {
    AppButton::new(id.into(), Look::Plain)
        .label(label)
        .h(px(design::ROW_CONTROL_HEIGHT))
        .rounded(px(6.))
        .when(selected, |button| {
            button.tint(design::BRAND).bg(surface()).shadow_sm()
        })
}

type Answer = Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App) -> bool>;
type Closed = Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>;

/// A dialog with Cancel and a confirming button. The library draws its own, smaller buttons.
pub(super) struct Question {
    dialog: Dialog,
    ok: SharedString,
    cancel: SharedString,
    danger: bool,
    on_ok: Option<Answer>,
    on_cancel: Answer,
    on_close: Closed,
}

pub(super) trait Ask {
    fn ask(self, ok: &'static str, cancel: &'static str, danger: bool) -> Question;
}
impl Ask for Dialog {
    fn ask(self, ok: &'static str, cancel: &'static str, danger: bool) -> Question {
        Question {
            dialog: self.overlay_closable(false).close_button(false),
            ok: ok.into(),
            cancel: cancel.into(),
            danger,
            on_ok: None,
            on_cancel: Rc::new(|_, _, _| true),
            on_close: Rc::new(|_, _, _| {}),
        }
    }
}
impl Question {
    pub(super) fn on_ok(
        mut self,
        answer: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_ok = Some(Rc::new(answer));
        self
    }
    pub(super) fn on_cancel(
        mut self,
        answer: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_cancel = Rc::new(answer);
        self
    }
    pub(super) fn on_close(
        mut self,
        closed: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Rc::new(closed);
        self
    }
    pub(super) fn dialog(self) -> Dialog {
        let on_ok = self.on_ok.expect("A question needs an answer");
        let (on_cancel, on_close) = (self.on_cancel, self.on_close);
        let (ok, cancel, danger) = (self.ok, self.cancel, self.danger);
        // The library runs these for Escape; the footer runs them for a click.
        let (key_cancel, key_close) = (on_cancel.clone(), on_close.clone());
        self.dialog
            // Enter would confirm even with Cancel focused; it only presses the focused button.
            .on_ok(|_, _, _| false)
            .on_cancel(move |event, window, cx| key_cancel(event, window, cx))
            .on_close(move |event, window, cx| key_close(event, window, cx))
            .footer(move |_, _, _, _| {
                let click = |answer: &Answer| {
                    let (answer, closed) = (answer.clone(), on_close.clone());
                    move |event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        if answer(event, window, cx) {
                            closed(event, window, cx);
                            window.close_dialog(cx);
                        }
                    }
                };
                vec![
                    action("cancel", cancel.clone()).on_click(click(&on_cancel)),
                    confirm_action("ok", ok.clone(), danger).on_click(click(&on_ok)),
                ]
            })
    }
}
