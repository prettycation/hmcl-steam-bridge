#![windows_subsystem = "windows"]

use std::{env, io, os::windows::process::CommandExt, process::{Command, Stdio}};
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

fn run() -> io::Result<bool> {
    let exe = env::current_exe()?.with_file_name("hmcl-steam.exe");
    let status = Command::new(exe)
        .args(env::args_os().skip(1))
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .env("HMCL_STEAM_QUIET", "1")
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

fn main() {
    if !matches!(run(), Ok(true)) {
        let body: Vec<_> = "Minecraft launch failed. Run hmcl-steam live in a terminal for details.\0".encode_utf16().collect();
        let title: Vec<_> = "HMCL Steam Bridge\0".encode_utf16().collect();
        unsafe { MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_ICONERROR); }
        std::process::exit(1);
    }
}
