mod profiles;
mod presence;
mod live;
mod instances;
mod window;
mod shortcuts;
use std::{collections::HashMap, env, fs, path::{Path, PathBuf}, process::Command,
          thread::sleep, time::{Duration, Instant}};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "hmcl-steam [launch|detect|doctor] [HMCL.exe]
hmcl-steam live [--hmcl <HMCL.exe>] [--id <instance>]
hmcl-steam live-list [--hmcl <HMCL.exe>]
hmcl-steam add [account] --live [--replace-bridge] [--hmcl <HMCL.exe>] [--id <instance>]
hmcl-steam folder | list [<.minecraft>] | menu | play <instance>
hmcl-steam add [account] --menu | --instance <instance>
hmcl-steam add [account] [HMCL.exe]
Set HMCL_STEAM_HMCL or STEAM_DIR to override automatic detection.
No arguments: open HMCL and track the first Minecraft session.";

fn valid_launcher(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && !path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("hmcl-steam.exe") || name.eq_ignore_ascii_case("hmcl-steam-gui.exe"))
        // Compare file identities so junctions and hard links cannot hide self-launch.
        && matches!(env::current_exe().and_then(|exe| same_file::is_same_file(path, exe)), Ok(false))
}

fn hmcl(explicit: Option<&String>) -> Option<PathBuf> {
    if let Some(p) = explicit.map(PathBuf::from).or_else(|| env::var_os("HMCL_STEAM_HMCL").map(PathBuf::from)) {
        return valid_launcher(&p).then_some(p);
    }
    let mut dirs = Vec::new();
    if let Ok(p) = env::current_exe() { dirs.push(p.parent()?.to_owned()); }
    let mut roots: Vec<_> = ["SCOOP", "SCOOP_GLOBAL"].iter().filter_map(env::var_os).map(PathBuf::from).collect();
    if let Some(p) = env::var_os("USERPROFILE") { roots.push(PathBuf::from(p).join("scoop")); }
    if let Some(p) = env::var_os("ProgramData") { roots.push(PathBuf::from(p).join("scoop")); }
    for root in roots {
        for name in ["HMCL-dev.HMCL","hmcl", "hmcl-dev", "hmcl-portable"] {
            dirs.push(root.join("apps").join(name).join("current/app"));
            dirs.push(root.join("apps").join(name).join("current"));
        }
    }
    for dir in dirs {
        if valid_launcher(&dir.join("HMCL.exe")) { return Some(dir.join("HMCL.exe")); }
        let mut matches = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_ascii_lowercase();
            name.strip_prefix("hmcl-").is_some_and(|suffix| suffix.starts_with(|c: char| c.is_ascii_digit()))
                && valid_launcher(p)
        });
        if let Some(p) = matches.next() {
            if matches.next().is_none() { return Some(p); }
        }
    }
    None
}

fn steam() -> Option<PathBuf> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    if let Some(p) = env::var_os("STEAM_DIR") { return Some(p.into()); }
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    key.get_value::<String,_>("SteamPath").ok().map(PathBuf::from)
}

fn game(args: &[std::ffi::OsString]) -> bool {
    let has = |s: &str| args.iter().any(|a| a == s);
    has("--gameDir") && (has("--assetIndex") || has("--assetsDir") || has("--accessToken"))
}

// Keep observed parent identities across snapshots, even if HMCL exits before Java.
fn extend(tree: &mut HashMap<Pid,u64>, rows: &[(Pid,Option<Pid>,u64)]) {
    for &(pid,_,start) in rows {
        if tree.get(&pid).is_some_and(|&old| old != 0 && old != start) { tree.remove(&pid); }
    }
    loop {
        let n = tree.len();
        for &(pid,parent,start) in rows {
            if tree.get(&pid)==Some(&0) || parent.and_then(|p| tree.get(&p)).is_some_and(|&t| t<=start) {
                tree.insert(pid,start);
            }
        }
        if n == tree.len() { break; }
    }
}

fn launch(path: &Path, session: Option<&live::Session>) -> Result<()> {
    let path = std::path::absolute(path)?;
    if !valid_launcher(&path) {
        return Err("Invalid HMCL executable. Select the actual HMCL launcher.".into());
    }
    let mut command = Command::new(&path);
    if env::var_os("HMCL_STEAM_QUIET").is_some() {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    // A shim or renamed copy can have a different file identity.
    command.env("HMCL_STEAM_CHILD", "1");
    command.current_dir(path.parent().unwrap());
    if let Some(s) = session { s.configure(&mut command)?; }
    let mut child = command.spawn()?;
    let start = Instant::now();
    let root = Pid::from_u32(child.id());
    let mut tree = HashMap::from([(root,0)]);
    let mut sys = System::new();
    let mut last_seen = Instant::now();
    let mut reported = false;
    if session.is_none() { println!("Select a version in HMCL. Waiting for Minecraft..."); }
    loop {
        if let Some(s) = session {
            if !reported {
                if let Some(mode) = s.requested() {
                    if mode == "login" { println!("HMCL requested sign-in."); }
                    else { println!("Launch requested in HMCL."); }
                    if let Some(status) = s.hook_status() { println!("Presence hook: {status}"); }
                    reported = true;
                }
            }
            if s.done(start.elapsed().as_secs())? { return Ok(()); }
        }
        let basic = ProcessRefreshKind::nothing();
        sys.refresh_processes_specifics(ProcessesToUpdate::All,true,basic);
        let rows: Vec<_> = sys.processes().iter().map(|(&id,p)| (id,p.parent(),p.start_time())).collect();
        extend(&mut tree,&rows);
        let mut java = vec![];
        for (&id,p) in sys.processes() {
            if !tree.contains_key(&id) { continue; }
            last_seen = Instant::now();
            if matches!(p.name().to_string_lossy().to_ascii_lowercase().as_str(),"java.exe"|"javaw.exe") {
                java.push(id);
            }
        }
        if !java.is_empty() {
            sys.refresh_processes_specifics(ProcessesToUpdate::Some(&java),true,basic.with_cmd(UpdateKind::Always));
            for id in java {
                if let Some(p) = sys.process(id).filter(|p| game(p.cmd()) || window::has_game(id.as_u32())) {
                    let started = p.start_time();
                    println!("Tracking Minecraft PID {id}");
                    // Scope the sender to this game PID and launch directory. Never
                    // let Steam presence failures prevent Minecraft from running.
                    let _sender = session.and_then(|s| {
                        let agent_arg = p.cmd().iter().any(|arg| {
                            let value=arg.to_string_lossy().to_ascii_lowercase();
                            value.starts_with("-javaagent:") && value.contains("minecraft-presence-agent.jar")
                        });
                        match s.start_sender(id.as_u32(), agent_arg) {
                            Ok(sender) => sender,
                            Err(e) => { eprintln!("Presence sender unavailable: {e}"); None }
                        }
                    });
                    loop {
                        sleep(Duration::from_secs(1));
                        sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[id]),true,basic);
                        if sys.process(id).map(|p| p.start_time()) != Some(started) { return Ok(()); }
                    }
                }
            }
        }
        if child.try_wait()?.is_some() && last_seen.elapsed() > Duration::from_secs(4) {
            return Err("HMCL exited before a Minecraft process was recognized.".into());
        }
        sleep(Duration::from_millis(350));
    }
}

fn accounts(root: &Path) -> Result<Vec<u32>> {
    let entries = match fs::read_dir(root.join("userdata")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        if id != 0 && name.to_str() == Some(id.to_string().as_str()) && entry.path().join("config").is_dir() {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

fn select_account(ids: &[u32], explicit: Option<u32>,
                  pick: impl FnOnce(&[u32]) -> Result<String>) -> Result<Option<u32>> {
    if let Some(id) = explicit {
        if !ids.contains(&id) { return Err("Unknown Steam account. Run hmcl-steam detect.".into()); }
        return Ok(Some(id));
    }
    match ids {
        [] => Err("No Steam account found. Sign in to Steam once, then exit Steam and retry.".into()),
        [id] => Ok(Some(*id)),
        _ => {
            let choice = pick(ids)?;
            if choice.is_empty() { return Ok(None); }
            Ok(Some(*ids.get(choice.parse::<usize>()?).ok_or("Invalid Steam account selection")?))
        }
    }
}

fn add(args: &[String]) -> Result<()> {
    let (explicit, rest) = match args {
        [first, rest @ ..] if first.bytes().all(|b| b.is_ascii_digit()) => (Some(first.parse::<u32>()?), rest),
        _ => (None, args),
    };
    let replace_bridge = matches!(rest, [flag, replace, ..] if flag == "--live" && replace == "--replace-bridge");
    let options = match rest {
        [flag, tail @ ..] if flag == "--live" => live::shortcut_options(if replace_bridge { &tail[1..] } else { tail })?,
        [flag] if flag == "--menu" => "menu".to_string(),
        [flag, name] if flag == "--instance" => instances::options(name)?,
        [] | [_] if !rest.first().is_some_and(|s| s.starts_with("--")) => {
            let exe = hmcl(rest.first()).ok_or("HMCL.exe not found. Supply its full path.")?;
            format!("launch \"{}\"", std::path::absolute(exe)?.display())
        }
        _ => return Err(HELP.into()),
    };
    let root = steam().ok_or("Steam not found")?;
    let Some(id) = select_account(&accounts(&root)?, explicit, |ids| {
        let (labels, selected) = profiles::choices(&root, ids);
        instances::pick(&labels, Some(selected))
    })?
        else { return Ok(()) };
    let dir = root.join("userdata").join(id.to_string()).join("config");
    shortcuts::install(&dir, &options, replace_bridge)?;
    println!("Minecraft shortcut saved for Steam account {id}.");
    Ok(())
}

fn main() -> Result<()> {
    if env::var_os("HMCL_STEAM_CHILD").is_some() {
        return Err("Recursive bridge launch blocked. Check the HMCL path.".into());
    }
    let args: Vec<_> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("launch");

    match cmd {
        "-h"|"--help"|"help" => println!("{HELP}"),
        "doctor"|"detect" => {
            println!("HMCL: {:?}",hmcl(args.get(1)));
            println!("Steam: {:?}",steam());
            if let Some(root) = steam() {
                for id in accounts(&root)? {
                    println!("Account: {}", root.join("userdata").join(id.to_string()).display());
                }
            }
        }
        "live"|"live-list" => live::run(&args[1..],cmd=="live-list")?,
        "add" => add(&args[1..])?,
        "folder" => instances::open_folder()?,
        "list" if args.len()==1 => instances::list()?,
        "menu" => instances::menu()?,
        "play" => instances::play(args.get(1).ok_or(HELP)?)?,
        "list" => {
            for entry in fs::read_dir(Path::new(args.get(1).ok_or(HELP)?).join("versions"))? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().join(format!("{name}.json")).is_file() { println!("{name}"); }
            }
        }
        "launch" => {
            let p = hmcl(args.get(1)).ok_or("HMCL.exe not found. Supply its full path or set HMCL_STEAM_HMCL.")?;
            launch(&p, None)?;
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

#[test]
fn distinguish_launcher() {
    assert!(!game(&["-jar".into(),"HMCL.jar".into()]));
    assert!(!game(&["--gameDir".into()]));
    assert!(game(&["--gameDir".into(),"world".into(),"--assetsDir".into()]));
}

#[test]
fn nested_and_reused_pids() {
    let [a,b,c,d] = [1,2,3,4].map(Pid::from_u32);
    let mut tree = HashMap::from([(a,0)]);
    extend(&mut tree,&[(c,Some(b),12),(b,Some(a),11),(a,None,10),(d,None,1)]);
    assert!(tree.contains_key(&c) && !tree.contains_key(&d));
    extend(&mut tree,&[(b,None,15),(d,Some(b),16)]);
    assert!(!tree.contains_key(&d));
}

#[test]
fn account_selection_handles_cancel_and_explicit_ids() {
    let ids = [42, 73];
    assert_eq!(select_account(&ids, None, |rows| {
        assert_eq!(rows, &[42, 73]);
        Ok("1".into())
    }).unwrap(), Some(73));
    assert_eq!(select_account(&ids, None, |_| Ok(String::new())).unwrap(), None);
    assert!(select_account(&ids, None, |_| Ok("2".into())).is_err());
    assert_eq!(select_account(&ids, Some(42), |_| panic!()).unwrap(), Some(42));
    assert!(select_account(&ids, Some(99), |_| panic!()).is_err());
}
