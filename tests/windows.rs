use std::{fs, path::Path, process::Command, thread::sleep, time::Duration};

const CLI: &str = env!("CARGO_BIN_EXE_hmcl-steam");

#[test]
fn install_into_an_isolated_steam_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("userdata/42/config");
    fs::create_dir_all(&dir).unwrap();
    let hmcl = tmp.path().join("模拟 HMCL.exe");
    fs::write(&hmcl, []).unwrap();
    let file = dir.join("shortcuts.vdf");
    let old = b"\0shortcuts\0\x08\x08";
    fs::write(&file,old).unwrap();
    let add = || Command::new(CLI).env("HMCL_STEAM_NO_ART","1").env("STEAM_DIR",tmp.path())
        .args(["add","42"]).arg(&hmcl).output().unwrap();
    let first = add();
    assert!(first.status.success(), "{}",String::from_utf8_lossy(&first.stderr));
    let bytes = fs::read(&file).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("模拟 HMCL.exe"));
    let backup = fs::read_dir(dir).unwrap().flatten().find(|e| e.path().extension().unwrap()=="bak").unwrap();
    assert_eq!(fs::read(backup.path()).unwrap(),old);
    assert!(add().status.success());
    assert_eq!(fs::read(file).unwrap(),bytes);
}

#[test]
fn tracks_a_game_that_outlives_its_launcher() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("mock.rs"), r#"
        fn main() {
            if std::env::args().len() == 1 {
                std::process::Command::new(std::env::current_dir().unwrap().join("javaw.exe"))
                    .args(["--gameDir",".","--assetsDir","assets"]).spawn().unwrap();
            } else {
                std::thread::sleep(std::time::Duration::from_secs(3));
                std::fs::write("done", []).unwrap();
            }
        }
    "#).unwrap();
    assert!(Command::new("rustc").current_dir(dir).args(["mock.rs","-o","HMCL.exe"]).status().unwrap().success());
    fs::copy(dir.join("HMCL.exe"),dir.join("javaw.exe")).unwrap();
    let mut child = Command::new(CLI).env("HMCL_STEAM_NO_ART","1").arg("launch").arg(dir.join(Path::new("HMCL.exe"))).spawn().unwrap();
    for _ in 0..100 {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success() && dir.join("done").exists());
            return;
        }
        sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    panic!("bridge did not exit");
}

#[test]
fn direct_launch_and_menu_share_one_steam_entry() {
    let root = tempfile::tempdir().unwrap();
    let scripts = root.path().join("hmcl-steam/instances");
    let config = root.path().join("userdata/42/config");
    fs::create_dir_all(&scripts).unwrap();
    fs::create_dir_all(&config).unwrap();
    let name = "模组 & 1.21 !";
    fs::write(scripts.join(format!("{name}.bat")), b"@echo off\r\necho done>ran.txt\r\npause\r\n").unwrap();
    let run = |args: &[&str]| Command::new(CLI).env("HMCL_STEAM_NO_ART","1").env("LOCALAPPDATA",root.path())
        .env("STEAM_DIR",root.path()).args(args).output().unwrap();
    assert!(!run(&["play","..\\untrusted"]).status.success());
    assert!(!run(&["add","42","--instance","missing"]).status.success());
    let game = run(&["play",name]);
    assert!(game.status.success(), "{game:?}");
    assert!(scripts.join("ran.txt").exists());
    assert!(run(&["add","42","--menu"]).status.success());
    let file = config.join("shortcuts.vdf");
    let before = fs::read(&file).unwrap();
    assert!(run(&["add","42","--instance",name]).status.success());
    assert!(String::from_utf8_lossy(&fs::read(&file).unwrap()).contains(&format!("play \"{name}\"")));
    assert!(run(&["add","42","--menu"]).status.success());
    assert_eq!(before,fs::read(file).unwrap());
}

#[test]
fn picker_selects_the_second_item_without_showing_a_dialog() {
    let script = include_str!("../src/picker.ps1").replace("switch ($form.ShowDialog())",
        "$list.SelectedIndex = 1\nswitch ('OK')");
    let result = Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-STA","-Command",&script])
        .env("HMCL_STEAM_CHOICES","模组 & 1.21 !\nVanilla").output().unwrap();
    assert!(result.status.success(),"{result:?}");
    assert_eq!(result.stdout,b"1");
}

#[test]
fn live_scoop_detection_and_shortcut_switching() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("apps/HMCL-dev.HMCL/current/app");
    let config = root.path().join("userdata/42/config");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&config).unwrap();
    fs::write(dir.join("hmcl.exe"), []).unwrap();
    let run = |args: &[&str]| Command::new(CLI).env("HMCL_STEAM_NO_ART","1").env("SCOOP",root.path())
        .env_remove("HMCL_STEAM_HMCL").env("STEAM_DIR",root.path()).args(args).output().unwrap();
    assert!(run(&["add","42","--live"]).status.success());
    let file = config.join("shortcuts.vdf");
    let before = fs::read(&file).unwrap();
    assert!(String::from_utf8_lossy(&before).contains("LaunchOptions\0live\0"));
    assert!(run(&["add","42","--live","--id","原版 1.21"]).status.success());
    assert!(String::from_utf8_lossy(&fs::read(&file).unwrap()).contains("LaunchOptions\0live --id \"原版 1.21\"\0"));
    let exe = dir.join("hmcl.exe");
    assert!(run(&["add","42","--live","--hmcl",exe.to_str().unwrap()]).status.success());
    let pinned = fs::read(&file).unwrap();
    assert!(String::from_utf8_lossy(&pinned).contains("LaunchOptions\0live --hmcl \""));
    assert!(!run(&["add","42","--live","--hmcl",CLI]).status.success());
    assert_eq!(pinned, fs::read(&file).unwrap());
    assert!(run(&["add","42","--live"]).status.success());
    assert_eq!(before,fs::read(file).unwrap());
}

#[test]
fn detection_skips_the_bridge_and_its_aliases() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let app = dir.join("apps/prettycation.hmcl-steam-bridge/current/app");
    fs::create_dir_all(&app).unwrap();
    let bridge = app.join("hmcl-steam.exe");
    fs::copy(CLI, &bridge).unwrap();
    fs::create_dir_all(dir.join("userdata")).unwrap();
    let alias = app.join("HMCL-1.exe");
    fs::hard_link(&bridge, &alias).unwrap();
    let detect = || {
        let mut cmd = Command::new(&bridge);
        for key in ["STEAM_DIR", "SCOOP", "SCOOP_GLOBAL", "USERPROFILE", "ProgramData"] {
            cmd.env(key, dir);
        }
        cmd.env_remove("HMCL_STEAM_HMCL").arg("detect");
        cmd
    };
    let check = |result: std::process::Output, expected: &str| {
        assert!(result.status.success(), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stdout).contains(expected), "{result:?}");
    };
    check(detect().output().unwrap(), "HMCL: None");
    let launcher = dir.join("apps/HMCL-dev.HMCL/current/app");
    fs::create_dir_all(&launcher).unwrap();
    fs::write(launcher.join("HMCL-3.17.3.exe"), []).unwrap();
    check(detect().output().unwrap(), "HMCL-3.17.3.exe");
    check(detect().arg(&bridge).output().unwrap(), "HMCL: None");
    check(detect().env("HMCL_STEAM_HMCL", alias).output().unwrap(), "HMCL: None");
    let nested = Command::new(&bridge).env("HMCL_STEAM_CHILD", "1").output().unwrap();
    assert!(String::from_utf8_lossy(&nested.stderr).contains("Recursive bridge launch blocked"));
}

#[test]
fn add_live_uses_the_only_steam_account() {
    let root = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| Command::new(CLI).env("HMCL_STEAM_NO_ART","1").env("STEAM_DIR", root.path())
        .args(args).output().unwrap();
    let users = root.path().join("userdata");
    for name in ["0/config", "temp/config", "001/config", "123"] {
        fs::create_dir_all(users.join(name)).unwrap();
    }
    let empty = run(&["add", "--live"]);
    assert!(!empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stderr).contains("No Steam account"));
    let config = users.join("42/config");
    fs::create_dir_all(&config).unwrap();
    let result = run(&["add", "--live"]);
    assert!(result.status.success(), "{result:?}");
    let file = config.join("shortcuts.vdf");
    let before = fs::read(&file).unwrap();
    assert!(String::from_utf8_lossy(&before).contains("LaunchOptions\0live\0"));
    assert!(run(&["add","--live","--id","Fabric"]).status.success());
    let saved = fs::read(&file).unwrap();
    assert!(String::from_utf8_lossy(&saved).contains("live --id \"Fabric\""));
    fs::create_dir_all(users.join("73/config")).unwrap();
    assert!(run(&["add","73","--live"]).status.success());
    assert_eq!(saved, fs::read(&file).unwrap());
    assert!(users.join("73/config/shortcuts.vdf").exists());
}

#[test]
fn account_picker_preselects_the_recent_second_entry() {
    let script = include_str!("../src/picker.ps1").replace("switch ($form.ShowDialog())",
        "if ($play.Text -ne 'Select' -or $list.Items.Count -ne 2) { throw 'Wrong picker' }\nswitch ('OK')");
    let result = Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-STA","-Command",&script])
        .env("HMCL_STEAM_SELECTED","1")
        .env("HMCL_STEAM_PICKER","accounts").env("HMCL_STEAM_CHOICES","白蜜柑   (42)\n白蜜柑   (73)   [Most recent]").output().unwrap();
    assert!(result.status.success(),"{result:?}");
    assert_eq!(result.stdout,b"1");
}
