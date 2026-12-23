#![windows_subsystem = "windows"]

use std::{env, fs, io, os::windows::{fs::OpenOptionsExt, process::CommandExt}, path::Path, process::{Command, Stdio}, thread::sleep, time::{Duration, Instant}};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

const NO_WINDOW: u32 = 0x08000000;

// Windows CommandLineToArgvW / CRT-compatible quoting for ShellExecute parameters.
fn quote(arg: &str) -> String {
    let mut result = String::from("\"");
    let mut slash = 0;
    for ch in arg.chars() {
        if ch == '\\' { slash += 1; continue; }
        result.extend(std::iter::repeat('\\').take(if ch == '"' { slash * 2 + 1 } else { slash }));
        slash = 0;
        result.push(ch);
    }
    result.extend(std::iter::repeat('\\').take(slash * 2));
    result.push('"');
    result
}

fn is_steam_activity_var(key: &str) -> bool {
    matches!(key.to_ascii_lowercase().as_str(), "steamappid" | "steamgameid" | "steamoverlaygameid" | "steamclientlaunch" | "steamappuser" | "steamuser" | "steamtenfoot")
}

fn handoff(exe: &Path, args: &[String]) -> io::Result<bool> {
    let mut params = vec!["__live-worker".to_owned(), std::process::id().to_string()];
    params.extend_from_slice(args);
    let command_line = params.iter().map(|s| quote(s)).collect::<Vec<_>>().join(" ");
    let ps = Path::new(&env::var_os("SystemRoot").ok_or_else(|| io::Error::other("SystemRoot missing"))?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let error = tempfile::NamedTempFile::new()?;
    let mut child = Command::new(ps)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-STA", "-Command", include_str!("handoff.ps1")])
        .env("HMCL_STEAM_HANDOFF_EXE", exe)
        .env("HMCL_STEAM_HANDOFF_ARGS", command_line)
        .env("HMCL_STEAM_HANDOFF_DIR", exe.parent().unwrap())
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(error.reopen()?)
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() { return Ok(true); }
            let detail = fs::read_to_string(error.path()).unwrap_or_default();
            return Err(io::Error::other(format!("Explorer handoff failed: {detail}")));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("Explorer handoff timed out"));
        }
        sleep(Duration::from_millis(100));
    }
}

fn process_snapshot(sys: &mut System) {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
}

fn detached_worker(exe: &Path, args: &[String], stub: u32) -> io::Result<bool> {
    let mut sys = System::new();
    process_snapshot(&mut sys);
    let self_pid = Pid::from_u32(std::process::id());
    let stub_pid = Pid::from_u32(stub);
    let parent = sys.process(self_pid).and_then(|p| p.parent());
    // Reject a worker started inside the shortcut's own process tree.
    let mut cursor = parent;
    let mut child_start = sys.process(self_pid).map(|p| p.start_time()).unwrap_or(u64::MAX);
    for _ in 0..32 {
        let Some(pid) = cursor else { break };
        let Some(p) = sys.process(pid) else { break };
        if p.start_time() > child_start { break; } // parent PID was reused
        if pid == stub_pid { return Err(io::Error::other("Worker is still a shortcut descendant")); }
        if p.name().to_string_lossy().eq_ignore_ascii_case("steam.exe") {
            return Err(io::Error::other("Worker is still a Steam descendant"));
        }
        child_start = p.start_time();
        cursor = p.parent();
    }
    let parent_name = parent.and_then(|pid| sys.process(pid)).map(|p| p.name().to_string_lossy().into_owned()).unwrap_or_else(|| "unknown".into());

    // The shortcut is only a trigger. Wait for its exit before starting any game.
    let deadline = Instant::now() + Duration::from_secs(30);
    let original_start = sys.process(stub_pid).map(|p| p.start_time());
    while original_start.is_some() && sys.process(stub_pid).map(|p| p.start_time()) == original_start {
        if Instant::now() >= deadline { return Err(io::Error::other("Shortcut did not exit")); }
        sleep(Duration::from_millis(150));
        sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[stub_pid]), true, ProcessRefreshKind::nothing());
    }

    // Since Steam's Play button no longer follows the detached game, reject
    // duplicate launches while this worker is selecting or tracking a game.
    let root = Path::new(&env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("LOCALAPPDATA missing"))?)
        .join("HMCL-Steam-Bridge").join("PresenceProbe");
    fs::create_dir_all(&root)?;
    let _lock = match fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(root.join("shortcut.lock")) {
        Ok(lock) => lock,
        Err(e) if e.raw_os_error() == Some(32) => return Ok(true), // already running
        Err(e) => return Err(e),
    };
    // Let the Steam client process its shortcut exit before the independent
    // client announces the game. This delay does not hold Steam's process open.
    sleep(Duration::from_secs(5));
    let mut cmd = quiet_command(exe, args);
    let inherited_steam = env::vars_os().any(|(key,_)| is_steam_activity_var(&key.to_string_lossy()));
    for (key,_) in env::vars_os() {
        if is_steam_activity_var(&key.to_string_lossy()) { cmd.env_remove(key); }
    }
    cmd.env("HMCL_STEAM_LAUNCH_MODE", "explorer")
        .env("HMCL_STEAM_WORKER_PARENT", parent_name)
        .env("HMCL_STEAM_SHORTCUT_PID", stub.to_string())
        .env("HMCL_STEAM_INHERITED_ACTIVITY", if inherited_steam {"present"} else {"absent"});
    Ok(cmd.status()?.success())
}

fn quiet_command(exe: &Path, args: &[String]) -> Command {
    let mut cmd = Command::new(exe.with_file_name("hmcl-steam.exe"));
    cmd.args(args)
        .creation_flags(NO_WINDOW)
        .env("HMCL_STEAM_QUIET", "1")
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd
}

fn run() -> io::Result<bool> {
    let exe = env::current_exe()?;
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "__live-worker") {
        let stub = args.get(1).and_then(|arg| arg.parse::<u32>().ok()).filter(|pid| *pid != 0 && *pid != std::process::id())
            .ok_or_else(|| io::Error::other("Invalid shortcut process"))?;
        if args.get(2).map(String::as_str) != Some("live") {
            return Err(io::Error::other("Invalid worker request"));
        }
        return detached_worker(&exe, &args[2..], stub);
    }
    // Only the experimental package has the independent presence sender.
    // Direct CLI calls and the normal bridge remain unchanged.
    if args.first().map(String::as_str) == Some("live") && exe.with_file_name("probe.cjs").is_file() && exe.with_file_name("minecraft-presence-agent.jar").is_file() {
        return handoff(&exe, &args);
    }
    Ok(quiet_command(&exe, &args).status()?.success())
}

fn main() {
    let result = run();
    if !matches!(result, Ok(true)) {
        if let Ok(exe) = env::current_exe() {
            let _ = fs::write(exe.with_file_name("handoff-error.txt"), format!("{result:?}"));
        }
        let body: Vec<_> = "Minecraft launch or Explorer handoff failed. Run hmcl-steam live in a terminal for details.\0".encode_utf16().collect();
        let title: Vec<_> = "HMCL Steam Bridge\0".encode_utf16().collect();
        unsafe { MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_ICONERROR); }
        std::process::exit(1);
    }
}

#[test]
fn quote_windows_arguments() {
    assert_eq!(quote("带空格的实例"), "\"带空格的实例\"");
    assert_eq!(quote(r#"C:\My Games\"#), r#""C:\My Games\\""#);
    assert_eq!(quote(r#"a"b"#), r#""a\"b""#);
}
