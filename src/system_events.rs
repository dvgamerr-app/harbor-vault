//! Operating system lock, suspend and idle notifications.
use anyhow::Result;
use std::{sync::mpsc::Receiver, time::Duration};

/// The desktop source's fixed "On system idle" threshold.
pub const IDLE_AFTER: Duration = Duration::from_secs(5 * 60);

/// Something that can end an unlocked session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    /// The operating system session was locked.
    Locked,
    /// The system is about to suspend.
    Suspended,
    /// Input has been idle for [`IDLE_AFTER`]; sent once per idle period.
    Idle,
}

/// A running monitor. Dropping it stops and joins its thread.
pub struct Monitor {
    events: Receiver<SystemEvent>,
    #[cfg(target_os = "windows")]
    _window: windows::Window,
}
impl Monitor {
    /// Events in arrival order; disconnects if the monitor thread ends.
    pub fn events(&self) -> &Receiver<SystemEvent> {
        &self.events
    }
}

/// Starts delivering events.
///
/// # Errors
/// Fails when Windows refuses the window or notifications, and on every other system.
pub fn start() -> Result<Monitor> {
    #[cfg(target_os = "windows")]
    return windows::start();
    #[cfg(not(target_os = "windows"))]
    anyhow::bail!("System lock, sleep and idle detection is supported only on Windows")
}

/// Time since the last keyboard or mouse input in this session.
///
/// # Errors
/// Fails when Windows cannot report it, and on every other system.
pub fn idle_duration() -> Result<Duration> {
    #[cfg(target_os = "windows")]
    return windows::idle_duration();
    #[cfg(not(target_os = "windows"))]
    anyhow::bail!("System idle detection is supported only on Windows")
}

#[cfg(target_os = "windows")]
mod windows {
    use super::{IDLE_AFTER, Monitor, SystemEvent};
    use anyhow::{Context, Result};
    use std::{
        io, ptr,
        sync::mpsc::{self, Sender},
        thread::{self, JoinHandle},
        time::Duration,
    };
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification},
            RemoteDesktop::{
                NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
                WTSUnRegisterSessionNotification,
            },
            SystemInformation::GetTickCount,
        },
        UI::{
            Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
            WindowsAndMessaging::{
                CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DestroyWindow,
                DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, MSG,
                PBT_APMSUSPEND, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer,
                SetWindowLongPtrW, WM_APP, WM_CLOSE, WM_DESTROY, WM_POWERBROADCAST, WM_TIMER,
                WM_WTSSESSION_CHANGE, WNDCLASSW, WTS_SESSION_LOCK,
            },
        },
    };

    const CLASS: &str = "HarborVaultSystemEvents";
    const STOP: u32 = WM_APP + 1;
    /// The desktop source's idle check interval.
    const POLL_MILLIS: u32 = 30_000;

    struct State {
        events: Sender<SystemEvent>,
        idle: bool,
    }

    pub(super) struct Window {
        hwnd: usize,
        thread: Option<JoinHandle<()>>,
    }
    impl Drop for Window {
        fn drop(&mut self) {
            // SAFETY: posting to a window handle is valid from any thread.
            if unsafe { PostMessageW(self.hwnd as HWND, STOP, 0, 0) } == 0 {
                eprintln!(
                    "Cannot stop the system event monitor: {}",
                    io::Error::last_os_error()
                );
                return;
            }
            if let Some(thread) = self.thread.take()
                && thread.join().is_err()
            {
                eprintln!("The system event monitor thread panicked");
            }
        }
    }

    pub(super) fn idle_duration() -> Result<Duration> {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `info` is a valid, correctly sized out structure.
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            return Err(io::Error::last_os_error()).context("Cannot read system idle time");
        }
        // SAFETY: no preconditions. Both tick counts wrap together.
        let now = unsafe { GetTickCount() };
        Ok(Duration::from_millis(now.wrapping_sub(info.dwTime).into()))
    }

    /// True once when input first reaches the idle threshold.
    fn became_idle(idle: Duration, was_idle: &mut bool) -> bool {
        let now = idle >= IDLE_AFTER;
        !std::mem::replace(was_idle, now) && now
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: the pointer is null or the `State` owned by `run` for the window's lifetime,
        // and only this window's thread dereferences it.
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State).as_mut() };
        if let Some(state) = state {
            let event = match message {
                WM_WTSSESSION_CHANGE if wparam == WTS_SESSION_LOCK as usize => {
                    Some(SystemEvent::Locked)
                }
                WM_POWERBROADCAST if wparam == PBT_APMSUSPEND as usize => {
                    Some(SystemEvent::Suspended)
                }
                WM_TIMER => match idle_duration() {
                    Ok(idle) => became_idle(idle, &mut state.idle).then_some(SystemEvent::Idle),
                    Err(error) => {
                        eprintln!("{error:#}");
                        None
                    }
                },
                _ => None,
            };
            if let Some(event) = event {
                // The receiver disappears only while the monitor is being dropped.
                let _ = state.events.send(event);
            }
        }
        match message {
            // Only the owner stops the monitor.
            WM_CLOSE => 0,
            STOP => {
                // SAFETY: called on the thread that created the window.
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                // SAFETY: ends this thread's message loop.
                unsafe { PostQuitMessage(0) };
                0
            }
            // SAFETY: forwards the unchanged arguments.
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    fn run(events: Sender<SystemEvent>, ready: Sender<Result<usize>>) {
        let class: Vec<u16> = CLASS.encode_utf16().chain([0]).collect();
        let mut state = State {
            events,
            idle: false,
        };
        // SAFETY: every pointer outlives its use; `state` outlives the window, which is destroyed
        // before this function returns. A top-level window, never shown, is required because
        // message-only windows do not receive power broadcasts.
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let definition = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            // A second monitor in one process reuses the class; creation reports real failures.
            RegisterClassW(&definition);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
            let fail = |what: &str| {
                let error = anyhow::Error::from(io::Error::last_os_error());
                let _ = ready.send(Err(error.context(what.to_owned())));
            };
            if hwnd.is_null() {
                return fail("Cannot create the system event window");
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw mut state as isize);
            if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) == 0 {
                fail("Cannot watch for system lock");
                DestroyWindow(hwnd);
                return;
            }
            // Also delivers suspend on Modern Standby systems.
            let power = RegisterSuspendResumeNotification(hwnd, DEVICE_NOTIFY_WINDOW_HANDLE);
            if power == 0 {
                fail("Cannot watch for system sleep");
            } else if SetTimer(hwnd, 1, POLL_MILLIS, None) == 0 {
                fail("Cannot watch for system idle");
            } else {
                let _ = ready.send(Ok(hwnd as usize));
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&message);
                }
            }
            if power != 0 {
                UnregisterSuspendResumeNotification(power);
            }
            WTSUnRegisterSessionNotification(hwnd);
            // Already destroyed after a normal stop; this covers setup failures.
            DestroyWindow(hwnd);
        }
    }

    pub(super) fn start() -> Result<Monitor> {
        let (events, receiver) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("system-events".into())
            .spawn(move || run(events, ready))
            .context("Cannot start the system event thread")?;
        let hwnd = started
            .recv()
            .context("The system event thread ended during startup")??;
        Ok(Monitor {
            events: receiver,
            _window: Window {
                hwnd,
                thread: Some(thread),
            },
        })
    }
}
