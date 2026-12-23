//! `ovdj-tray`: OV DJ Engine on Windows (#144). It plays through the user's sound session, so it is a program of the
//! user's that starts with Windows, not a Windows service. Its icon's menu opens the web screen, the setup and the log.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("ovdj-tray is for Windows; elsewhere OV DJ Engine runs as the user service ovdj-engine");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    windows::main();
}

#[cfg(windows)]
mod windows {
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use ovdj_tray::{Again, Folders, last_words, open_log};
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CreateMutexW};
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_Music, FOLDERID_RoamingAppData, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW, SHGetKnownFolderPath, Shell_NotifyIconW, ShellExecuteW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const ICON: u32 = WM_APP + 1;
    /// The server stopped for good.
    const GAVE_UP: u32 = WM_APP + 2;
    const OPEN: usize = 1;
    const SETUP: usize = 2;
    const LOG: usize = 3;
    const RESTART: usize = 4;
    const QUIT: usize = 5;
    /// The longest the server may take to write its state.
    const STOP: Duration = Duration::from_secs(4);

    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    static STOPPING: AtomicBool = AtomicBool::new(false);
    /// Restart was picked in the menu.
    static RETRY: AtomicBool = AtomicBool::new(false);
    static SERVER: Mutex<Option<Child>> = Mutex::new(None);
    static FOLDERS: OnceLock<Folders> = OnceLock::new();
    /// Windows says this when the task bar is new (Explorer started again): the icon is put there anew.
    static TASKBAR: OnceLock<u32> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn known(id: &windows_sys::core::GUID) -> Option<std::path::PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        let mut p: *mut u16 = std::ptr::null_mut();
        // SAFETY: Windows gives a string that ends with 0, freed below as it says.
        unsafe {
            let ok = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) == 0;
            let path = ok.then(|| {
                let n = (0..).take_while(|i| *p.add(*i) != 0).count();
                std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n)).into()
            });
            CoTaskMemFree(p as _);
            path
        }
    }

    pub fn main() {
        // SAFETY: plain Win32 calls with strings that outlive them.
        unsafe {
            // One for each user: a second start only opens the web screen.
            CreateMutexW(std::ptr::null(), 0, wide("Local\\ovdj-tray").as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                return open("http://localhost:5271/");
            }
        }
        let app = std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_default();
        let own = known(&FOLDERID_RoamingAppData).unwrap_or_default().join("ovdj");
        let _ = FOLDERS.set(Folders { app, own, music: known(&FOLDERID_Music) });
        // SAFETY: a window that is never shown, for the icon's messages; its procedure is below.
        unsafe {
            let class = wide("ovdj-tray");
            let me = GetModuleHandleW(std::ptr::null());
            let c = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: me, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&c);
            let _ = TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
            // A real window, not a message-only one: only those hear that Windows shuts down.
            let w = CreateWindowExW(
                0,
                class.as_ptr(),
                wide(ovdj_names::ENGINE).as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                me,
                std::ptr::null(),
            );
            WINDOW.store(w as isize, Ordering::SeqCst);
            icon(w, NIM_ADD, None);
            std::thread::spawn(keep_running);
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }

    /// Start the server, and again when it stops by itself.
    fn keep_running() {
        let f = FOLDERS.get().expect("set in main");
        let mut again = Again::default();
        loop {
            let began = Instant::now();
            match start(f) {
                Ok(child) => {
                    *SERVER.lock().unwrap() = Some(child);
                    loop {
                        std::thread::sleep(Duration::from_millis(200));
                        let gone = SERVER.lock().unwrap().as_mut().is_none_or(|c| !matches!(c.try_wait(), Ok(None)));
                        if gone || STOPPING.load(Ordering::SeqCst) {
                            break;
                        }
                    }
                }
                Err(e) => {
                    if let Ok(mut l) = open_log(&f.log()) {
                        use std::io::Write;
                        let _ = writeln!(l, "the server does not start: {e}");
                    }
                }
            }
            if STOPPING.load(Ordering::SeqCst) {
                return;
            }
            // Stopped from the menu to start with the setup as it is now.
            if SERVER.lock().unwrap().take().is_none() && RETRY.swap(false, Ordering::SeqCst) {
                again = Again::default();
                continue;
            }
            if !again.after(began.elapsed()) {
                // SAFETY: the window lives as long as the program.
                unsafe { PostMessageW(WINDOW.load(Ordering::SeqCst) as HWND, GAVE_UP, 0, 0) };
                // Restart in the menu takes it from here.
                while !RETRY.swap(false, Ordering::SeqCst) {
                    if STOPPING.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                again = Again::default();
                continue;
            }
            std::thread::sleep(Again::WAIT);
        }
    }

    fn start(f: &Folders) -> std::io::Result<Child> {
        let log = open_log(&f.log())?;
        Command::new(f.app.join("ovdj-engine.exe"))
            .args(f.options())
            .current_dir(&f.own)
            .stdin(Stdio::piped())
            .stdout(log.try_clone()?)
            .stderr(log)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    }

    /// Stop it as `systemctl stop` does: it writes its state and ends. Its input closing tells it to.
    fn stop() {
        let Some(mut c) = SERVER.lock().unwrap().take() else { return };
        drop(c.stdin.take());
        let end = Instant::now() + STOP;
        while Instant::now() < end {
            if !matches!(c.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = c.kill();
        let _ = c.wait();
    }

    fn open(what: &str) {
        // SAFETY: strings that outlive the call.
        unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(what).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    }

    fn icon(w: HWND, what: u32, balloon: Option<&str>) {
        // SAFETY: a struct of zeroes is a valid one; the strings are cut to their fields.
        unsafe {
            let mut d: NOTIFYICONDATAW = std::mem::zeroed();
            d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            (d.hWnd, d.uID, d.uFlags, d.uCallbackMessage) = (w, 1, NIF_MESSAGE | NIF_ICON | NIF_TIP, ICON);
            // The program's own icon (build.rs), else Windows' plain one.
            d.hIcon = LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as _);
            if d.hIcon.is_null() {
                d.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
            }
            put(&mut d.szTip, ovdj_names::ENGINE);
            if let Some(b) = balloon {
                d.uFlags |= NIF_INFO;
                d.dwInfoFlags = NIIF_WARNING;
                put(&mut d.szInfoTitle, &format!("{} does not start", ovdj_names::ENGINE));
                put(&mut d.szInfo, b);
            }
            Shell_NotifyIconW(what, &d);
        }
    }

    fn put(to: &mut [u16], s: &str) {
        let last = to.len() - 1;
        for (t, c) in to[..last].iter_mut().zip(s.encode_utf16()) {
            *t = c;
        }
    }

    fn menu(w: HWND) {
        // SAFETY: the menu is made, shown and destroyed here.
        unsafe {
            let m = CreatePopupMenu();
            let add = |flags, id, text: &str| AppendMenuW(m, flags, id, wide(text).as_ptr());
            add(MF_STRING, OPEN, "Open the web screen");
            add(MF_SEPARATOR, 0, "");
            add(MF_STRING, SETUP, "Change the setup…");
            add(MF_STRING, RESTART, "Restart, with the setup as it is now");
            add(MF_STRING, LOG, "Show the log (and the PIN)");
            add(MF_SEPARATOR, 0, "");
            add(MF_STRING, QUIT, "Quit: stops the music");
            SetMenuDefaultItem(m, OPEN as u32, 0);
            let mut at: POINT = std::mem::zeroed();
            GetCursorPos(&mut at);
            // Else the menu stays when one clicks elsewhere.
            SetForegroundWindow(w);
            TrackPopupMenu(m, TPM_RIGHTBUTTON, at.x, at.y, 0, w, std::ptr::null());
            DestroyMenu(m);
        }
    }

    unsafe extern "system" fn on_message(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let f = FOLDERS.get().expect("set in main");
        match m {
            ICON if lp as u32 == WM_LBUTTONUP => open("http://localhost:5271/"),
            ICON if lp as u32 == WM_RBUTTONUP => menu(w),
            GAVE_UP => icon(w, NIM_MODIFY, Some(&last_words(&f.log()))),
            WM_COMMAND => match wp & 0xffff {
                OPEN => open("http://localhost:5271/"),
                SETUP => {
                    if let Ok(p) = f.own_setup() {
                        let _ = Command::new("notepad.exe").arg(p).spawn();
                    }
                }
                LOG => {
                    let _ = Command::new("notepad.exe").arg(f.log()).spawn();
                }
                RESTART => {
                    RETRY.store(true, Ordering::SeqCst);
                    stop();
                }
                QUIT => {
                    // SAFETY: our own window.
                    unsafe { DestroyWindow(w) };
                }
                _ => {}
            },
            // Windows shuts down, the user logs off, or the installer asks (Restart Manager).
            WM_ENDSESSION if wp != 0 => {
                STOPPING.store(true, Ordering::SeqCst);
                stop();
            }
            WM_CLOSE => {
                // SAFETY: our own window.
                unsafe { DestroyWindow(w) };
            }
            WM_DESTROY => {
                STOPPING.store(true, Ordering::SeqCst);
                stop();
                icon(w, NIM_DELETE, None);
                // SAFETY: ends the loop in main.
                unsafe { PostQuitMessage(0) };
            }
            _ if Some(&m) == TASKBAR.get() => icon(w, NIM_ADD, None),
            // SAFETY: what is not ours goes to Windows.
            _ => return unsafe { DefWindowProcW(w, m, wp, lp) },
        }
        0
    }
}
