use std::{env, fs, thread::sleep, time::Duration};

fn main() {
    let exe = env::current_exe().unwrap();
    let args = env::args().skip(1).collect::<Vec<_>>();
    let output = [
        args.join("\n"),
        env::var("HMCL_STEAM_LAUNCH_MODE").unwrap_or_default(),
        env::var("HMCL_STEAM_WORKER_PARENT").unwrap_or_default(),
        env::var("HMCL_STEAM_SHORTCUT_PID").unwrap_or_default(),
        env::var("HMCL_STEAM_INHERITED_ACTIVITY").unwrap_or_default(),
        format!("SteamAppId={}", env::var("SteamAppId").unwrap_or_default()),
        format!("marker={}", env::var("HMCL_STEAM_TEST_INHERITED").unwrap_or_default()),
    ].join("\n");
    fs::write(exe.with_file_name("handoff-result.txt"), output).unwrap();
    sleep(Duration::from_secs(4));
}
