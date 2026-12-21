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
    let add = || Command::new(CLI).env("STEAM_DIR",tmp.path())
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
    let mut child = Command::new(CLI).arg("launch").arg(dir.join(Path::new("HMCL.exe"))).spawn().unwrap();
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
