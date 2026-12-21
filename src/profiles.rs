use std::{collections::HashMap, fs, path::Path};

const STEAM_ID_BASE: u64 = 76561197960265728;

#[derive(Default, serde::Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Profile {
    persona_name: String,
    most_recent: String,
    timestamp: String,
}

// The caller supplies the eligible userdata IDs. Never add accounts from the cache.
pub fn choices(root: &Path, ids: &[u32]) -> (String, usize) {
    let profiles: HashMap<String, Profile> = fs::read_to_string(root.join("config/loginusers.vdf"))
        .ok()
        .and_then(|s| keyvalues_serde::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    let rows: Vec<_> = ids.iter().map(|&id| {
        let key = (STEAM_ID_BASE + u64::from(id)).to_string();
        (id, profiles.get(&key))
    }).collect();
    let recent = rows.iter().enumerate().filter_map(|(i, (_, profile))| {
        let p = (*profile)?;
        let marked = p.most_recent == "1";
        let time = p.timestamp.parse::<u64>().unwrap_or(0);
        (marked || time > 0).then_some(((marked, time), i))
    }).max_by_key(|&(rank, _)| rank).map(|(_, i)| i);

    let labels = rows.iter().enumerate().map(|(i, (id, profile))| {
        // The Windows picker uses one environment-variable line per item.
        let name = profile.map(|p| p.persona_name.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default().replace(char::is_control, "");
        let suffix = if Some(i) == recent { "   [Most recent]" } else { "" };
        if name.is_empty() {
            format!("Account {id}{suffix}")
        } else {
            format!("{name}   ({id}){suffix}")
        }
    }).collect::<Vec<_>>().join("\n");
    (labels, recent.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_names_and_recent_flag_preserve_row_mapping() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("config")).unwrap();
        fs::write(tmp.path().join("config/loginusers.vdf"), concat!("\u{feff}", r#""users"
        {
            "76561197960265770" { "PersonaName" "白蜜柑" "AccountName" "private" "Timestamp" "99" }
            "76561197960265801" { "PersonaName" "白蜜柑" "MostRecent" "1" "Timestamp" "12" }
            "76561197960265802" { "MostRecent" "1" "Timestamp" "100" }
        }"#)).unwrap();
        let (labels, selected) = choices(tmp.path(), &[42, 73]);
        assert_eq!(selected, 1);
        assert_eq!(labels, "白蜜柑   (42)\n白蜜柑   (73)   [Most recent]");
    }

    #[test]
    fn unreadable_cache_and_missing_nicknames_fall_back_to_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let file = root.join("config/loginusers.vdf");
        fs::create_dir(root.join("config")).unwrap();
        let fallback = ("Account 42\nAccount 73".to_string(), 0);
        assert_eq!(choices(root, &[42, 73]), fallback);
        fs::write(&file, "\"users\" {").unwrap();
        assert_eq!(choices(root, &[42, 73]), fallback);
        fs::write(&file, r#""users" {
            "76561197960265770" { "PersonaName" "A\nB" "Timestamp" "9" }
            "76561197960265801" { "Timestamp" "11" }
        }"#).unwrap();
        assert_eq!(choices(root, &[42, 73]), ("A B   (42)\nAccount 73   [Most recent]".into(), 1));
    }
}
