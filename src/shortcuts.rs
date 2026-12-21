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
    options: Option<std::ops::Range<usize>>,
    id: Option<u32>,
}

fn scan(input: &mut &[u8], depth: usize, next: &mut u32, entries: &mut Vec<Entry>, size: usize) -> Result<()> {
    let mut entry = Entry::default();
    if depth>12 { return Err("VDF nesting too deep".into()); }
    loop {
        let (&kind,rest) = input.split_first().ok_or("Incomplete VDF")?;
        *input = rest;
        if kind==8 { if depth==1 { entries.push(entry); } return Ok(()); }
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
                else if key.eq_ignore_ascii_case(b"Exe") { entry.exe = s; }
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

fn append(old: &[u8], exe: &str, dir: &str, options: &str) -> Result<Vec<u8>> {
    let exe = format!("\"{exe}\"");
    let id = crc32fast::hash(format!("{exe}Minecraft").as_bytes()) | 0x80000000;
    let mut input = old.strip_prefix(b"\0shortcuts\0").ok_or("Invalid shortcuts.vdf")?;
    let mut next = 0;
    let mut entries = vec![];
    scan(&mut input,0,&mut next,&mut entries,old.len())?;
    if input!=[8] { return Err("Unexpected VDF trailer".into()); }
    // Only edit our own launch options, preserving Steam metadata byte for byte.
    let mut target = None;
    for e in entries {
        let ours = e.exe.eq_ignore_ascii_case(exe.as_bytes()) && e.options.as_ref()
            .is_some_and(|r| {
                let opt = &old[r.clone()];
                opt == b"menu" || opt == b"live" || opt.starts_with(b"live --id ") || opt.starts_with(b"live --hmcl ") || opt.starts_with(b"play \"") || opt.starts_with(b"launch \"")
            });
        if ours {
            if target.is_some() { return Err("Multiple hmcl-steam shortcuts found".into()); }
            target = e.options;
        } else if e.id == Some(id) || e.name.eq_ignore_ascii_case(b"Minecraft") {
            return Err("Minecraft already exists in Steam. No changes made.".into());
        }
    }
    if let Some(range) = target {
        let mut data = old.to_vec();
        data.splice(range, options.bytes());
        return Ok(data);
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
    Ok(out)
}

fn offline() -> Result<()> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All,true,ProcessRefreshKind::nothing());
    if sys.processes().values().any(|p| p.name().eq_ignore_ascii_case("steam.exe")) {
        return Err("Exit Steam completely before adding the shortcut.".into());
    }
    Ok(())
}

pub fn install(dir: &Path, options: &str) -> Result<()> {
    offline()?;
    let file = dir.join("shortcuts.vdf");
    if !dir.is_dir() || file.is_symlink() { return Err("Invalid Steam config directory or symlink".into()); }
    let existing = file.try_exists()?;
    let old = if existing { fs::read(&file)? } else { EMPTY.to_vec() };
    let exe = stable_exe(std::env::current_exe()?);
    let data = append(&old,exe.to_str().ok_or("Invalid executable path")?,
        exe.parent().unwrap().to_str().ok_or("Invalid directory")?,
        options)?;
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
