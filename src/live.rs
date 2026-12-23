use crate::{hmcl, launch, Result};
use std::{env, fs, path::{Path,PathBuf}, process::Command};

pub struct Session {
    dir: tempfile::TempDir,
    id: Option<String>,
    list: bool,
}

impl Session {
    pub fn configure(&self, cmd: &mut Command) -> Result<()> {
        let jar = env::current_exe()?.with_file_name("hmcl-steam-agent.jar");
        if !jar.is_file() {
            return Err("Keep hmcl-steam-agent.jar next to hmcl-steam.exe.".into());
        }
        let path = jar.to_str().ok_or("Invalid agent path")?;
        if path.contains('=') { return Err("The agent path cannot contain '='.".into()); }
        let opts = env::var("HMCL_JAVA_OPTS").unwrap_or_default();
        cmd.env("HMCL_JAVA_OPTS",format!("\"-javaagent:{path}\" {opts}"))
            .env("HMCL_STEAM_SESSION",self.dir.path())
            .env("HMCL_STEAM_MODE",if self.list {"list"} else {"play"})
            .env_remove("HMCL_STEAM_ID");
        if let Some(id) = &self.id { cmd.env("HMCL_STEAM_ID",id); }
        if !self.list { crate::presence::configure(cmd, self.dir.path())?; }
        Ok(())
    }

    pub fn start_sender(&self, pid: u32, agent_arg: bool) -> Result<Option<crate::presence::Sender>> {
        if self.list { return Ok(None); }
        crate::presence::Sender::start(self.dir.path(), pid, agent_arg)
    }

    pub fn hook_status(&self) -> Option<String> {
        fs::read_to_string(self.dir.path().join("presence-hook")).ok()
    }

    pub fn requested(&self) -> Option<String> {
        fs::read_to_string(self.dir.path().join("requested")).ok().filter(|s| !s.is_empty())
    }

    pub fn done(&self, seconds: u64) -> Result<bool> {
        let dir = self.dir.path();
        if dir.join("error").exists() {
            return Err("HMCL integration failed. Check HMCL compatibility and sign-in status.".into());
        }
        if dir.join("cancel").exists() { return Ok(true); }
        if self.list && dir.join("instances").exists() {
            print!("{}",fs::read_to_string(dir.join("instances"))?);
            return Ok(true);
        }
        if seconds > 180 && (self.list || !dir.join("ready").exists()) {
            return Err("HMCL did not respond. Close existing HMCL sessions and retry.".into());
        }
        Ok(false)
    }
}

fn parse(args: &[String]) -> Result<(Option<&String>,Option<String>)> {
    let mut exe = None;
    let mut id = None;
    for pair in args.chunks(2) {
        match pair {
            [flag,value] if flag=="--hmcl" && exe.is_none() => exe = Some(value),
            [flag,value] if flag=="--id" && id.is_none() && !value.is_empty()
                && !value.contains(['"', '\r','\n','\\','/']) => id = Some(value.clone()),
            _ => return Err("Expected [--hmcl <HMCL.exe>] [--id <instance>]".into()),
        }
    }
    Ok((exe, id))
}

fn resolve(exe: Option<&String>) -> Result<PathBuf> {
    let path = hmcl(exe)
        .ok_or("HMCL missing or invalid. Set --hmcl to the real HMCL executable, not hmcl-steam.exe.")?;
    Ok(std::path::absolute(path)?)
}

fn options(path: Option<&Path>, id: Option<&str>) -> String {
    let mut result = String::from("live");
    if let Some(path) = path { result.push_str(&format!(" --hmcl \"{}\"",path.display())); }
    if let Some(name) = id { result.push_str(&format!(" --id \"{name}\"")); }
    result
}

pub fn shortcut_options(args: &[String]) -> Result<String> {
    let (exe,id) = parse(args)?;
    let path = exe.map(|p| resolve(Some(p))).transpose()?;
    Ok(options(path.as_deref(),id.as_deref()))
}

pub fn run(args: &[String], list: bool) -> Result<()> {
    let (exe,id) = parse(args)?;
    let path = resolve(exe)?;
    if list && id.is_some() { return Err("live-list takes no --id".into()); }
    let session = Session { dir: tempfile::tempdir()?, id, list };
    launch(&path,Some(&session))
}

#[test]
fn quotes_non_ascii_names_and_paths() {
    assert_eq!(options(Some(Path::new("My Games/HMCL.exe")),Some("原版 1.21")),
        "live --hmcl \"My Games/HMCL.exe\" --id \"原版 1.21\"");
    assert!(parse(&["--id".into(),"a\"b".into()]).is_err());
}
