#![recursion_limit = "512"]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod performance;
#[cfg(any(windows,test))]
mod patch_logic;
#[cfg(windows)]
mod browser;
#[cfg(windows)]
mod adfilter;
#[cfg(windows)]
mod external_links;
#[cfg(any(windows,test))]
mod local_file;
#[cfg(windows)]
mod file_drag;
#[cfg(windows)]
mod extensions;
#[cfg(windows)]
mod transfer;
#[cfg(windows)]
mod avatar;
#[cfg(windows)]
mod sounds;
#[cfg(windows)]
mod lock;
#[cfg(windows)]
mod opera;
#[cfg(windows)]
mod vault;
#[cfg(windows)]
mod oauth;
#[cfg(windows)]
mod default_browser;
#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod updater;
#[cfg(windows)]
mod update_http;

#[cfg(windows)]
fn main() {
    if updater::helper_entry(){return}
    let _update_guard=updater::instance_guard();
    if let Err(e) = browser::run() {
        use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
        #[link(name = "user32")]
        extern "system" { fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, flags: u32) -> i32; }
        let msg = format!("Не удалось выполнить запуск Z Browser.\n\n{e}\n\nЕсли ошибка относится к WebView2, проверьте наличие Runtime.");
        let wide = |s: &str| OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        unsafe { MessageBoxW(0, wide(&msg).as_ptr(), wide("Z Browser").as_ptr(), 0x10); }
    }
}
#[cfg(not(windows))]
fn main() { eprintln!("Z Browser 0.3.15 is intended for Windows x64."); }
