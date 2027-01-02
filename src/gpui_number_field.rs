//! Whole-number fields: digits only, with − and + buttons and the up and down arrow keys.
use super::*;
use std::{ops::RangeInclusive, rc::Rc};

actions!(harbor_number, [Increment, Decrement]);

const CONTEXT: &str = "HarborNumber";

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", Increment, Some(CONTEXT)),
        KeyBinding::new("down", Decrement, Some(CONTEXT)),
    ]);
}

/// An input that refuses anything but digits.
pub(super) fn digits_input(
    window: &mut Window,
    cx: &mut App,
    label: &'static str,
) -> Entity<InputState> {
    cx.new(|cx| digits_only(InputState::new(window, cx).placeholder(label)))
}

pub(super) fn digits_only(state: InputState) -> InputState {
    state.validate(|text, _| {
        text.bytes().all(|byte| byte.is_ascii_digit()) && text.parse::<u32>().is_ok()
    })
}

/// The value after one step. Going up from an empty field enters `first`; going down leaves it empty.
fn next(text: &str, up: bool, first: u32, range: &RangeInclusive<u32>) -> Option<String> {
    let value = match text.parse::<u32>() {
        Ok(value) if up => value.saturating_add(1),
        Ok(value) => value.saturating_sub(1),
        Err(_) if up && text.is_empty() => first,
        Err(_) => return None,
    };
    let value = value.clamp(*range.start(), *range.end()).to_string();
    (value != text).then_some(value)
}

pub(super) fn number_field(
    label: &'static str,
    state: &Entity<InputState>,
    first: u32,
    range: RangeInclusive<u32>,
    disabled: bool,
) -> impl IntoElement {
    let step = {
        let state = state.clone();
        Rc::new(move |up: bool, window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| {
                if let Some(value) = next(&state.value(), up, first, &range) {
                    state.set_value(value, window, cx);
                }
            });
        })
    };
    let button = |up: bool| {
        let (id, icon, tooltip) = if up {
            ("increase", "icons/plus.svg", tr("Increase"))
        } else {
            ("decrease", "icons/minus.svg", tr("Decrease"))
        };
        let (state, step) = (state.clone(), step.clone());
        icon_button(format!("{id}-{}", state.entity_id()), icon, tooltip)
            .size(px(24.))
            .tab_stop(false)
            .disabled(disabled)
            .on_click(move |_, window, cx| {
                state.update(cx, |state, cx| state.focus(window, cx));
                step(up, window, cx);
            })
    };
    let control = text_input(state)
        .disabled(disabled)
        .suffix(div().flex().child(button(false)).child(button(true)));
    let (up, down) = (step.clone(), step);
    div()
        .key_context(CONTEXT)
        .when(!disabled, |el| {
            el.on_action(move |_: &Increment, window, cx| up(true, window, cx))
                .on_action(move |_: &Decrement, window, cx| down(false, window, cx))
        })
        .child(field_with_input(label, state, control))
}
