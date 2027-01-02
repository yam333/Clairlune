//! Windows: `IDesktopWallpaper` (Windows 8+), one image per monitor.
//!
//! Monitor ids are device paths (`\\?\DISPLAY#...`), stable across reboots.
//! Rectangles are physical pixels once the process is Per-Monitor DPI Aware v2.

use crate::{Capabilities, Monitor, PlatformError, Snapshot, WallpaperHost, sort_monitors};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{
    DESKTOP_WALLPAPER_POSITION, DWPOS_FILL, DesktopWallpaper, FOLDERID_LocalAppData,
    FOLDERID_Pictures, FOLDERID_RoamingAppData, IDesktopWallpaper, KF_FLAG_DEFAULT,
    SHCNE_ASSOCCHANGED, SHCNF_FLUSH, SHChangeNotify, SHGetKnownFolderPath,
};
use windows::core::{GUID, w};
use windows::core::{HSTRING, PWSTR};

pub(crate) fn mouse() -> Option<((i32, i32), bool)> {
    use ::windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON,
    };
    let mut at = Default::default();
    unsafe { GetCursorPos(&mut at) }.ok()?;
    // (This one asks for the button itself, whichever hand the mouse is for.)
    let main = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 {
        VK_RBUTTON
    } else {
        VK_LBUTTON
    };
    let held = unsafe { GetAsyncKeyState(main.0.into()) } < 0;
    Some(((at.x, at.y), held))
}

/// Drops the icons Explorer remembers. It waits for Explorer to take this in.
pub(crate) fn refresh_icons() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, None, None) };
}

/// Writes to the console of the process that started us, if any (a GUI-built
/// exe has none of its own), so `--version` shows in a terminal.
pub(crate) fn attach_parent_console() {
    use ::windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // Fails harmlessly when there's no parent console (started from Explorer).
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Windows lets a process bring a window forward when the last input was its
/// own: an empty one, which moves and presses nothing.
pub(crate) fn earn_front() {
    use ::windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
    let nothing = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
}

/// Opens a web page in the default browser through the shell (no command
/// prompt in between to read `&` or `%` in the link).
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    use ::windows::Win32::UI::Shell::ShellExecuteW;
    use ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let file = HSTRING::from(url);
    let r = unsafe { ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL) };
    // Above 32 is success; the rest are error codes.
    let code = r.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!("the shell couldn't open it (code {code})"))
    }
}

pub(crate) fn init_dpi_awareness() {
    // Fails harmlessly when already set (by a manifest or an earlier call).
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// A known folder, asked of the shell rather than the environment.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    let p = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
    let s = take_pwstr(p);
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// `%LOCALAPPDATA%`.
pub(crate) fn local_app_data() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

/// `%APPDATA%` (roams with the profile: small settings only).
pub(crate) fn roaming_app_data() -> Option<PathBuf> {
    known_folder(&FOLDERID_RoamingAppData)
}

pub(crate) fn pictures() -> Option<PathBuf> {
    known_folder(&FOLDERID_Pictures)
}

/// `AppsUseLightTheme` = 0 means dark. Missing (older Windows) means unknown.
/// The per-user list of programs started at login.
const RUN_KEY: windows::core::PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

fn run_value_name() -> HSTRING {
    HSTRING::from(clairlune_scene::APP_NAME)
}

/// The command registered to start at login, if any.
pub(crate) fn start_at_login_command() -> Option<String> {
    let name = run_value_name();
    let mut size = 0u32;
    let first = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            &name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if first.is_err() || size < 2 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

/// Whether Settings > Apps > Startup has Clairlune switched off: Windows
/// keeps that beside the Run key, a binary value whose first byte is odd
/// (3) when off and even (2) when on.
pub(crate) fn startup_switched_off() -> bool {
    let name = run_value_name();
    let mut data = [0u8; 12];
    let mut size = data.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
            &name,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    status.is_ok() && size > 0 && data[0] & 1 == 1
}

/// Registers (or with `None` removes) the command started at login.
pub(crate) fn set_start_at_login_command(command: Option<&str>) -> Result<(), PlatformError> {
    let name = run_value_name();
    let status = match command {
        Some(cmd) => {
            let wide: Vec<u16> = cmd.encode_utf16().chain([0]).collect();
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    &name,
                    REG_SZ.0,
                    Some(wide.as_ptr() as *const core::ffi::c_void),
                    (wide.len() * 2) as u32,
                )
            }
        }
        None => match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, &name) } {
            e if e == ERROR_FILE_NOT_FOUND => return Ok(()),
            e => e,
        },
    };
    status
        .ok()
        .map_err(|e| PlatformError::Os(format!("start at login: {}", e.message())))
}

pub(crate) fn apps_use_dark_theme() -> Option<bool> {
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    status.is_ok().then_some(value == 0)
}

/// `SystemUsesLightTheme` = 1 means a light taskbar (the notification area
/// is light). Missing means unknown.
pub(crate) fn taskbar_is_light() -> Option<bool> {
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    status.is_ok().then_some(value == 1)
}

/// Pop-up menus (the tray's) drawn dark (`Some(true)`), light
/// (`Some(false)`), or as apps are (`None`). Windows has no public call for
/// this: uxtheme's SetPreferredAppMode (ordinal 135, Windows 10 1903 and
/// later; AllowDarkModeForApp on 1809) and FlushMenuThemes (136) are what
/// File Explorer and other apps use for theirs. Missing: nothing happens.
pub(crate) fn set_menu_theme(dark: Option<bool>) {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::PCSTR;
    type SetMode = unsafe extern "system" fn(i32) -> i32;
    type Flush = unsafe extern "system" fn();
    // PreferredAppMode: AllowDark 1, ForceDark 2, ForceLight 3.
    let mode = match dark {
        None => 1,
        Some(true) => 2,
        Some(false) => 3,
    };
    unsafe {
        let Ok(lib) = LoadLibraryW(w!("uxtheme.dll")) else {
            return;
        };
        if let Some(f) = GetProcAddress(lib, PCSTR(135 as *const u8)) {
            let set = std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(f);
            set(mode);
        }
        if let Some(f) = GetProcAddress(lib, PCSTR(136 as *const u8)) {
            let flush = std::mem::transmute::<unsafe extern "system" fn() -> isize, Flush>(f);
            flush();
        }
    }
}

pub(crate) struct WindowsHost {
    dw: RefCell<IDesktopWallpaper>,
}

fn os(e: windows::core::Error) -> PlatformError {
    PlatformError::Os(format!("{} ({:#010x})", e.message(), e.code().0))
}

/// Copies a COM-allocated string and frees it.
fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

impl WindowsHost {
    pub(crate) fn new() -> Result<Self, PlatformError> {
        // S_FALSE (already initialised on this thread) and RPC_E_CHANGED_MODE
        // (initialised as multithreaded by someone else) both leave COM usable.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Ok(WindowsHost {
            dw: RefCell::new(desktop_wallpaper().map_err(os)?),
        })
    }

    /// Asks Explorer, which has the wallpaper: when it restarted since, the
    /// new one (waiting for it to be back).
    fn ask<T>(
        &self,
        what: impl Fn(&IDesktopWallpaper) -> windows::core::Result<T>,
    ) -> Result<T, PlatformError> {
        let mut answer = what(&self.dw.borrow());
        for _ in 0..40 {
            match &answer {
                Err(e) if explorer_gone(e.code()) => {}
                _ => break,
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
            answer = desktop_wallpaper().and_then(|new| {
                *self.dw.borrow_mut() = new;
                what(&self.dw.borrow())
            });
        }
        answer.map_err(os)
    }
}

fn desktop_wallpaper() -> windows::core::Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

/// The process on the other side ended (its restart, a crash).
fn explorer_gone(code: windows::core::HRESULT) -> bool {
    [
        0x8007_06BA, // RPC_S_SERVER_UNAVAILABLE
        0x8007_06BE, // RPC_S_CALL_FAILED
        0x8001_0007, // RPC_E_SERVER_DIED
        0x8001_0012, // RPC_E_SERVER_DIED_DNE
        0x8001_0108, // RPC_E_DISCONNECTED
        0x8008_0005, // CO_E_SERVER_EXEC_FAILURE
    ]
    .contains(&(code.0 as u32))
}

impl WallpaperHost for WindowsHost {
    fn name(&self) -> &'static str {
        "windows-desktop-wallpaper"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            per_monitor: true,
            live: false,
        }
    }

    fn monitors(&self) -> Result<Vec<Monitor>, PlatformError> {
        let count = self.ask(|dw| unsafe { dw.GetMonitorDevicePathCount() })?;
        let mut out = Vec::new();
        for i in 0..count {
            let id = take_pwstr(self.ask(|dw| unsafe { dw.GetMonitorDevicePathAt(i) })?);
            // Detached monitors stay in the list but have no rectangle.
            let at = HSTRING::from(id.as_str());
            let Ok(r) = self.ask(|dw| unsafe { dw.GetMonitorRECT(&at) }) else {
                continue;
            };
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if id.is_empty() || w <= 0 || h <= 0 {
                continue;
            }
            out.push(Monitor {
                id,
                x: r.left,
                y: r.top,
                width: w as u32,
                height: h as u32,
                // The primary monitor's top-left is the virtual screen origin.
                primary: r.left == 0 && r.top == 0,
                // Windows arranges displays in physical pixels.
                scale: 1,
            });
        }
        sort_monitors(&mut out);
        Ok(out)
    }

    fn current(&self, monitor: &Monitor) -> Result<Option<PathBuf>, PlatformError> {
        let id = HSTRING::from(monitor.id.as_str());
        let p = self.ask(|dw| unsafe { dw.GetWallpaper(&id) })?;
        let s = take_pwstr(p);
        Ok((!s.is_empty()).then(|| PathBuf::from(s)))
    }

    fn set_static(&self, monitor: &Monitor, path: &Path) -> Result<(), PlatformError> {
        if !path.is_absolute() {
            return Err(PlatformError::Os(format!(
                "wallpaper path must be absolute: {}",
                path.display()
            )));
        }
        // Our images match each monitor's size, so Fill shows them 1:1; it also
        // covers the monitor if its mode changed since rendering.
        self.ask(|dw| unsafe { dw.SetPosition(DWPOS_FILL) })?;
        let (id, path) = (
            HSTRING::from(monitor.id.as_str()),
            HSTRING::from(path.as_os_str()),
        );
        self.ask(|dw| unsafe { dw.SetWallpaper(&id, &path) })
    }

    fn snapshot(&self) -> Result<Snapshot, PlatformError> {
        let mut monitors = Vec::new();
        for m in self.monitors()? {
            // One that won't say is left out (not taken for "no image"):
            // what was saved for it stays.
            if let Ok(current) = self.current(&m) {
                monitors.push((m.id, current));
            }
        }
        let position = self.ask(|dw| unsafe { dw.GetPosition() }).ok().map(|p| p.0);
        Ok(Snapshot { monitors, position })
    }

    fn restore(&self, snapshot: &Snapshot) -> Result<(), PlatformError> {
        let connected = self.monitors()?;
        if let Some(p) = snapshot.position {
            self.ask(|dw| unsafe { dw.SetPosition(DESKTOP_WALLPAPER_POSITION(p)) })?;
        }
        // Every monitor gets its own back, even when one fails.
        let mut first_error = None;
        for (id, path) in &snapshot.monitors {
            if !connected.iter().any(|m| &m.id == id) {
                continue;
            }
            // An image that is gone can't come back: that monitor keeps
            // what it shows.
            if path.as_deref().is_some_and(|p| !p.exists()) {
                continue;
            }
            // An empty path means "no image" (the background colour).
            let path = path.as_deref().map(|p| p.as_os_str()).unwrap_or_default();
            let (id, path) = (HSTRING::from(id.as_str()), HSTRING::from(path));
            if let Err(e) = self.ask(|dw| unsafe { dw.SetWallpaper(&id, &path) }) {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_folders_exist_and_theme_reads() {
        for dir in [roaming_app_data(), pictures()] {
            let dir = dir.expect("known folder");
            assert!(dir.is_absolute(), "{}", dir.display());
        }
        // Present on Windows 10 1809+; either answer is fine.
        let _ = apps_use_dark_theme();
    }

    #[test]
    fn reads_the_login_items_without_changing_them() {
        // Read-only: whatever is registered (often nothing) must read cleanly.
        let _ = start_at_login_command();
    }

    /// Writes the user's login items, so it only runs when asked:
    /// `cargo test -p clairlune-platform -- --ignored`. Restores what was there.
    #[test]
    #[ignore]
    fn login_item_round_trip() {
        let before = start_at_login_command();
        let fake = r#""C:\nowhere\clairlune-test.exe""#;
        set_start_at_login_command(Some(fake)).unwrap();
        assert_eq!(start_at_login_command().as_deref(), Some(fake));
        set_start_at_login_command(before.as_deref()).unwrap();
        assert_eq!(start_at_login_command(), before);
        // Removing a value that isn't there is fine.
        if before.is_none() {
            set_start_at_login_command(None).unwrap();
        }
    }

    #[test]
    fn local_app_data_exists() {
        let dir = local_app_data().expect("Local AppData");
        assert!(dir.is_absolute() && dir.is_dir(), "{}", dir.display());
    }

    /// Read-only: lists monitors and reads their wallpapers. CI machines may
    /// have no desktop; then the host or the list is simply empty.
    #[test]
    fn monitors_have_ids_and_sizes() {
        init_dpi_awareness();
        let Ok(host) = WindowsHost::new() else {
            return;
        };
        let Ok(list) = host.monitors() else {
            return;
        };
        let mut ids: Vec<&str> = list.iter().map(|m| m.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), list.len(), "monitor ids are unique");
        assert!(list.iter().filter(|m| m.primary).count() <= 1);
        if let Some(first) = list.first() {
            assert!(first.width > 0 && first.height > 0);
            assert!(host.current(first).is_ok());
        }
    }
}
