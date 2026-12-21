use crate::Result;
use std::{env, fs, path::PathBuf, process::{Command, Stdio}, os::windows::process::CommandExt};

fn folder() -> Result<PathBuf> {
    let dir = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Missing LOCALAPPDATA")?)
        .join("hmcl-steam").join("instances");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn system() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("SystemRoot").ok_or("Missing SystemRoot")?).join("System32"))
}

pub fn open_folder() -> Result<()> {
    let dir = folder()?;
    println!("{}", dir.display());
    Command::new(system()?.parent().unwrap().join("explorer.exe")).arg(dir).spawn()?;
    Ok(())
}

fn entries() -> Result<Vec<(String, PathBuf)>> {
    let mut items = vec![];
    for entry in fs::read_dir(folder()?)? {
        let entry = entry?;
        let p = entry.path();
        if entry.file_type()?.is_file() && p.extension().is_some_and(|s| s.eq_ignore_ascii_case("bat")) {
            if let Some(name) = p.file_stem().and_then(|s| s.to_str()) {
                items.push((name.to_owned(),p));
            }
        }
    }
    items.sort();
    Ok(items)
}

pub fn list() -> Result<()> {
    println!("{}", folder()?.display());
    for (name,_) in entries()? { println!("{name}"); }
    Ok(())
}

fn lookup(name: &str) -> Result<PathBuf> {
    entries()?.into_iter().find(|(key,_)| key==name).map(|(_,p)|p)
        .ok_or_else(|| "Unknown instance. Run hmcl-steam list to see exported names.".into())
}

pub fn options(name: &str) -> Result<String> {
    lookup(name)?;
    Ok(format!("play \"{name}\""))
}

pub fn play(name: &str) -> Result<()> {
    let path = lookup(name)?;
    // Pass the path as data, without interpolating names into shell commands.
    // HMCL exports a synchronous java invocation followed by pause. EOF skips pause.
    let status = Command::new(system()?.join("cmd.exe"))
        .current_dir(path.parent().unwrap())
        .args(["/d","/v:off","/s","/c"])
        .creation_flags(0x08000000)
        .raw_arg(r#"""%HMCL_STEAM_SCRIPT%"""#)
        .env("HMCL_STEAM_SCRIPT", &path)
        .stdin(Stdio::null()).status()?;
    if !status.success() { return Err(format!("Launch script exited with {status}").into()); }
    Ok(())
}

pub fn menu() -> Result<()> {
    let items = entries()?;
    let names = items.iter().map(|(n,_)| n.as_str()).collect::<Vec<_>>().join("\n");
    match pick(&names, None)?.as_str() {
        "" => Ok(()),
        "folder" => open_folder(),
        index => play(&items.get(index.parse::<usize>()?).ok_or("Invalid selection")?.0),
    }
}

pub fn pick(names: &str, account_index: Option<usize>) -> Result<String> {
    if names.encode_utf16().count() > 30000 { return Err("Too many choices".into()); }
    let result = Command::new(system()?.join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoLogo","-NoProfile","-NonInteractive","-STA","-Command",include_str!("picker.ps1")])
        .creation_flags(0x08000000)
        .env("HMCL_STEAM_PICKER", if account_index.is_some() { "accounts" } else { "instances" })
        .env("HMCL_STEAM_SELECTED", account_index.unwrap_or(0).to_string())
        .env("HMCL_STEAM_CHOICES",names).output()?;
    if !result.status.success() { return Err("Could not open the Windows picker".into()); }
    Ok(std::str::from_utf8(&result.stdout)?.trim().to_owned())
}
