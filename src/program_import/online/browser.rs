//! The browser steps of single sign-on.
use super::*;

/// Signs in with the browser of the system, which returns through a `bitwarden://` link.
pub(super) fn sign_in(
    service: &'static str,
    page: &str,
    callback: &str,
    dialog: &Dialog,
) -> Result<Zeroizing<String>> {
    dialog.show(Prompt::new(
        "Sign in with your browser",
        "Your browser opened the sign-in page of your company. Finish the sign-in there.",
        Kind::Wait,
    ));
    let link = crate::duo::wait_for_link(service, page, || dialog.check())?;
    let rest = link
        .strip_prefix(callback)
        .map(|rest| rest.trim_start_matches('/'));
    ensure!(
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['?', '#'])),
        "The answer belongs to another sign-in. Try again"
    );
    Ok(link)
}

/// Whether `address` is the redirect, apart from the query and fragment with the code.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn is_redirect(address: &str, target: &str) -> bool {
    let parse = reqwest::Url::parse;
    let (Ok(address), Ok(target)) = (parse(address), parse(target)) else {
        return false;
    };
    address.scheme() == target.scheme()
        && address.host_str() == target.host_str()
        && address.port_or_known_default() == target.port_or_known_default()
        && address.path().trim_end_matches('/') == target.path().trim_end_matches('/')
}

/// Shows a page in a window of its own until it goes to `target`, and returns that address.
///
/// The page behind the address never loads, so nothing else can use up the code in it.
pub(super) fn window(page: &str, target: &str, dialog: &Dialog) -> Result<Zeroizing<String>> {
    dialog.show(Prompt::new(
        "Sign in to your company account",
        "Finish the sign-in in the window that opened.",
        Kind::Wait,
    ));
    platform::window(page, target, dialog)
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use super::*;
    pub(super) fn window(_: &str, _: &str, _: &Dialog) -> Result<Zeroizing<String>> {
        bail!("1Password single sign-on is supported only on Windows")
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        collections::HashMap,
        path::PathBuf,
        ptr::{null, null_mut},
        rc::Rc,
        sync::mpsc,
    };
    use webview2_com::{
        CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
        CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*,
        NavigationStartingEventHandler, NewWindowRequestedEventHandler,
        PermissionRequestedEventHandler, SourceChangedEventHandler,
        WindowCloseRequestedEventHandler, take_pwstr,
    };
    use windows::Win32::{
        Foundation::{HWND, RECT},
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    };
    use windows_core::{HSTRING, Interface, PCWSTR, PWSTR};
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    };

    type Handle = windows_sys::Win32::Foundation::HWND;

    thread_local! {
        /// The pages in the windows of this thread.
        static PAGES: RefCell<HashMap<usize, ICoreWebView2Controller>> = RefCell::default();
    }

    fn page_of(window: Handle) -> Option<ICoreWebView2Controller> {
        PAGES.with_borrow(|pages| pages.get(&(window as usize)).cloned())
    }

    fn fit(window: Handle, page: &ICoreWebView2Controller) -> windows_core::Result<()> {
        let mut area = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: the window belongs to this thread and `area` outlives the call.
        unsafe {
            GetClientRect(window, &mut area);
            page.SetBounds(RECT {
                left: 0,
                top: 0,
                right: area.right,
                bottom: area.bottom,
            })
        }
    }

    unsafe extern "system" fn procedure(
        window: Handle,
        message: u32,
        wide: WPARAM,
        long: LPARAM,
    ) -> LRESULT {
        // A page that is closing may refuse these; there is nothing to do about it.
        match message {
            WM_SIZE => {
                if let Some(page) = page_of(window) {
                    let _ = fit(window, &page);
                }
            }
            WM_SETFOCUS => {
                if let Some(page) = page_of(window) {
                    // SAFETY: the page is alive while this holds it.
                    let _ = unsafe { page.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
                }
            }
            WM_DESTROY => {
                let page = PAGES.with_borrow_mut(|pages| pages.remove(&(window as usize)));
                if let Some(page) = page {
                    // SAFETY: as above.
                    let _ = unsafe { page.Close() };
                }
            }
            _ => {}
        }
        // SAFETY: these are the arguments that Windows passed.
        unsafe { DefWindowProcW(window, message, wide, long) }
    }

    fn create_window() -> Result<Handle> {
        let class = HSTRING::from("HarborVaultSignIn");
        let title = HSTRING::from("1Password");
        // SAFETY: the strings outlive the calls, and the procedure lives as long as the program.
        unsafe {
            let module = GetModuleHandleW(null());
            // It fails from the second time on, when the class exists.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            });
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                520,
                720,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            ensure!(!window.is_null(), "Cannot open the sign-in window");
            let scaled = |size: u32| (size * GetDpiForWindow(window) / 96) as i32;
            SetWindowPos(
                window,
                null_mut(),
                0,
                0,
                scaled(520),
                scaled(720),
                SWP_NOMOVE | SWP_NOZORDER,
            );
            ShowWindow(window, SW_SHOW);
            SetForegroundWindow(window);
            Ok(window)
        }
    }

    fn destroy(window: Handle) {
        // SAFETY: the windows belong to this thread; an old handle only makes the call fail.
        unsafe { DestroyWindow(window) };
    }

    struct Login {
        environment: ICoreWebView2Environment10,
        target: String,
        answer: RefCell<Option<Zeroizing<String>>>,
        failed: Cell<bool>,
    }

    fn address(
        read: impl FnOnce(*mut PWSTR) -> windows_core::Result<()>,
    ) -> windows_core::Result<Zeroizing<String>> {
        let mut text = PWSTR::null();
        read(&mut text)?;
        Ok(Zeroizing::new(take_pwstr(text)))
    }

    impl Login {
        fn capture(&self, address: &str) -> bool {
            let found = is_redirect(address, &self.target);
            if found && self.answer.borrow().is_none() {
                *self.answer.borrow_mut() = Some(Zeroizing::new(address.into()));
            }
            found
        }

        /// Whether the window must not go there: it is the redirect, or not a web page.
        fn stops(&self, address: &str) -> bool {
            self.capture(address)
                || !(address == "about:blank"
                    || reqwest::Url::parse(address).is_ok_and(|url| url.scheme() == "https"))
        }

        /// Fills a window with a page and passes the page on.
        fn fill(
            self: &Rc<Self>,
            window: Handle,
            then: impl FnOnce(&ICoreWebView2) -> windows_core::Result<()> + 'static,
        ) -> windows_core::Result<()> {
            let login = self.clone();
            let ready = move |code: windows_core::Result<()>,
                              page: Option<ICoreWebView2Controller>| {
                let result = code.and_then(|()| {
                    let page = page.ok_or_else(windows_core::Error::empty)?;
                    // SAFETY: the page was just created on this thread.
                    let view = unsafe { page.CoreWebView2()? };
                    PAGES.with_borrow_mut(|pages| {
                        pages.insert(window as usize, page.clone());
                    });
                    fit(window, &page)?;
                    login.watch(window, &view)?;
                    then(&view)
                });
                if result.is_err() {
                    login.failed.set(true);
                }
                result
            };
            // SAFETY: the environment and the window belong to this thread.
            unsafe {
                let options = self.environment.CreateCoreWebView2ControllerOptions()?;
                options.SetIsInPrivateModeEnabled(true)?;
                self.environment.CreateCoreWebView2ControllerWithOptions(
                    HWND(window),
                    &options,
                    &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(ready)),
                )
            }
        }

        fn watch(
            self: &Rc<Self>,
            window: Handle,
            view: &ICoreWebView2,
        ) -> windows_core::Result<()> {
            let mut token = 0;
            let login = self.clone();
            let starting = NavigationStartingEventHandler::create(Box::new(move |_, event| {
                let Some(event) = event else { return Ok(()) };
                // SAFETY: the event is valid during its handler; so are those below.
                let address = address(|text| unsafe { event.Uri(text) })?;
                if login.stops(&address) {
                    unsafe { event.SetCancel(true)? };
                }
                Ok(())
            }));
            let login = self.clone();
            let changed = SourceChangedEventHandler::create(Box::new(move |view, _| {
                if let Some(view) = view {
                    login.capture(&address(|text| unsafe { view.Source(text) })?);
                }
                Ok(())
            }));
            let login = self.clone();
            let popup = NewWindowRequestedEventHandler::create(Box::new(move |_, event| {
                let Some(event) = event else { return Ok(()) };
                let address = address(|text| unsafe { event.Uri(text) })?;
                unsafe { event.SetHandled(true)? };
                if login.stops(&address) {
                    return Ok(());
                }
                let Ok(window) = create_window() else {
                    return Ok(());
                };
                let deferral = unsafe { event.GetDeferral()? };
                login.fill(window, move |view| unsafe {
                    event.SetNewWindow(view)?;
                    deferral.Complete()
                })
            }));
            let permission =
                PermissionRequestedEventHandler::create(Box::new(|_, event| match event {
                    Some(event) => unsafe { event.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY) },
                    None => Ok(()),
                }));
            let close = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                destroy(window);
                Ok(())
            }));
            // SAFETY: the handlers are counted references and stay with the page.
            unsafe {
                view.add_NavigationStarting(&starting, &mut token)?;
                view.add_SourceChanged(&changed, &mut token)?;
                view.add_NewWindowRequested(&popup, &mut token)?;
                view.add_PermissionRequested(&permission, &mut token)?;
                view.add_WindowCloseRequested(&close, &mut token)
            }
        }
    }

    fn environment(folder: &str) -> Result<ICoreWebView2Environment10> {
        let (sender, receiver) = mpsc::channel();
        let folder = HSTRING::from(folder);
        let options: ICoreWebView2EnvironmentOptions =
            CoreWebView2EnvironmentOptions::default().into();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                // SAFETY: the arguments outlive the call.
                unsafe {
                    CreateCoreWebView2EnvironmentWithOptions(
                        PCWSTR::null(),
                        &folder,
                        &options,
                        &handler,
                    )
                }
                .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |code, environment| {
                code?;
                let _ = sender.send(environment);
                Ok(())
            }),
        )
        .ok()
        .and_then(|()| receiver.try_recv().ok().flatten())
        .and_then(|environment| environment.cast().ok())
        .context(
            "Cannot show the sign-in page. Install or update the Microsoft Edge WebView2 Runtime",
        )
    }

    /// What the thread and the disk hold for the sign-in.
    struct Session {
        folder: PathBuf,
    }
    impl Drop for Session {
        fn drop(&mut self) {
            let windows: Vec<_> =
                PAGES.with_borrow(|pages| pages.keys().copied().collect::<Vec<_>>());
            for window in windows {
                destroy(window as Handle);
            }
            // SAFETY: this ends the initialization in `window`.
            unsafe { CoUninitialize() };
            let folder = std::mem::take(&mut self.folder);
            // The browser needs a moment to let go of its files.
            std::thread::spawn(move || {
                for _ in 0..50 {
                    if std::fs::remove_dir_all(&folder).is_ok() || !folder.exists() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                crate::diagnostics::record(
                    crate::diagnostics::Level::Error,
                    "import",
                    "The files of the sign-in window were not deleted",
                );
            });
        }
    }

    pub(super) fn window(page: &str, target: &str, dialog: &Dialog) -> Result<Zeroizing<String>> {
        // SAFETY: `Session` balances this on the same thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .context("Cannot open the sign-in window")?;
        let name = format!("harbor-vault-sign-in-{}", encode64(random::<12>().as_ref()));
        let session = Session {
            folder: std::env::temp_dir().join(name),
        };
        let login = Rc::new(Login {
            environment: environment(&session.folder.to_string_lossy())?,
            target: target.into(),
            answer: RefCell::default(),
            failed: Cell::new(false),
        });
        let window = create_window()?;
        let result = run(&login, window, page, dialog);
        destroy(window);
        drop(login);
        drop(session);
        result
    }

    fn run(
        login: &Rc<Login>,
        window: Handle,
        page: &str,
        dialog: &Dialog,
    ) -> Result<Zeroizing<String>> {
        let page = HSTRING::from(page);
        login.fill(window, move |view| unsafe { view.Navigate(&page) })?;
        loop {
            // SAFETY: this is the thread of the windows, and `message` outlives the calls.
            unsafe {
                let mut message = std::mem::zeroed();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            if let Some(answer) = login.answer.borrow_mut().take() {
                return Ok(answer);
            }
            ensure!(!login.failed.get(), "Cannot open the sign-in window");
            // SAFETY: any handle is allowed here.
            ensure!(
                unsafe { IsWindow(window) } != 0,
                "The sign-in window was closed"
            );
            dialog.check()?;
            // SAFETY: there are no handles to wait for, only messages.
            unsafe { MsgWaitForMultipleObjects(0, null(), 0, 50, QS_ALLINPUT) };
        }
    }
}
