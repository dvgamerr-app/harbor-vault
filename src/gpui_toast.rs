//! Bottom-right messages with spring motion, and a short top-center note after a copy.
//!
//! The motion follows the Ding toast library: a circle springs in, opens into a pill, draws its
//! icon, and later folds back into the circle. A toast whose message changes updates in place.
use super::*;
use gpui::{PathBuilder, Pixels, Point, point};
use gpui_component::spinner::Spinner;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::trf;
use std::f32::consts::{PI, TAU};

const SIZE: f32 = 44.;
const EDGE: f32 = 16.;
const GAP: f32 = 8.;
const TEXT_MAX: f32 = 340.;
const LINE_HEIGHT: f32 = 20.;
const CLOSE_SIZE: f32 = 28.;
/// How far below its place a toast starts.
const ENTER: f32 = 84.;
/// Seconds as a circle before opening, folding back, and leaving.
const OPEN_DELAY: f32 = 0.45;
const FOLD: f32 = 0.34;
const LEAVE: f32 = 0.15;
/// Longest time after a change during which an icon or text still moves.
const DRAW: f32 = 1.6;
const DURATION: Duration = Duration::from_secs(5);

/// Seconds a copy note takes to appear, stays in total, and takes to leave.
const COPY_IN: f32 = 0.18;
const COPY_TIME: f32 = 1.6;
const COPY_OUT: f32 = 0.16;

const SURFACE: u32 = 0x0c0c0d;
const TEXT: u32 = 0xfafafa;

const TICK: [(f32, f32); 3] = [(7.9, 12.4), (10.9, 15.4), (16.2, 9.4)];
const CROSS: [[(f32, f32); 2]; 2] = [[(9., 9.), (15., 15.)], [(15., 9.), (9., 15.)]];

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Success,
    Warning,
    Error,
}
impl Tone {
    fn color(self) -> u32 {
        match self {
            Self::Success => 0x4ade80,
            Self::Warning => 0xfbbf24,
            Self::Error => 0xf87171,
        }
    }
    /// Problems stay until dismissed.
    fn duration(self) -> Option<Duration> {
        (self == Self::Success).then_some(DURATION)
    }
    fn dismissible(self) -> bool {
        matches!(self, Self::Warning | Self::Error)
    }
    /// Toasts tell how something ended. A next step, or the user's own cancelling, needs none.
    fn of_status(status: &str) -> Option<Self> {
        let has = |words: &[&str]| words.iter().any(|word| status.contains(word));
        if has(&[
            "expired",
            "discarded",
            "ended",
            "stopped waiting",
            "removed from the server",
        ]) {
            Some(Self::Warning)
        } else if has(&[
            "cancel",
            "declined",
            "Choose",
            "Confirm with",
            "Continue",
            "Enter",
            "Review",
            "aiting",
            "Please wait",
            "No pending",
        ]) {
            None
        } else {
            Some(Self::Success)
        }
    }
}

#[derive(Clone, PartialEq)]
enum Key {
    Status,
    Error,
    /// Shown on the sign-in page after its account was removed.
    SignedOut,
    Notice(String),
}

#[derive(Clone, Copy)]
struct Spring {
    at: f32,
    speed: f32,
    target: f32,
}
impl Spring {
    fn new(at: f32, target: f32) -> Self {
        Self {
            at,
            speed: 0.,
            target,
        }
    }
    fn step(&mut self, stiffness: f32, damping: f32, seconds: f32) {
        let steps = (seconds * 240.).ceil().max(1.);
        let dt = seconds / steps;
        for _ in 0..steps as usize {
            self.speed += (stiffness * (self.target - self.at) - damping * self.speed) * dt;
            self.at += self.speed * dt;
        }
        if self.settled() {
            self.at = self.target;
            self.speed = 0.;
        }
    }
    fn settled(&self) -> bool {
        (self.at - self.target).abs() < 0.1 && self.speed.abs() < 2.
    }
}

struct Toast {
    key: Key,
    tone: Tone,
    text: SharedString,
    /// The message that rolls out after an update.
    previous: Option<SharedString>,
    born: Instant,
    changed: Instant,
    opened: bool,
    kicked: bool,
    closing: Option<Instant>,
    remaining: Option<Duration>,
    text_size: (f32, f32),
    width: Spring,
    height: Spring,
    enter: Spring,
    shake: Spring,
    /// Distance above the bottom edge of the stack.
    offset: Option<Spring>,
}
impl Toast {
    fn new(key: Key, tone: Tone, text: String, now: Instant) -> Self {
        Self {
            key,
            tone,
            text: text.into(),
            previous: None,
            born: now,
            changed: now,
            opened: false,
            kicked: false,
            closing: None,
            remaining: tone.duration(),
            text_size: (0., 0.),
            width: Spring::new(SIZE, SIZE),
            height: Spring::new(SIZE, SIZE),
            enter: Spring::new(ENTER, 0.),
            shake: Spring::new(0., 0.),
            offset: None,
        }
    }

    fn full_size(&self) -> (f32, f32) {
        let close = if self.tone.dismissible() {
            CLOSE_SIZE + 4.
        } else {
            0.
        };
        (
            SIZE + self.text_size.0 + EDGE + close,
            (self.text_size.1 + SIZE - LINE_HEIGHT).max(SIZE),
        )
    }

    /// Seconds since this message's icon began to draw; negative before that.
    fn icon_age(&self, now: Instant) -> f32 {
        let delay = if self.changed == self.born {
            0.55
        } else {
            0.05
        };
        seconds(self.changed, now) - delay
    }

    fn close(&mut self, now: Instant) {
        if self.closing.is_none() {
            self.closing = Some(now);
            if self.opened {
                // A small swell before it folds.
                self.width.speed = 320.;
            }
        }
    }

    fn gone(&self, now: Instant) -> bool {
        self.closing
            .is_some_and(|start| seconds(start, now) > FOLD + LEAVE)
    }

    fn moving(&self, now: Instant) -> bool {
        self.closing.is_some()
            || !self.opened
            || seconds(self.changed, now) < DRAW
            || [self.width, self.height, self.enter, self.shake]
                .iter()
                .chain(&self.offset)
                .any(|spring| !spring.settled())
    }

    fn tick(&mut self, now: Instant, dt: f32) {
        if self.closing.is_some() {
            self.width.target = SIZE;
            self.height.target = SIZE;
            self.width.step(380., 36., dt);
            self.height.step(380., 36., dt);
        } else {
            if !self.opened && seconds(self.born, now) >= OPEN_DELAY {
                self.opened = true;
                // The circle squeezes before it opens.
                self.width.speed = -260.;
            }
            if self.opened {
                (self.width.target, self.height.target) = self.full_size();
            }
            self.width.step(340., 27., dt);
            self.height.step(340., 27., dt);
            if !self.kicked && self.opened && self.icon_age(now) > 0.3 {
                self.kicked = true;
                match self.tone {
                    Tone::Error => self.shake.speed = 380.,
                    Tone::Warning => self.enter.speed = -200.,
                    _ => {}
                }
            }
        }
        self.enter.step(320., 26., dt);
        self.shake.step(520., 13., dt);
        if let Some(offset) = &mut self.offset {
            offset.step(400., 36., dt);
        }
    }
}

fn seconds(from: Instant, to: Instant) -> f32 {
    to.saturating_duration_since(from).as_secs_f32()
}

/// Progress of a movement that starts at `start` and lasts `length` seconds, eased out.
fn ease(age: f32, start: f32, length: f32) -> f32 {
    1. - (1. - ((age - start) / length).clamp(0., 1.)).powi(3)
}

#[derive(Default)]
pub(super) struct Toasts {
    list: Vec<Toast>,
    /// Notices closed by the user; each returns only after its cause went away.
    dismissed: Vec<String>,
    hovered: bool,
    ticked: Option<Instant>,
    wake: Option<Task<()>>,
    copied: Option<(&'static str, Instant)>,
}
impl Toasts {
    /// Confirms a copy at the top center instead of in a toast.
    pub(super) fn copied(&mut self, text: &'static str) {
        self.copied = Some((text, Instant::now()));
    }

    fn live(&mut self, key: &Key) -> Option<&mut Toast> {
        self.list
            .iter_mut()
            .find(|toast| toast.key == *key && toast.closing.is_none())
    }

    fn show(&mut self, key: Key, tone: Tone, text: &str, now: Instant) {
        let source = text;
        let text = &*tr_message(text);
        let shown = self
            .live(&key)
            .is_some_and(|toast| toast.tone == tone && toast.text.as_ref() == text);
        if !shown {
            let level = if matches!(tone, Tone::Error) {
                Level::Error
            } else {
                Level::Info
            };
            diagnostics::record(level, "message", source);
        }
        let Some(toast) = self.live(&key) else {
            self.list.push(Toast::new(key, tone, text.to_owned(), now));
            return;
        };
        if toast.tone == tone && toast.text.as_ref() == text {
            return;
        }
        toast.tone = tone;
        toast.previous = Some(std::mem::replace(&mut toast.text, text.to_owned().into()));
        toast.changed = now;
        toast.kicked = false;
        toast.text_size = (0., 0.);
        toast.remaining = tone.duration();
    }

    fn hide(&mut self, key: &Key, now: Instant) {
        if let Some(toast) = self.live(key) {
            toast.close(now);
        }
    }

    fn tick(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.ticked.replace(now).unwrap_or(now));
        // A stalled or hidden window must not make the springs jump.
        let dt = elapsed.as_secs_f32().min(0.05);
        self.list.retain(|toast| !toast.gone(now));
        if self.list.is_empty() {
            self.hovered = false;
        }
        for toast in &mut self.list {
            if !self.hovered
                && toast.closing.is_none()
                && let Some(remaining) = &mut toast.remaining
            {
                *remaining = remaining.saturating_sub(elapsed);
                if remaining.is_zero() {
                    toast.close(now);
                }
            }
            toast.tick(now, dt);
        }
        // The newest message sits next to the window edge.
        let mut above = 0.;
        for toast in self.list.iter_mut().rev() {
            toast
                .offset
                .get_or_insert_with(|| Spring::new(above, above))
                .target = above;
            if toast.closing.is_none() {
                above += toast.height.target + GAP;
            }
        }
    }
}

/// What the running operation is called, or `None` for quiet background work.
fn job_label(kind: JobKind) -> Option<&'static str> {
    Some(match kind {
        JobKind::BackgroundSync | JobKind::UploadOwnershipEvents => return None,
        #[cfg(target_os = "windows")]
        JobKind::SharedApply => return None,
        #[cfg(target_os = "windows")]
        JobKind::Passkey => tr("Using passkey…"),
        JobKind::Sync => tr("Syncing…"),
        JobKind::Save | JobKind::SaveFolder | JobKind::SaveSend | JobKind::BackupFolder => {
            tr("Saving…")
        }
        JobKind::UploadAttachment | JobKind::FileSend => tr("Uploading…"),
        JobKind::DownloadAttachment => tr("Downloading…"),
        JobKind::SwitchAccount => tr("Switching account…"),
        _ => tr("Working…"),
    })
}

/// A lost connection in one sentence instead of every layer's own message.
pub(super) fn error_text(error: &anyhow::Error) -> String {
    let offline = error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<reqwest::Error>())
        .any(|cause| cause.is_connect() || cause.is_timeout());
    if !offline {
        return format!("{error:#}");
    }
    if error
        .chain()
        .next()
        .is_some_and(|top| top.is::<reqwest::Error>())
    {
        tr("No response from the server. Check your connection and the server address.").into()
    } else if error.to_string().starts_with("Cannot reach") {
        error.to_string()
    } else {
        let text = error.to_string();
        trf!(
            "{}. No response from the server.",
            text.trim_end_matches('.')
        )
    }
}

impl VaultUi {
    fn running_label(&self) -> Option<&'static str> {
        self.job.as_ref().and_then(|job| job_label(job.kind))
    }

    pub(super) fn announce_sign_out(&mut self) {
        self.toasts.show(
            Key::SignedOut,
            Tone::Success,
            tr("Signed out. Saved account removed from this device."),
            Instant::now(),
        );
    }

    /// The running operation, for the page header.
    pub(super) fn activity(&self) -> Option<impl IntoElement + use<>> {
        let label = self.running_label()?;
        let text = if self.status.is_empty() {
            label.into()
        } else {
            tr_message(&self.status)
        };
        Some(
            div()
                .flex_none()
                .max_w(px(320.))
                .flex()
                .items_center()
                .gap(px(design::SPACE_2))
                .text_size(px(design::FONT_LABEL))
                .text_color(rgb(MUTED))
                .child(Spinner::new().color(rgb(design::BRAND).into()))
                .child(div().min_w_0().truncate().child(text)),
        )
    }

    /// Moves the current messages into toasts. Sign-in pages keep their status beside the form.
    pub(super) fn sync_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dialog = window.has_active_dialog(cx);
        let mut notices = self.notice_texts();
        if self.opened {
            notices.extend(self.vault_directory.view_notice.map(str::to_owned));
        } else {
            // Nothing from the closed vault may stay on the sign-in pages.
            self.toasts.list.retain(|toast| match &toast.key {
                Key::Status => false,
                Key::Error | Key::SignedOut => true,
                Key::Notice(text) => notices.contains(text),
            });
            self.toasts.copied = None;
        }
        // While an operation runs, the page header shows its status.
        if self.opened && self.running_label().is_none() && !self.status.is_empty() {
            let status = std::mem::take(&mut self.status);
            if let Some(tone) = Tone::of_status(&status) {
                self.toasts.show(Key::Status, tone, &status, now);
            } else {
                self.toasts.hide(&Key::Status, now);
            }
            if let Some(toast) = self.toasts.live(&Key::Status)
                && toast.changed != now
            {
                // The same message again nudges its toast and restarts the time.
                toast.enter.speed = -240.;
                toast.remaining = toast.tone.duration();
            }
        }
        // Dialogs show errors beside their fields.
        if self.error.is_empty() || dialog {
            self.toasts.hide(&Key::Error, now);
        } else {
            self.toasts.show(Key::Error, Tone::Error, &self.error, now);
        }
        self.toasts.dismissed.retain(|text| notices.contains(text));
        for toast in &mut self.toasts.list {
            if matches!(&toast.key, Key::Notice(text) if !notices.contains(text)) {
                toast.close(now);
            }
        }
        for text in notices {
            if !self.toasts.dismissed.contains(&text) {
                self.toasts
                    .show(Key::Notice(text.clone()), Tone::Warning, &text, now);
            }
        }
        for toast in &mut self.toasts.list {
            if toast.text_size.0 == 0. {
                toast.text_size = measure(&toast.text, window);
            }
        }
        self.toasts.tick(now);
        self.toasts
            .copied
            .take_if(|(_, at)| seconds(*at, now) >= COPY_TIME);
        let copied = self.toasts.copied.map(|(_, at)| seconds(at, now));
        if copied.is_some_and(|age| age < COPY_IN || age >= COPY_TIME - COPY_OUT)
            || self.toasts.list.iter().any(|toast| toast.moving(now))
        {
            self.toasts.wake = None;
            window.request_animation_frame();
        } else {
            let next = self
                .toasts
                .list
                .iter()
                .filter_map(|toast| toast.remaining)
                .min()
                .filter(|_| !self.toasts.hovered)
                .into_iter()
                .chain(copied.map(|age| Duration::from_secs_f32(COPY_TIME - COPY_OUT - age)))
                .min();
            self.toasts.wake = next.map(|after| {
                cx.spawn(async move |weak, cx| {
                    Timer::after(after).await;
                    // The window may have closed meanwhile.
                    let _ = weak.update(cx, |_, cx| cx.notify());
                })
            });
        }
    }

    fn dismiss_toast(&mut self, key: &Key, cx: &mut Context<Self>) {
        match key {
            Key::Error => self.error.clear(),
            Key::Notice(text) => self.toasts.dismissed.push(text.clone()),
            Key::Status | Key::SignedOut => {}
        }
        self.toasts.hide(key, Instant::now());
        // The dismissed toast folds away under the pointer without reporting that it left.
        self.toasts.hovered = false;
        cx.notify();
    }

    pub(super) fn copy_note(&self) -> Option<impl IntoElement + use<>> {
        let (text, at) = self.toasts.copied?;
        let age = seconds(at, Instant::now());
        let shown = ease(age, 0., COPY_IN) * (1. - ease(age, COPY_TIME - COPY_OUT, COPY_OUT));
        Some(
            div()
                .absolute()
                .top(px(EDGE - 12. * (1. - shown)))
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .opacity(shown)
                .child(
                    div()
                        .h(px(32.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded_full()
                        .bg(rgb(SURFACE))
                        .border_1()
                        .border_color(gpui::rgba(0xffffff1a))
                        .shadow_md()
                        .text_color(rgb(TEXT))
                        .child(
                            gpui_component::Icon::new(gpui_component::IconName::Check)
                                .size(px(14.))
                                .text_color(rgb(Tone::Success.color())),
                        )
                        .child(text),
                ),
        )
    }

    pub(super) fn toast_layer(&self, lift: f32, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let now = Instant::now();
        self.toasts
            .list
            .iter()
            .enumerate()
            .map(|(index, toast)| {
                let arrived = (1. - toast.enter.at / ENTER).clamp(0., 1.);
                let left = toast
                    .closing
                    .map_or(0., |start| ease(seconds(start, now), FOLD, LEAVE));
                let scale = (0.5 + 0.5 * arrived) * (1. - 0.08 * left);
                let opacity = (arrived * 2.).min(1.) * (1. - left);
                let (width, height) = (toast.width.at.max(SIZE * 0.7), toast.height.at);
                let (text_width, text_height) = toast.text_size;
                let shown = ((width - SIZE) / (toast.full_size().0 - SIZE)).clamp(0., 1.);
                let text_opacity = (1.5 * shown - 0.25).clamp(0., 1.);
                let changed = seconds(toast.changed, now);
                let rolled = if toast.previous.is_some() {
                    ease(changed, 0.1, 0.38)
                } else {
                    1.
                };
                let bottom = EDGE + lift + toast.offset.map_or(0., |offset| offset.at)
                    - toast.enter.at
                    - 12. * left
                    + height * (1. - scale) / 2.;
                let line = |text: SharedString, shift: f32, opacity: f32| {
                    div()
                        .absolute()
                        .left(px(SIZE - 12. * (1. - shown)))
                        .top(px((height - text_height) / 2. + shift))
                        .w(px(text_width))
                        .opacity(opacity)
                        .child(text)
                };
                let key = toast.key.clone();
                let close_key = toast.key.clone();
                let (tone, icon_age) = (toast.tone, toast.icon_age(now));
                div()
                    .id(("toast", index))
                    .occlude()
                    .absolute()
                    .right(px(EDGE - toast.shake.at + width * (1. - scale) / 2.))
                    .bottom(px(bottom))
                    .w(px(width * scale))
                    .h(px(height * scale))
                    .rounded(px(SIZE / 2.))
                    .overflow_hidden()
                    .bg(rgb(SURFACE))
                    .border_1()
                    .border_color(gpui::rgba(0xffffff1a))
                    .shadow_lg()
                    .opacity(opacity)
                    .text_size(px(design::FONT_BODY))
                    .line_height(px(LINE_HEIGHT))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(rgb(TEXT))
                    .child(
                        gpui::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                paint_icon(bounds.center(), scale, tone, icon_age, window);
                            },
                        )
                        .absolute()
                        .left(px(-1.))
                        .top(px((height * scale - SIZE * scale) / 2. - 1.))
                        .size(px(SIZE * scale)),
                    )
                    .when_some(
                        toast.previous.clone().filter(|_| changed < 0.18),
                        |el, text| {
                            let out = (changed / 0.18).min(1.);
                            el.child(
                                line(text, -12. * out, text_opacity * (1. - out))
                                    .whitespace_nowrap(),
                            )
                        },
                    )
                    .child(line(
                        toast.text.clone(),
                        12. * (1. - rolled),
                        text_opacity * rolled,
                    ))
                    .when(toast.tone.dismissible(), |el| {
                        el.child(
                            div()
                                .id("dismiss")
                                .absolute()
                                .right(px(8.))
                                .top(px((height - CLOSE_SIZE) / 2. - 1.))
                                .size(px(CLOSE_SIZE))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .opacity(text_opacity)
                                .hover(|style| style.bg(gpui::rgba(0xffffff24)))
                                .child(
                                    gpui_component::Icon::default()
                                        .path("icons/close.svg")
                                        .size(px(14.))
                                        .text_color(rgb(TEXT)),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dismiss_toast(&close_key, cx);
                                })),
                        )
                    })
                    .when(!toast.tone.dismissible(), |el| {
                        el.on_click(cx.listener(move |this, _, _, cx| {
                            this.dismiss_toast(&key, cx);
                        }))
                    })
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        // Count the time before the pause, not the time during it.
                        this.toasts.tick(Instant::now());
                        this.toasts.hovered = *hovered;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }
}

/// The size of a text at 100%.
fn measure(text: &SharedString, window: &Window) -> (f32, f32) {
    let zoom = harbor_vault::look::zoom();
    let mut run = window.text_style().to_run(text.len());
    run.font.weight = gpui::FontWeight::MEDIUM;
    let lines = match window.text_system().shape_text(
        text.clone(),
        px(design::FONT_BODY),
        &[run],
        Some(px(TEXT_MAX)),
        None,
    ) {
        Ok(lines) => lines,
        Err(_) => return (TEXT_MAX, LINE_HEIGHT),
    };
    lines.iter().fold((1., 0.), |(width, height), line| {
        let size = line.size(px(LINE_HEIGHT));
        (
            f32::max(width, (f32::from(size.width) / zoom).ceil() + 1.),
            height + f32::from(size.height) / zoom,
        )
    })
}

/// Draws one 24-unit icon at 22 px, `age` seconds after its strokes began.
fn paint_icon(center: Point<Pixels>, scale: f32, tone: Tone, age: f32, window: &mut Window) {
    let color = rgb(tone.color());
    let pulse = if tone == Tone::Success {
        1. + 0.14 * (((age - 0.25) / 0.45).clamp(0., 1.) * PI).sin()
    } else {
        1.
    };
    let sway = if tone == Tone::Error && (0.3..0.72).contains(&age) {
        2.5 * ((age - 0.3) / 0.42 * 2. * TAU).sin() * (1. - (age - 0.3) / 0.42)
    } else {
        0.
    };
    let unit = 22. / 24. * scale * pulse;
    let place = |x: f32, y: f32| {
        point(
            center.x + px((x - 12. + sway) * unit),
            center.y + px((y - 12.) * unit),
        )
    };
    let mut stroke = |points: &[(f32, f32)], part: f32, width: f32, alpha: f32| {
        let total: f32 = points
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .sum();
        let mut left = total * part;
        if left <= 0.01 {
            return;
        }
        // GPUI strokes have flat ends, so a dot rounds each corner and end.
        let dot = |at: Point<Pixels>, window: &mut Window| {
            let size = px(width * unit);
            let bounds = Bounds::centered_at(at, gpui::size(size, size));
            window.paint_quad(
                gpui::fill(bounds, gpui::Rgba { a: alpha, ..color }).corner_radii(size / 2.),
            );
        };
        let rounded = points.len() < 4;
        let mut path = PathBuilder::stroke(px(width * unit));
        let start = place(points[0].0, points[0].1);
        path.move_to(start);
        if part < 1. || rounded {
            dot(start, window);
        }
        for pair in points.windows(2) {
            let length = distance(pair[0], pair[1]);
            let part = (left / length).min(1.);
            let end = place(
                pair[0].0 + (pair[1].0 - pair[0].0) * part,
                pair[0].1 + (pair[1].1 - pair[0].1) * part,
            );
            path.line_to(end);
            left -= length;
            if rounded || left <= 0. {
                dot(end, window);
            }
            if left <= 0. {
                break;
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, gpui::Rgba { a: alpha, ..color });
        }
    };
    stroke(&ring(9.), ease(age, 0., 0.5), 2.2, 1.);
    match tone {
        Tone::Success => {
            stroke(&TICK, ease(age, 0.1, 0.35), 2.2, 1.);
            let ripple = ((age - 0.25) / 0.7).clamp(0., 1.);
            if ripple > 0. && ripple < 1. {
                stroke(
                    &ring(9. * (1. + 0.9 * ripple)),
                    1.,
                    1.5,
                    0.55 * (1. - ripple),
                );
            }
        }
        Tone::Error => {
            stroke(&CROSS[0], ease(age, 0.1, 0.25), 2.2, 1.);
            stroke(&CROSS[1], ease(age, 0.22, 0.25), 2.2, 1.);
        }
        Tone::Warning => {
            let drop = ease(age, 0., 0.5);
            let up = 5. * (1. - drop);
            stroke(&[(12., 7.6 - up), (12., 12.8 - up)], 1., 2.2, drop);
            stroke(
                &[(12., 16.2), (12., 16.25)],
                1.,
                2.6 * ease(age, 0.16, 0.38),
                1.,
            );
        }
    }
}

/// A circle around the icon center, clockwise from the top.
fn ring(radius: f32) -> Vec<(f32, f32)> {
    (0..=48)
        .map(|step| {
            let angle = step as f32 / 48. * TAU;
            (12. + radius * angle.sin(), 12. - radius * angle.cos())
        })
        .collect()
}

fn distance(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}
