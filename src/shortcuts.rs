use crate::Result;
use std::{fs, io::Write, path::Path};
use sysinfo::{ProcessRefreshKind,ProcessesToUpdate,System};

fn string(input: &mut &[u8]) -> Result<Vec<u8>> {
    let n = input.iter().position(|b| *b==0).ok_or("Unterminated VDF string")?;
    let value = input[..n].to_vec();
    *input = &input[n+1..];
    Ok(value)
}

// Validate the binary KeyValues structure but never reserialize existing entries.
#[derive(Default)]
struct Entry {
    name: Vec<u8>,
    exe: Vec<u8>,
    exe_range: Option<std::ops::Range<usize>>,
    options: Option<std::ops::Range<usize>>,
    start_dir: Option<std::ops::Range<usize>>,
    icon: Option<std::ops::Range<usize>>,
    end: usize,
    id: Option<u32>,
}

fn scan(input: &mut &[u8], depth: usize, next: &mut u32, entries: &mut Vec<Entry>, size: usize) -> Result<()> {
    let mut entry = Entry::default();
    if depth>12 { return Err("VDF nesting too deep".into()); }
    loop {
        let (&kind,rest) = input.split_first().ok_or("Incomplete VDF")?;
        *input = rest;
        if kind==8 { if depth==1 { entry.end=size-input.len()-1; entries.push(entry); } return Ok(()); }
        let key = string(input)?;
        if depth==0 {
            if kind!=0 { return Err("Invalid shortcut entry".into()); }
            let index = std::str::from_utf8(&key)?.parse::<u32>()?;
            *next = (*next).max(index.checked_add(1).ok_or("Index overflow")?);
        }
        match kind {
            0 => scan(input,depth+1,next,entries,size)?,
            1 => {
                let start = size - input.len();
                let s = string(input)?;
                if depth != 1 { continue; }
                if key.eq_ignore_ascii_case(b"AppName") { entry.name = s; }
                else if key.eq_ignore_ascii_case(b"Exe") {
                    if entry.exe_range.replace(start..start+s.len()).is_some() {
                        return Err("Ambiguous executable".into());
                    }
                    entry.exe = s;
                }
                else if key.eq_ignore_ascii_case(b"StartDir") {
                    if entry.start_dir.replace(start..start+s.len()).is_some() {
                        return Err("Ambiguous start directory".into());
                    }
                }
                else if key.eq_ignore_ascii_case(b"icon") {
                    if entry.icon.replace(start..start+s.len()).is_some() { return Err("Ambiguous icon field".into()); }
                }
                else if key.eq_ignore_ascii_case(b"LaunchOptions") {
                    if entry.options.replace(start..start+s.len()).is_some() {
                        return Err("Ambiguous launch options".into());
                    }
                }
            }
            2|3|7 => {
                let size = if kind==7 {8} else {4};
                let bytes = input.get(..size).ok_or("Incomplete number")?;
                if depth==1 && key.eq_ignore_ascii_case(b"appid") && kind==2 {
                    entry.id = Some(u32::from_le_bytes(bytes.try_into()?));
                }
                *input = &input[size..];
            }
            _ => return Err("Unsupported VDF field. No changes made.".into()),
        }
    }
}

const EMPTY: &[u8] = b"\0shortcuts\0\x08\x08";

#[cfg(test)]
fn append(old: &[u8], exe: &str, dir: &str, options: &str) -> Result<Vec<u8>> {
    Ok(update(old, exe, exe, dir, options)?.0)
}

#[cfg(test)]
fn update(old: &[u8], exe: &str, legacy: &str, dir: &str, options: &str) -> Result<(Vec<u8>, u32)> {
    update_with_migration(old, exe, legacy, dir, options, false)
}

fn update_with_migration(old: &[u8], exe: &str, legacy: &str, dir: &str, options: &str, replace_bridge: bool) -> Result<(Vec<u8>, u32)> {
    let legacy = format!("\"{legacy}\"");
    let exe = format!("\"{exe}\"");
    let id = crc32fast::hash(format!("{exe}Minecraft").as_bytes()) | 0x80000000;
    let mut input = old.strip_prefix(b"\0shortcuts\0").ok_or("Invalid shortcuts.vdf")?;
    let mut next = 0;
    let mut entries = vec![];
    scan(&mut input,0,&mut next,&mut entries,old.len())?;
    if input!=[8] { return Err("Unexpected VDF trailer".into()); }
    // Only edit our executable and launch options, preserving Steam metadata byte for byte.
    let mut target = None;
    for e in entries {
        let known_bridge = std::str::from_utf8(&e.exe).ok()
            .and_then(|s| s.strip_prefix('"')?.strip_suffix('"'))
            .and_then(|s| Path::new(s).file_name())
            .is_some_and(|s| s.eq_ignore_ascii_case("hmcl-steam.exe") || s.eq_ignore_ascii_case("hmcl-steam-gui.exe"));
        let migrate = replace_bridge && known_bridge && e.name.eq_ignore_ascii_case(b"Minecraft");
        let ours = (migrate || e.exe.eq_ignore_ascii_case(exe.as_bytes()) || e.exe.eq_ignore_ascii_case(legacy.as_bytes())) && e.options.as_ref()
            .is_some_and(|r| {
                let opt = &old[r.clone()];
                opt == b"menu" || opt == b"live" || opt.starts_with(b"live --id ") || opt.starts_with(b"live --hmcl ") || opt.starts_with(b"play \"") || opt.starts_with(b"launch \"")
            });
        if ours {
            if target.is_some() { return Err("Multiple hmcl-steam shortcuts found".into()); }
            if migrate && e.start_dir.is_none() { return Err("Missing shortcut start directory".into()); }
            target = Some((e.exe_range.unwrap(), e.options.unwrap(), if migrate {e.start_dir} else {None}, e.id.unwrap_or(id)));
        } else if e.id == Some(id) || e.name.eq_ignore_ascii_case(b"Minecraft") {
            return Err("Minecraft already exists in Steam. No changes made.".into());
        }
    }
    if let Some((path, args, start_dir, existing_id)) = target {
        let mut data = old.to_vec();
        let new_dir = format!("\"{dir}\"");
        let mut edits = vec![(path, exe.as_str()), (args, options)];
        if let Some(range) = start_dir { edits.push((range, new_dir.as_str())); }
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        for (range, value) in edits { data.splice(range, value.bytes()); }
        return Ok((data, existing_id));
    }
    let mut out = old[..old.len()-2].to_vec();
    write!(out,"\0{next}\0\x02appid\0")?;
    out.extend(id.to_le_bytes());
    write!(out,"\x01AppName\0Minecraft\0\x01Exe\0{exe}\0\x01StartDir\0\"{dir}\"\0")?;
    write!(out,"\x01icon\0\0\x01ShortcutPath\0\0\x01LaunchOptions\0{options}\0")?;
    for (k,v) in [("IsHidden",0u32),("AllowDesktopConfig",1),("AllowOverlay",1),
                  ("OpenVR",0),("Devkit",0),("DevkitOverrideAppID",0),("LastPlayTime",0)] {
        write!(out,"\x02{k}\0")?;
        out.extend(v.to_le_bytes());
    }
    out.extend_from_slice(b"\x01DevkitGameID\0\0\x01FlatpakAppID\0\0\0tags\0\x08\x08\x08\x08");
    Ok((out, id))
}

fn assign_icon(data: &mut Vec<u8>, id: u32, icon: &str) -> Result<()> {
    let mut input = data.strip_prefix(b"\0shortcuts\0").ok_or("Invalid shortcuts.vdf")?;
    let (mut next, mut entries) = (0, vec![]);
    scan(&mut input, 0, &mut next, &mut entries, data.len())?;
    let entry = entries.into_iter().find(|e| e.id==Some(id) && e.name.eq_ignore_ascii_case(b"Minecraft")).ok_or("Missing Minecraft shortcut")?;
    if let Some(range) = entry.icon {
        let value = &data[range.clone()];
        let default_exe = std::str::from_utf8(value).ok().and_then(|s| Path::new(s.trim_matches('"')).file_name())
            .is_some_and(|s| s.eq_ignore_ascii_case("hmcl-steam.exe") || s.eq_ignore_ascii_case("hmcl-steam-gui.exe"));
        if value.is_empty() || default_exe { data.splice(range, icon.bytes()); }
    } else {
        let mut field = b"\x01icon\0".to_vec();
        field.extend(icon.bytes());
        field.push(0);
        data.splice(entry.end..entry.end, field);
    }
    Ok(())
}

fn artwork(dir: &Path, id: u32) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let grid = dir.join("grid");
    if grid.is_symlink() { return Err("Skipping linked grid directory".into()); }
    fs::create_dir_all(&grid)?;
    let exe = Path::new(&std::env::var_os("SystemRoot").ok_or("Missing SystemRoot")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let result = std::process::Command::new(exe)
        .creation_flags(0x08000000)
        .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",include_str!("artwork.ps1")])
        .env("HMCL_STEAM_GRID", grid).env("HMCL_STEAM_APPID", id.to_string()).output()?;
    if !result.status.success() { return Err(String::from_utf8_lossy(&result.stderr).into_owned().into()); }
    print!("{}", String::from_utf8_lossy(&result.stdout));
    Ok(())
}

fn offline() -> Result<()> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All,true,ProcessRefreshKind::nothing());
    if sys.processes().values().any(|p| p.name().eq_ignore_ascii_case("steam.exe")) {
        return Err("Exit Steam completely before adding the shortcut.".into());
    }
    Ok(())
}

pub fn install(dir: &Path, options: &str, replace_bridge: bool) -> Result<()> {
    offline()?;
    let file = dir.join("shortcuts.vdf");
    if !dir.is_dir() || file.is_symlink() { return Err("Invalid Steam config directory or symlink".into()); }
    let existing = file.try_exists()?;
    let old = if existing { fs::read(&file)? } else { EMPTY.to_vec() };
    let cli = stable_exe(std::env::current_exe()?);
    let exe = cli.with_file_name("hmcl-steam-gui.exe");
    if !exe.is_file() { return Err("Keep hmcl-steam-gui.exe beside hmcl-steam.exe.".into()); }
    let (mut data, id) = update_with_migration(&old,exe.to_str().ok_or("Invalid executable path")?,
        cli.to_str().ok_or("Invalid CLI path")?,
        exe.parent().unwrap().to_str().ok_or("Invalid directory")?,
        options, replace_bridge)?;
    if std::env::var_os("HMCL_STEAM_NO_ART").is_none() {
        if let Err(e) = artwork(dir, id) {
            eprintln!("Could not complete artwork. Run add again to retry. {e}");
        }
    }
    let icon = dir.join("grid").join(format!("{id}_icon.ico"));
    if icon.is_file() { assign_icon(&mut data, id, icon.to_str().ok_or("Invalid icon path")?)?; }
    save(dir, &file, existing, &old, &data)?;
    Ok(())
}

fn save(dir: &Path, file: &Path, existing: bool, old: &[u8], data: &[u8]) -> Result<()> {
    if data == old { println!("Shortcut already up to date."); return Ok(()); }
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(&data)?;
    temp.as_file().sync_all()?;
    offline()?;
    if existing {
        if fs::read(&file)? != old { return Err("Steam file changed, retry".into()); }
        let mut backup = tempfile::Builder::new().prefix("shortcuts.vdf.hmcl-steam-").suffix(".bak").tempfile_in(dir)?;
        backup.write_all(&old)?;
        backup.as_file().sync_all()?;
        println!("Backup: {}",backup.keep()?.1.display());
        temp.persist(&file)?;
    } else {
        temp.persist_noclobber(&file)?;
    }
    println!("Saved Minecraft. Restart Steam.");
    Ok(())
}

#[test]
fn preserves_unknown_fields_and_rejects_duplicates() {
    let before = b"\0shortcuts\0\05\0\x01Custom\0value\0\x08\x08\x08";
    let after = append(before,"a b.exe","C:","launch").unwrap();
    assert!(after.starts_with(&before[..before.len()-2]));
    assert!(after[before.len()-2..].starts_with(b"\06\0"));
    let err = append(&after,"another.exe","C:","launch").unwrap_err();
    assert!(err.to_string().contains("already exists"));
    assert!(append(EMPTY,"a","b","c").is_ok());
}

#[test]
fn rejects_truncated_files() {
    let data = append(EMPTY,"a","b","c").unwrap();
    for i in 0..data.len() { assert!(append(&data[..i],"a","b","c").is_err()); }
}

#[test]
fn updating_the_launcher_preserves_steam_metadata() {
    let first = append(EMPTY, "bridge.exe", "dir", "launch \"a.exe\"").unwrap();
    let again = append(&first, "bridge.exe", "dir", "launch \"a.exe\"").unwrap();
    assert_eq!(first, again);
    let changed = append(&first, "bridge.exe", "dir", "launch \"long name.exe\"").unwrap();
    let restored = append(&changed, "bridge.exe", "dir", "launch \"a.exe\"").unwrap();
    assert_ne!(first, changed);
    assert_eq!(first, restored);
    assert!(append(&first, "other.exe", "dir", "launch \"a.exe\"").is_err());
}

// Windows may resolve Scoop's current junction to the installed version.
fn stable_exe(exe: std::path::PathBuf) -> std::path::PathBuf {
    if let Some(package) = exe.ancestors().nth(3) {
        if package.parent().and_then(Path::file_name).is_some_and(|s| s.eq_ignore_ascii_case("apps")) {
            let current = package.join("current/app/hmcl-steam.exe");
            if let (Ok(a),Ok(b)) = (current.canonicalize(),exe.canonicalize()) {
                if a==b { return current; }
            }
        }
    }
    exe
}

#[test]
fn migrate_console_target_without_changing_appid() {
    let (old,id) = update(EMPTY, "cli.exe", "cli.exe", "dir", "live").unwrap();
    let (new,grid) = update(&old, "hidden-gui.exe", "cli.exe", "dir", "live --id \"A\"").unwrap();
    assert_eq!(grid, id);
    assert!(String::from_utf8_lossy(&new).contains("hidden-gui.exe"));
    assert_eq!(update(&new,"hidden-gui.exe","cli.exe","dir","live --id \"A\"").unwrap(), (new, id));
}


#[test]
fn explicitly_retarget_existing_bridge() {
    let (old,id) = update(EMPTY, r"C:\Old\hmcl-steam-gui.exe", "unused", r"C:\Old", "live").unwrap();
    let (new,new_id) = update_with_migration(&old, r"D:\Test\hmcl-steam-gui.exe", "unused", r"D:\Test", "live", true).unwrap();
    assert_eq!(id,new_id);
    let text = String::from_utf8_lossy(&new);
    assert!(text.contains(r"D:\Test\hmcl-steam-gui.exe"));
    assert!(text.contains(r#""D:\Test""#));
    assert!(update_with_migration(&old, r"D:\Test\hmcl-steam-gui.exe", "unused", r"D:\Test", "live", false).is_err());
    let other = update(EMPTY, r"C:\Other\launcher.exe", "unused", r"C:\Other", "live").unwrap().0;
    assert!(update_with_migration(&other, r"D:\Test\hmcl-steam-gui.exe", "unused", r"D:\Test", "live", true).is_err());
}


#[test]
fn sets_empty_icon_preserves_custom_and_shortcut_id() {
    let (mut data,id)=update(EMPTY,"bridge.exe","unused","dir","live").unwrap();
    assign_icon(&mut data,id,r"C:\Steam\grid\minecraft.ico").unwrap();
    assert!(String::from_utf8_lossy(&data).contains(r"C:\Steam\grid\minecraft.ico"));
    let before=data.clone();
    assign_icon(&mut data,id,r"C:\Steam\grid\another.ico").unwrap();
    assert_eq!(before,data);
}
