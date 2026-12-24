//! Native Windows placement and restoration of the main GPUI window.
use crate::window_state::{self, Geometry, Monitor, WindowState};
use anyhow::{Context, Result, ensure};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{io, mem, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
        MONITORINFOEXW, MonitorFromWindow,
    },
    UI::HiDpi::GetDpiForWindow,
    UI::WindowsAndMessaging::{
        GetWindowPlacement, GetWindowRect, HWND_TOPMOST, IsIconic, IsZoomed, MONITORINFOF_PRIMARY,
        SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WINDOWPLACEMENT,
        WPF_RESTORETOMAXIMIZED,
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

/// Puts the window above every other one in the bottom right corner of the primary display.
///
/// # Errors
/// Fails when Windows refuses the change.
pub fn dock_bottom_right(window: usize, width: f32, height: f32) -> Result<()> {
    const MARGIN: f32 = 12.;
    let hwnd = window as *mut std::ffi::c_void;
    let monitors = monitors()?;
    let area = default_monitor(&monitors)?.monitorInfo.rcWork;
    // SAFETY: both calls tolerate a stale handle.
    unsafe {
        let scale = GetDpiForWindow(hwnd) as f32 / 96.;
        let pixels = |size: f32| (size * scale).ceil() as i32;
        let height = pixels(height).min(area.bottom - area.top - pixels(2. * MARGIN));
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            area.right - pixels(width + MARGIN),
            area.bottom - height - pixels(MARGIN),
            pixels(width),
            height,
            SWP_NOACTIVATE,
        ) == 0
        {
            return Err(io::Error::last_os_error()).context("Cannot move the window");
        }
    }
    Ok(())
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
    let saved_monitor = saved.monitor.as_ref().and_then(|saved| {
        monitors
            .iter()
            .find(|monitor| monitor_name(monitor).eq_ignore_ascii_case(&saved.name))
    });
    let geometry = match (&saved.monitor, saved_monitor) {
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
    let areas = if saved.monitor.is_some() && saved_monitor.is_none() {
        &[][..]
    } else {
        &areas[..]
    };
    let saved = geometry.visible_on(areas, [rect.left, rect.top, rect.right, rect.bottom])?;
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
