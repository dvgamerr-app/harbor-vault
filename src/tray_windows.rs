//! The notification area icon on its own window thread, and the per-user login entry.
use anyhow::{Context, Result, ensure};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    io, ptr,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
        Threading::{GetCurrentProcess, SetProcessWorkingSetSize},
    },
    UI::{
        Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_H,
        },
        Shell::{
            NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NOSOUND, NIIF_RESPECT_QUIET_TIME,
            NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFY_ICON_MESSAGE,
            NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW,
            DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, EndMenu, FindWindowW,
            GWLP_USERDATA, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
            GetWindowThreadProcessId, IDI_APPLICATION, IMAGE_ICON, IsIconic, IsWindowVisible,
            LR_SHARED, LoadIconW, LoadImageW, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
            PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON,
            SM_CYSMICON, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, SetWindowLongPtrW,
            ShowWindowAsync, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CLOSE,
            WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
        },
    },
};

const CLASS: &str = "HarborVaultTray";
const STOP: u32 = WM_APP + 1;
const ICON_EVENT: u32 = WM_APP + 2;
const REVEAL: u32 = WM_APP + 3;
const REFRESH: u32 = WM_APP + 4;
const HOTKEY: u32 = WM_APP + 5;
const HOTKEY_ID: i32 = 1;
const SHOW: usize = 1;
const LOCK: usize = 2;
const EXIT: usize = 3;
/// Resource identifiers in assets/app/app.rc.
const UNLOCKED_ICON: usize = 2;
const LOCKED_ICON: usize = 3;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Harbor Vault";

/// State shared between the owner and the icon thread.
struct Shared {
    /// The application window, owned by the caller's thread.
    main: usize,
    /// False once Explorer no longer shows the icon; the window must then stay visible.
    alive: AtomicBool,
    unlocked: AtomicBool,
    lock: AtomicBool,
    exit: AtomicBool,
    search: AtomicBool,
    /// Where the icon thread answers a [`HOTKEY`] request.
    hotkey: Mutex<Option<Sender<io::Result<()>>>>,
}
impl Shared {
    fn main(&self) -> HWND {
        self.main as HWND
    }

    fn reveal(&self) {
        // SAFETY: window calls tolerate a stale handle. Showing is asynchronous so the icon thread
        // never waits on the window's thread, which may be joining this one.
        unsafe {
            let command = if IsIconic(self.main()) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            ShowWindowAsync(self.main(), command);
            SetForegroundWindow(self.main());
        }
    }
}

/// A shown icon. Dropping it removes the icon and joins its thread.
pub struct Tray {
    shared: Arc<Shared>,
    window: usize,
    thread: Option<JoinHandle<()>>,
}
impl Tray {
    /// Shows the icon for the given application window.
    ///
    /// # Errors
    /// Fails when Windows refuses the window or the notification area icon.
    pub fn start(window: &impl HasWindowHandle) -> Result<Self> {
        let RawWindowHandle::Win32(handle) = window
            .window_handle()
            .context("Cannot get native window handle")?
            .as_raw()
        else {
            anyhow::bail!("Expected a Windows window handle");
        };
        let shared = Arc::new(Shared {
            main: handle.hwnd.get() as usize,
            alive: AtomicBool::new(true),
            unlocked: AtomicBool::new(false),
            lock: AtomicBool::new(false),
            exit: AtomicBool::new(false),
            search: AtomicBool::new(false),
            hotkey: Mutex::new(None),
        });
        let (ready, started) = mpsc::channel();
        let state = shared.clone();
        let thread = thread::Builder::new()
            .name("tray".into())
            .spawn(move || run(state, ready))
            .context("Cannot start the tray thread")?;
        let window = started
            .recv()
            .context("The tray thread ended during startup")??;
        Ok(Self {
            shared,
            window,
            thread: Some(thread),
        })
    }

    /// Shows the lock state on the icon and controls whether the Lock entry is enabled.
    pub fn set_unlocked(&self, unlocked: bool) {
        if self.shared.unlocked.swap(unlocked, Ordering::Relaxed) != unlocked {
            // SAFETY: posting to a window handle is valid from any thread.
            unsafe { PostMessageW(self.window as HWND, REFRESH, 0, 0) };
        }
    }

    /// Shows a silent notification; clicking it opens the window.
    pub fn notify(&self, text: &str) {
        let mut data = icon_data(self.window as HWND);
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
        copy_text(&mut data.szInfoTitle, "Harbor Vault");
        copy_text(&mut data.szInfo, text);
        // SAFETY: `data` is fully initialized and identifies the icon of this process.
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } == 0 {
            eprintln!("Cannot show a tray notification");
        }
    }

    /// True once per chosen Lock entry.
    pub fn take_lock(&self) -> bool {
        self.shared.lock.swap(false, Ordering::Relaxed)
    }

    /// True once per chosen Exit entry.
    pub fn take_exit(&self) -> bool {
        self.shared.exit.swap(false, Ordering::Relaxed)
    }

    /// True once per use of the global shortcut.
    pub fn take_search(&self) -> bool {
        self.shared.search.swap(false, Ordering::Relaxed)
    }

    /// Turns the global shortcut Ctrl+Alt+H on or off.
    ///
    /// # Errors
    /// Fails when another program already uses the shortcut.
    pub fn set_hotkey(&self, enabled: bool) -> Result<()> {
        let (answer, answered) = mpsc::channel();
        *self
            .shared
            .hotkey
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(answer);
        // SAFETY: posting to a window handle is valid from any thread.
        if unsafe { PostMessageW(self.window as HWND, HOTKEY, usize::from(enabled), 0) } == 0 {
            return Err(io::Error::last_os_error()).context("Cannot reach the tray thread");
        }
        answered
            .recv_timeout(std::time::Duration::from_secs(5))
            .context("The tray thread did not answer")?
            .context("Cannot use Ctrl+Alt+H; another program may have it")
    }

    /// Hides the window, unless there is no icon to bring it back; true when hidden.
    pub fn hide(&self) -> bool {
        if !self.shared.alive.load(Ordering::Relaxed) {
            return false;
        }
        // SAFETY: window calls tolerate a stale handle.
        let hidden = unsafe { ShowWindowAsync(self.shared.main(), SW_HIDE) } != 0;
        // SAFETY: trim only our own process once per hide, without setting a permanent limit.
        if hidden
            && unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) } == 0
        {
            crate::diagnostics::record(
                crate::diagnostics::Level::Error,
                "tray",
                &format!("Cannot trim working set: {}", io::Error::last_os_error()),
            );
        }
        true
    }

    /// Moves a minimized window out of the taskbar.
    pub fn hide_if_minimized(&self) {
        // SAFETY: window calls tolerate a stale handle.
        let minimized = unsafe {
            IsWindowVisible(self.shared.main()) != 0 && IsIconic(self.shared.main()) != 0
        };
        if minimized {
            self.hide();
        }
    }

    /// Shows, restores and focuses the window.
    pub fn reveal(&self) {
        self.shared.reveal();
    }

    /// Brings back a window that is hidden in the tray; leaves a visible one alone.
    pub fn reveal_hidden(&self) {
        // SAFETY: window calls tolerate a stale handle.
        if unsafe { IsWindowVisible(self.shared.main()) } == 0 {
            self.shared.reveal();
        }
    }

    /// Sends the application window the same close request as its close button.
    ///
    /// # Errors
    /// Fails when Windows cannot queue the request.
    pub fn request_close(&self) -> Result<()> {
        // SAFETY: posting to a window handle is valid from any thread.
        if unsafe { PostMessageW(self.shared.main(), WM_CLOSE, 0, 0) } == 0 {
            return Err(io::Error::last_os_error()).context("Cannot close the window");
        }
        Ok(())
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: posting to a window handle is valid from any thread.
        if unsafe { PostMessageW(self.window as HWND, STOP, 0, 0) } == 0 {
            eprintln!(
                "Cannot remove the tray icon: {}",
                io::Error::last_os_error()
            );
            return;
        }
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("The tray thread panicked");
        }
    }
}

/// Shows the window of an instance that already has a tray icon; true when one was asked to.
pub fn reveal_running() -> bool {
    // SAFETY: a stale handle only makes the call fail.
    allow_foreground().is_some_and(|hwnd| unsafe { PostMessageW(hwnd, REVEAL, 0, 0) } != 0)
}

/// Lets the running instance bring its own windows to the front. Returns its icon window.
pub fn allow_foreground() -> Option<HWND> {
    // SAFETY: the class name is terminated, and a stale handle only makes these calls fail.
    unsafe {
        let hwnd = FindWindowW(wide(CLASS).as_ptr(), ptr::null());
        if hwnd.is_null() {
            return None;
        }
        let mut process = 0;
        GetWindowThreadProcessId(hwnd, &mut process);
        // Only the instance the user just started may hand over the foreground.
        AllowSetForegroundWindow(process);
        Some(hwnd)
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Copies text that fits, keeping the terminator.
fn copy_text(target: &mut [u16], text: &str) {
    let last = target.len() - 1;
    for (target, unit) in target[..last].iter_mut().zip(text.encode_utf16()) {
        *target = unit;
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

fn show_icon(hwnd: HWND, unlocked: bool, action: NOTIFY_ICON_MESSAGE) -> bool {
    let mut data = icon_data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = ICON_EVENT;
    let (icon, tip) = if unlocked {
        (UNLOCKED_ICON, "Harbor Vault")
    } else {
        (LOCKED_ICON, "Harbor Vault (locked)")
    };
    for (target, unit) in data.szTip.iter_mut().zip(wide(tip)) {
        *target = unit;
    }
    // SAFETY: the icons are the executable's own resources (assets/app/app.rc), shared so nothing
    // frees them; the system icon covers a build without them. `data` is fully initialized and
    // correctly sized.
    unsafe {
        data.hIcon = LoadImageW(
            GetModuleHandleW(ptr::null()),
            ptr::without_provenance(icon),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        );
        if data.hIcon.is_null() {
            data.hIcon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
        }
        Shell_NotifyIconW(action, &data) != 0
    }
}

fn remove_icon(hwnd: HWND) {
    // SAFETY: `data` identifies the icon; removing an absent icon only reports failure.
    unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd)) };
}

fn show_menu(hwnd: HWND, shared: &Shared) {
    // SAFETY: the menu lives only within this call, on the thread that owns `hwnd`; every string
    // outlives the call that reads it.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            eprintln!("Cannot open the tray menu: {}", io::Error::last_os_error());
            return;
        }
        let lock = if shared.unlocked.load(Ordering::Relaxed) {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        let appended = AppendMenuW(menu, MF_STRING, SHOW, wide("Show").as_ptr()) != 0
            && AppendMenuW(menu, lock, LOCK, wide("Lock").as_ptr()) != 0
            && AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null()) != 0
            && AppendMenuW(menu, MF_STRING, EXIT, wide("Exit").as_ptr()) != 0;
        let mut cursor = POINT::default();
        let chosen = if appended && GetCursorPos(&mut cursor) != 0 {
            // Without foreground focus the menu does not close on an outside click.
            SetForegroundWindow(hwnd);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                cursor.x,
                cursor.y,
                0,
                hwnd,
                ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            chosen as usize
        } else {
            eprintln!("Cannot open the tray menu: {}", io::Error::last_os_error());
            0
        };
        DestroyMenu(menu);
        chosen
    };
    match chosen {
        SHOW => shared.reveal(),
        LOCK => shared.lock.store(true, Ordering::Relaxed),
        EXIT => shared.exit.store(true, Ordering::Relaxed),
        _ => {}
    }
}

struct State {
    shared: Arc<Shared>,
    /// Explorer's broadcast after it starts again with an empty notification area.
    taskbar_created: u32,
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the pointer is null or the `State` owned by `run` for the window's lifetime. It is
    // only read, so the menu's nested message loop may enter here again.
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State).as_ref() };
    if let Some(state) = state {
        if message == ICON_EVENT {
            match lparam as u32 {
                WM_LBUTTONUP | NIN_BALLOONUSERCLICK => state.shared.reveal(),
                WM_RBUTTONUP => show_menu(hwnd, &state.shared),
                _ => {}
            }
            return 0;
        }
        if message == REVEAL {
            state.shared.reveal();
            return 0;
        }
        if message == WM_HOTKEY {
            state.shared.search.store(true, Ordering::Relaxed);
            state.shared.reveal();
            return 0;
        }
        if message == HOTKEY {
            // SAFETY: called on the thread that owns the window; Windows drops the shortcut with it.
            let done = unsafe {
                if wparam == 0 {
                    // Fails only when it was never registered, such as when another program had it.
                    UnregisterHotKey(hwnd, HOTKEY_ID);
                    1
                } else {
                    let keys = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                    RegisterHotKey(hwnd, HOTKEY_ID, keys, u32::from(VK_H))
                }
            };
            let result = if done == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            };
            if let Some(answer) = state
                .shared
                .hotkey
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
            {
                // The owner stops waiting only when this thread was stuck.
                let _ = answer.send(result);
            }
            return 0;
        }
        if message == REFRESH {
            show_icon(
                hwnd,
                state.shared.unlocked.load(Ordering::Relaxed),
                NIM_MODIFY,
            );
            return 0;
        }
        if message == state.taskbar_created {
            // The broadcast also follows display changes, when the icon still exists.
            remove_icon(hwnd);
            let added = show_icon(hwnd, state.shared.unlocked.load(Ordering::Relaxed), NIM_ADD);
            state.shared.alive.store(added, Ordering::Relaxed);
            if !added {
                eprintln!("Cannot restore the tray icon; showing the window");
                state.shared.reveal();
            }
            return 0;
        }
    }
    match message {
        // Only the owner removes the icon.
        WM_CLOSE => 0,
        STOP => {
            remove_icon(hwnd);
            // SAFETY: called on the thread that created the window.
            unsafe {
                EndMenu();
                DestroyWindow(hwnd);
            }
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

fn run(shared: Arc<Shared>, ready: Sender<Result<usize>>) {
    let class = wide(CLASS);
    // SAFETY: every pointer outlives its use; `state` outlives the window, which is destroyed
    // before this function returns. A top-level window, never shown, is required because
    // message-only windows do not receive the Explorer restart broadcast.
    unsafe {
        let state = State {
            shared,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        };
        let fail = |what: &str| {
            let error = anyhow::Error::from(io::Error::last_os_error());
            let _ = ready.send(Err(error.context(what.to_owned())));
        };
        if state.taskbar_created == 0 {
            return fail("Cannot watch for taskbar restarts");
        }
        let instance = GetModuleHandleW(ptr::null());
        let definition = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        // A later icon in one process reuses the class; creation reports real failures.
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
        if hwnd.is_null() {
            return fail("Cannot create the tray window");
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw const state as isize);
        if !show_icon(hwnd, false, NIM_ADD) {
            fail("Cannot create the tray icon");
            DestroyWindow(hwnd);
            return;
        }
        let _ = ready.send(Ok(hwnd as usize));
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// Whether this Windows user starts the application at login.
///
/// # Errors
/// Fails when the registry cannot be read.
pub fn starts_at_login() -> Result<bool> {
    // SAFETY: the strings are terminated; no data is requested, only presence and type.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(RUN_VALUE).as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    match status {
        ERROR_SUCCESS => Ok(true),
        ERROR_FILE_NOT_FOUND => Ok(false),
        code => Err(io::Error::from_raw_os_error(code as i32))
            .context("Cannot read the start at login setting"),
    }
}

/// Adds or removes the login entry that starts this executable.
///
/// # Errors
/// Fails when the executable path is unknown or the registry cannot be changed.
pub fn set_start_at_login(enabled: bool) -> Result<()> {
    let key = wide(RUN_KEY);
    let name = wide(RUN_VALUE);
    let status = if enabled {
        let program = std::env::current_exe().context("Cannot find the application")?;
        let program = program
            .to_str()
            .context("Application path is not Unicode")?;
        let command = wide(&format!("\"{program}\""));
        let bytes = u32::try_from(command.len() * size_of::<u16>())?;
        // SAFETY: the strings are terminated and `bytes` is the size of `command`.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                bytes,
            )
        }
    } else {
        // SAFETY: the strings are terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    };
    ensure!(
        status == ERROR_SUCCESS || (!enabled && status == ERROR_FILE_NOT_FOUND),
        "Cannot change the start at login setting: {}",
        io::Error::from_raw_os_error(status as i32)
    );
    Ok(())
}
