//! Shrinks the main window into the corner of the screen on macOS.
use anyhow::{Context, Result};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSFloatingWindowLevel, NSRunningApplication,
    NSView, NSWindow, NSWindowButton, NSWindowLevel, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The styles behind the title bar buttons and the frame that resizes the window.
const CONTROLS: NSWindowStyleMask = NSWindowStyleMask::Closable
    .union(NSWindowStyleMask::Miniaturizable)
    .union(NSWindowStyleMask::Resizable);

/// A window that shrinks into the bottom right corner of its screen for a moment. The methods
/// make the window call back into the application, which must not be updating it. A full screen
/// window keeps its size, because macOS gives it a space of its own.
#[derive(Clone)]
pub struct Docked {
    view: Retained<NSView>,
    window: Retained<NSWindow>,
    /// The application to return to, unless it was this one.
    previous: Option<Retained<NSRunningApplication>>,
    hidden: bool,
    minimized: bool,
    full_screen: bool,
    frame: NSRect,
    minimum: NSSize,
    level: NSWindowLevel,
}
impl Docked {
    /// Notes where the window is, without changing it.
    ///
    /// # Errors
    /// Fails outside the main thread and for a view without a window.
    pub fn new(window: &impl HasWindowHandle) -> Result<Self> {
        let main = MainThreadMarker::new().context("Not on the main thread")?;
        let RawWindowHandle::AppKit(handle) = window
            .window_handle()
            .context("Cannot get native window handle")?
            .as_raw()
        else {
            anyhow::bail!("Expected a macOS window handle");
        };
        // SAFETY: the handle borrows the live view of the window, and this is the main thread.
        let view = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
            .context("The window has no view")?;
        let window = view.window().context("The view has no window")?;
        let application = NSApplication::sharedApplication(main);
        Ok(Self {
            previous: (!application.isActive())
                .then(|| NSWorkspace::sharedWorkspace().frontmostApplication())
                .flatten(),
            hidden: application.isHidden(),
            minimized: window.isMiniaturized(),
            full_screen: window.styleMask().contains(NSWindowStyleMask::FullScreen),
            frame: window.frame(),
            minimum: window.contentMinSize(),
            level: window.level(),
            view,
            window,
        })
    }

    /// Shows the window in the corner, above every other one and with the keyboard focus.
    ///
    /// # Errors
    /// Fails when the window is on no screen.
    pub fn open(&self, width: f32) -> Result<()> {
        if self.full_screen {
            self.window.makeKeyAndOrderFront(None);
            activate();
            return Ok(());
        }
        if self.window.isMiniaturized() {
            self.window.deminiaturize(None);
        }
        // Only the page answers the request.
        self.set_controls(false);
        self.window.setContentMinSize(NSSize::new(1., 1.));
        self.window.setLevel(NSFloatingWindowLevel);
        // The page reports its real height once it is drawn.
        self.fit(width, 300.)?;
        self.window.makeKeyAndOrderFront(None);
        activate();
        Ok(())
    }

    /// Gives the content of the window this size.
    ///
    /// # Errors
    /// Fails when the window is on no screen.
    pub fn fit(&self, width: f32, height: f32) -> Result<()> {
        const MARGIN: f64 = 12.;
        if self.full_screen {
            return Ok(());
        }
        let area = self
            .window
            .screen()
            .context("The window is on no screen")?
            .visibleFrame();
        let content = NSRect::new(
            NSPoint::new(0., 0.),
            NSSize::new(width.into(), height.into()),
        );
        let mut size = self.window.frameRectForContentRect(content).size;
        size.height = size.height.min(area.size.height - 2. * MARGIN);
        // The origin of a screen is its bottom left corner.
        let origin = NSPoint::new(
            area.origin.x + area.size.width - size.width - MARGIN,
            area.origin.y + MARGIN,
        );
        self.window
            .setFrame_display(NSRect::new(origin, size), true);
        Ok(())
    }

    /// Puts the window back where it was, and gives the focus back to the previous application.
    ///
    /// # Errors
    /// Never fails; Windows can refuse the same change.
    pub fn restore(&self) -> Result<()> {
        if !self.full_screen {
            self.set_controls(true);
            self.window.setContentMinSize(self.minimum);
            self.window.setLevel(self.level);
            self.window.setFrame_display(self.frame, true);
        }
        if self.minimized {
            self.window.miniaturize(None);
        } else if self.previous.is_some() && !self.full_screen {
            self.window.orderBack(None);
        }
        if self.hidden
            && let Some(main) = MainThreadMarker::new()
        {
            NSApplication::sharedApplication(main).hide(None);
        }
        if let Some(previous) = &self.previous {
            previous.activateWithOptions(NSApplicationActivationOptions::empty());
        }
        Ok(())
    }

    fn set_controls(&self, on: bool) {
        let mut style = self.window.styleMask();
        style.set(CONTROLS, on);
        self.window.setStyleMask(style);
        for button in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = self.window.standardWindowButton(button) {
                button.setHidden(!on);
            }
        }
        // Changing the style takes the keyboard away from the view.
        self.window.makeFirstResponder(Some(&self.view));
    }
}

fn activate() {
    if let Some(main) = MainThreadMarker::new() {
        // The cooperative replacement leaves the window behind the browser.
        #[expect(deprecated)]
        NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
    }
}
