//! Native Windows placement and restoration of the main GPUI window.
use crate::window_state::{self, Geometry, Monitor, WindowState};
use anyhow::{Context, Result, ensure};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{io, mem, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
    Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MONITORINFOEXW, MonitorFromWindow,
    },
    UI::HiDpi::GetDpiForWindow,
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW,
        GetWindowPlacement, GetWindowRect, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic,
        IsWindowVisible, IsZoomed, MONITORINFOF_PRIMARY, SW_HIDE, SW_SHOW, SW_SHOWMAXIMIZED,
        SW_SHOWMINIMIZED, SW_SHOWMINNOACTIVE, SW_SHOWNORMAL, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
        SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT,
        WPF_RESTORETOMAXIMIZED, WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
        WS_THICKFRAME,
    },
};

#[derive(Default)]
struct MonitorList {
    monitors: Vec<MONITORINFOEXW>,
    error: Option<io::Error>,
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> i32 {
    // SAFETY: EnumDisplayMonitors calls synchronously with our live, exclusive MonitorList.
    let state = unsafe { &mut *(data as *mut MonitorList) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: info is writable and its size identifies the extended monitor structure.
    if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) } == 0 {
        state.error = Some(io::Error::last_os_error());
        return 0;
    }
    state.monitors.push(info);
    1
}

/// The Win32 handle of a window.
///
/// # Errors
/// Fails for a window that Windows does not own.
pub fn native_handle(window: &impl HasWindowHandle) -> Result<*mut std::ffi::c_void> {
    let handle = window
        .window_handle()
        .context("Cannot get native window handle")?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        anyhow::bail!("Expected a Windows window handle");
    };
    Ok(handle.hwnd.get() as *mut std::ffi::c_void)
}

fn is_on_top(hwnd: HWND) -> bool {
    // SAFETY: the call tolerates a stale handle.
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

/// Keeps the window above the others, or stops that. It sends messages to the window, so the
/// thread of the window must not be handling one.
///
/// # Errors
/// Fails when Windows refuses the change.
pub fn keep_on_top(window: usize, on: bool) -> Result<()> {
    let order = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: the call tolerates a stale handle.
    if unsafe { SetWindowPos(window as HWND, order, 0, 0, 0, 0, flags) } == 0 {
        return Err(io::Error::last_os_error()).context("Cannot change the window order");
    }
    Ok(())
}

/// Draws the title bar in the theme of the app.
///
/// # Errors
/// Fails when Windows refuses the change.
pub fn darken_title_bar(window: usize, dark: bool) -> Result<()> {
    let value = i32::from(dark);
    // SAFETY: the value is a live BOOL of the stated size, and a stale handle is tolerated.
    let result = unsafe {
        DwmSetWindowAttribute(
            window as HWND,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const value).cast(),
            mem::size_of::<i32>() as u32,
        )
    };
    ensure!(result >= 0, "Cannot change the title bar: {result:#x}");
    Ok(())
}

/// The buttons in the title bar and the frame that resizes the window.
const CONTROLS: u32 = WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME;

/// A window that shrinks into the bottom right corner of its display for a moment. The methods
/// send messages to the window, so its thread must not be handling one.
#[derive(Clone)]
pub struct Docked {
    window: usize,
    foreground: usize,
    hidden: bool,
    rect: RECT,
    placement: WINDOWPLACEMENT,
    on_top: bool,
}
impl Docked {
    /// Notes where the window is, without changing it.
    ///
    /// # Errors
    /// Fails when Windows cannot describe the window.
    pub fn new(window: &impl HasWindowHandle) -> Result<Self> {
        let hwnd = native_handle(window)?;
        let mut rect = RECT::default();
        let mut placement = WINDOWPLACEMENT {
            length: mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: the handle belongs to the live window and both outputs are writable.
        unsafe {
            if GetWindowRect(hwnd, &mut rect) == 0 || GetWindowPlacement(hwnd, &mut placement) == 0
            {
                return Err(io::Error::last_os_error()).context("Cannot inspect window placement");
            }
            Ok(Self {
                window: hwnd as usize,
                foreground: GetForegroundWindow() as usize,
                hidden: IsWindowVisible(hwnd) == 0,
                rect,
                placement,
                on_top: is_on_top(hwnd),
            })
        }
    }

    /// Shows the window in the corner, above every other one and with the keyboard focus.
    ///
    /// # Errors
    /// Fails when Windows refuses the change.
    pub fn open(&self, width: f32) -> Result<()> {
        let hwnd = self.window as HWND;
        // SAFETY: these calls tolerate a stale handle.
        unsafe {
            if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            // Only the page answers the request.
            set_controls(hwnd, false);
            // The page reports its real height once it is drawn.
            self.fit(width, 300.)?;
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
        Ok(())
    }

    /// Gives the content of the window this size.
    ///
    /// # Errors
    /// Fails when Windows refuses the change.
    pub fn fit(&self, width: f32, height: f32) -> Result<()> {
        const MARGIN: f32 = 12.;
        let hwnd = self.window as HWND;
        let mut info = MONITORINFO {
            cbSize: mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut outer, mut inner) = (RECT::default(), RECT::default());
        // SAFETY: the calls tolerate a stale handle and every output is writable.
        unsafe {
            if IsIconic(hwnd) != 0 {
                return Ok(());
            }
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0
                || GetWindowRect(hwnd, &mut outer) == 0
                || GetClientRect(hwnd, &mut inner) == 0
            {
                return Err(io::Error::last_os_error()).context("Cannot inspect the window");
            }
            let area = info.rcWork;
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            let pixels = |size: f32| (size * scale).ceil() as i32;
            let width = pixels(width) + (outer.right - outer.left) - inner.right;
            let height = (pixels(height) + (outer.bottom - outer.top) - inner.bottom)
                .min(area.bottom - area.top - pixels(2. * MARGIN));
            // Without SWP_NOSENDCHANGING the window keeps its minimum size.
            if SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                area.right - width - pixels(MARGIN),
                area.bottom - height - pixels(MARGIN),
                width,
                height,
                SWP_NOACTIVATE | SWP_NOSENDCHANGING,
            ) == 0
            {
                return Err(io::Error::last_os_error()).context("Cannot move the window");
            }
        }
        Ok(())
    }

    /// Puts the window back where it was, and gives the focus back to the previous window.
    ///
    /// # Errors
    /// Fails when Windows refuses the change.
    pub fn restore(&self) -> Result<()> {
        let hwnd = self.window as HWND;
        let mut placement = self.placement;
        let maximized = placement.showCmd == SW_SHOWMAXIMIZED as u32;
        let covered = self.foreground != self.window;
        // SAFETY: these calls tolerate stale handles, and the placement came from Windows.
        unsafe {
            // Shortcuts still minimize or maximize the small window.
            let minimized = placement.showCmd == SW_SHOWMINIMIZED as u32 || IsIconic(hwnd) != 0;
            if self.hidden {
                ShowWindow(hwnd, SW_HIDE);
            } else if IsZoomed(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            set_controls(hwnd, true);
            let order = if self.on_top {
                HWND_TOPMOST
            } else if covered {
                HWND_BOTTOM
            } else {
                HWND_NOTOPMOST
            };
            let RECT {
                left,
                top,
                right,
                bottom,
            } = self.rect;
            let flags = if maximized || minimized {
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE
            } else {
                SWP_NOACTIVATE
            };
            if SetWindowPos(hwnd, order, left, top, right - left, bottom - top, flags) == 0 {
                return Err(io::Error::last_os_error()).context("Cannot restore the window");
            }
            if maximized || minimized {
                if minimized || self.hidden {
                    // Showing a hidden window again restores it from here.
                    placement.showCmd = SW_SHOWMINNOACTIVE as u32;
                    if maximized {
                        placement.flags |= WPF_RESTORETOMAXIMIZED;
                    }
                }
                if SetWindowPlacement(hwnd, &placement) == 0 {
                    return Err(io::Error::last_os_error()).context("Cannot restore the window");
                }
                if self.hidden {
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
            if covered {
                SetForegroundWindow(self.foreground as HWND);
            }
        }
        Ok(())
    }
}

/// # Safety
/// A stale handle is allowed; the thread of the window must not be handling one of its messages.
unsafe fn set_controls(hwnd: HWND, on: bool) {
    // SAFETY: these calls tolerate a stale handle, and only frame styles change.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let controls = CONTROLS as isize;
        let style = if on {
            style | controls
        } else {
            style & !controls
        };
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn monitors() -> Result<Vec<MONITORINFOEXW>> {
    let mut state = MonitorList::default();
    // SAFETY: state remains live for all synchronous callbacks; no rectangle filter is used.
    let enumerated = unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(collect_monitor),
            &mut state as *mut MonitorList as LPARAM,
        )
    };
    if let Some(error) = state.error {
        return Err(error).context("Cannot inspect display information");
    }
    if enumerated == 0 {
        return Err(io::Error::last_os_error()).context("Cannot enumerate displays");
    }
    ensure!(
        !state.monitors.is_empty(),
        "No connected display is available"
    );
    Ok(state.monitors)
}

fn default_monitor(monitors: &[MONITORINFOEXW]) -> Result<&MONITORINFOEXW> {
    monitors
        .iter()
        .find(|info| info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0)
        .or_else(|| monitors.first())
        .context("No connected display is available")
}

fn monitor_name(info: &MONITORINFOEXW) -> String {
    let end = info
        .szDevice
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(info.szDevice.len());
    String::from_utf16_lossy(&info.szDevice[..end])
}

/// Restores saved screen bounds, keeping the titlebar reachable on a connected display.
/// Missing settings keep the OS default; invalid data is retained and reported.
pub fn restore(base: &Path, window: &impl HasWindowHandle) -> Result<()> {
    let saved = match window_state::load(base) {
        Ok(Some(saved)) => saved,
        Ok(None) => return Ok(()),
        Err(error) => return Err(error),
    };
    let monitors = monitors()?;
    let rect = default_monitor(&monitors)?.monitorInfo.rcWork;
    // Windows can rename a display when it reconnects, so one in the same place counts first.
    let moved_monitor = saved.monitor.as_ref().filter(|saved| {
        !monitors.iter().any(|monitor| {
            let area = monitor.monitorInfo.rcWork;
            [area.left, area.top] == [saved.work_x, saved.work_y]
        })
    });
    let current = moved_monitor.and_then(|saved| {
        monitors
            .iter()
            .find(|monitor| monitor_name(monitor).eq_ignore_ascii_case(&saved.name))
    });
    let geometry = match (moved_monitor, current) {
        (Some(previous), Some(current)) => {
            let area = current.monitorInfo.rcWork;
            previous.relocate(saved.geometry, [area.left, area.top])?
        }
        _ => saved.geometry,
    };
    let areas: Vec<_> = monitors
        .iter()
        .map(|monitor| {
            let area = monitor.monitorInfo.rcWork;
            [area.left, area.top, area.right, area.bottom]
        })
        .collect();
    let saved = geometry.visible_on(&areas, [rect.left, rect.top, rect.right, rect.bottom])?;
    let handle = native_handle(window)?;
    // SAFETY: the borrowed handle is live; validated bounds fit native signed dimensions.
    if unsafe {
        SetWindowPos(
            handle,
            ptr::null_mut(),
            saved.x,
            saved.y,
            saved.width as i32,
            saved.height as i32,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    } == 0
    {
        return Err(io::Error::last_os_error()).context("Cannot restore saved window bounds");
    }
    if saved.maximized {
        // SAFETY: the borrowed handle is live; ShowWindow returns the previous visibility state.
        unsafe {
            ShowWindow(handle, SW_SHOWMAXIMIZED);
        }
    }
    Ok(())
}

/// Saves the normal screen rectangle, even when closed while minimized or maximized.
pub fn remember(base: &Path, window: &impl HasWindowHandle) -> Result<()> {
    let handle = native_handle(window)?;
    let mut placement = WINDOWPLACEMENT {
        length: mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: the borrowed handle is live and placement is writable with the correct size.
    if unsafe { GetWindowPlacement(handle, &mut placement) } == 0 {
        return Err(io::Error::last_os_error()).context("Cannot inspect normal window placement");
    }
    let mut rect = RECT::default();
    // SAFETY: these queries use only the live borrowed window handle.
    let (minimized, maximized) = unsafe { (IsIconic(handle) != 0, IsZoomed(handle) != 0) };
    // SAFETY: the live window identifies a connected nearest display.
    let monitor = unsafe { MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: info is writable with the declared size and monitor is a live display handle.
    if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) } == 0 {
        return Err(io::Error::last_os_error()).context("Cannot inspect the window display");
    }
    if minimized || maximized {
        rect = placement.rcNormalPosition;
        let work = info.monitorInfo.rcWork;
        let screen = info.monitorInfo.rcMonitor;
        let dx = work
            .left
            .checked_sub(screen.left)
            .context("Invalid display x offset")?;
        let dy = work
            .top
            .checked_sub(screen.top)
            .context("Invalid display y offset")?;
        rect.left = rect
            .left
            .checked_add(dx)
            .context("Invalid normal window x")?;
        rect.right = rect
            .right
            .checked_add(dx)
            .context("Invalid normal window right")?;
        rect.top = rect
            .top
            .checked_add(dy)
            .context("Invalid normal window y")?;
        rect.bottom = rect
            .bottom
            .checked_add(dy)
            .context("Invalid normal window bottom")?;
    } else {
        // SAFETY: the borrowed handle is live and rect is writable.
        if unsafe { GetWindowRect(handle, &mut rect) } == 0 {
            return Err(io::Error::last_os_error()).context("Cannot inspect window bounds");
        }
    }
    window_state::save(
        base,
        WindowState {
            geometry: Geometry {
                x: rect.left,
                y: rect.top,
                width: u32::try_from(i64::from(rect.right) - i64::from(rect.left))?,
                height: u32::try_from(i64::from(rect.bottom) - i64::from(rect.top))?,
                maximized: maximized
                    || (minimized && placement.flags & WPF_RESTORETOMAXIMIZED != 0),
            },
            monitor: Some(Monitor {
                name: monitor_name(&info),
                work_x: info.monitorInfo.rcWork.left,
                work_y: info.monitorInfo.rcWork.top,
            }),
        },
    )
}
