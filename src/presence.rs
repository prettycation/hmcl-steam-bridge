// The experimental package contains the sender and game agent alongside the bridge.
use crate::Result;
use std::{env, fs, path::{Path, PathBuf}, process::{Child, Command, Stdio},
          os::windows::process::CommandExt, thread::sleep, time::{Duration, Instant}};

pub fn configure(cmd: &mut Command, dir: &Path) -> Result<()> {
    let jar = env::current_exe()?.with_file_name("minecraft-presence-agent.jar");
    if !jar.is_file() { return Ok(()); }
    let path = jar.to_str().ok_or("Invalid game agent path")?;
    if path.contains(['=', '"']) { return Err("Invalid game agent path".into()); }
    let mut opts = env::var_os("JAVA_TOOL_OPTIONS").unwrap_or_default();
    opts.push(format!(" \"-javaagent:{path}\""));
    cmd.env("JAVA_TOOL_OPTIONS", opts)
       .env("HMCL_STEAM_PRESENCE_DIR", dir);
    Ok(())
}

pub struct Sender {
    child: Child,
    dir: PathBuf,
}

impl Sender {
    pub fn start(dir: &Path, pid: u32) -> Result<Option<Self>> {
        let script = env::current_exe()?.with_file_name("probe.cjs");
        if !script.is_file() || !script.with_file_name("minecraft-presence-agent.jar").is_file() {
            return Ok(None);
        }
        let child = Command::new("node.exe")
            .arg(&script).arg("background")
            .env("HMCL_STEAM_PRESENCE_DIR", dir)
            .env("HMCL_STEAM_PRESENCE_PID", pid.to_string())
            .current_dir(script.parent().unwrap())
            .creation_flags(0x08000000)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn()?;
        Ok(Some(Self { child, dir: dir.to_owned() }))
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        let _ = fs::write(self.dir.join("stop"), "");
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Err(_) => break,
                _ => sleep(Duration::from_millis(100)),
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
