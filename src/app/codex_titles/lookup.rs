use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

const SHORT_LEN: usize = 29;
const UUID_LEN: usize = 36;

fn uuid_chars(value: &str) -> bool {
    value.bytes().enumerate().all(|(i, byte)| match i {
        8 | 13 | 18 | 23 => byte == b'-',
        _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
    })
}

pub(super) fn prefix(title: &str) -> Option<&str> {
    let value = title.strip_prefix("codex | ")?;
    // Codex caps each title item at 32 characters, including the ellipsis.
    let id = match value.strip_suffix("...") {
        Some(short) if short.len() == SHORT_LEN => short,
        None if value.len() == UUID_LEN => value,
        _ => return None,
    };
    uuid_chars(id).then_some(id)
}

fn numbered_dirs(root: &Path, width: usize, limit: u16) -> io::Result<Vec<(PathBuf, u16)>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(part) = name.to_str() else { continue };
        if part.len() != width || !part.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(number) = part.parse::<u16>() else {
            continue;
        };
        if (1..=limit).contains(&number) && entry.file_type()?.is_dir() {
            dirs.push((entry.path(), number));
        }
    }
    Ok(dirs)
}

fn date_dirs(root: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let mut days = Vec::new();
    for (year_dir, year) in numbered_dirs(root, 4, 9999)? {
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        for (month_dir, month) in numbered_dirs(&year_dir, 2, 12)? {
            let limit = match month {
                2 if leap => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            for (path, day) in numbered_dirs(&month_dir, 2, limit)? {
                days.push((path, format!("{year:04}-{month:02}-{day:02}")));
            }
        }
    }
    Ok(days)
}

fn rollout_id<'a>(name: &'a str, start: &str) -> Option<&'a str> {
    let name = name.strip_suffix(".zst").unwrap_or(name);
    let rest = name.strip_prefix(start)?.strip_suffix(".jsonl")?;
    let (time, ids) = rest.split_at_checked(9)?;
    // A revert changes the rollout UUID but keeps the original thread UUID.
    let id = match ids.split_once('_') {
        Some((thread, rollout)) if rollout.len() == UUID_LEN && uuid_chars(rollout) => thread,
        Some(_) => return None,
        None => ids,
    };
    if id.len() != UUID_LEN || !uuid_chars(id) {
        return None;
    }
    let mut fields = time.strip_suffix('-')?.split('-');
    for limit in [23, 59, 59] {
        let field = fields.next()?;
        if field.len() != 2
            || !field.bytes().all(|b| b.is_ascii_digit())
            || field.parse::<u8>().ok()? > limit
        {
            return None;
        }
    }
    Some(id)
}

pub(super) fn resolve(root: &Path, prefixes: &[String]) -> io::Result<HashMap<String, String>> {
    let wanted: HashSet<_> = prefixes.iter().map(String::as_str).collect();
    let mut found = HashMap::new();
    let mut ambiguous = HashSet::new();
    if wanted.is_empty() || !root.symlink_metadata()?.is_dir() {
        return Ok(found);
    }
    for (day, date) in date_dirs(root)? {
        let start = format!("rollout-{date}T");
        for entry in fs::read_dir(day)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|name| rollout_id(name, &start)) else {
                continue;
            };
            if !entry.file_type()?.is_file() {
                continue;
            }
            for key in [&id[..SHORT_LEN], id] {
                if !wanted.contains(key) || ambiguous.contains(key) {
                    continue;
                }
                let previous = found.insert(key.to_owned(), id.to_owned());
                if previous.is_some_and(|value| value != id) {
                    found.remove(key);
                    ambiguous.insert(key.to_owned());
                }
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "019bcccc-1122-743a-9ff6-abcde1234567";
    const SHORT: &str = "019bcccc-1122-743a-9ff6-abcde";

    #[test]
    fn accepts_only_codex_titles_with_a_full_or_truncated_thread_id() {
        assert_eq!(prefix(&format!("codex | {SHORT}...")), Some(SHORT));
        assert_eq!(prefix(&format!("codex | {ID}")), Some(ID));
        for title in [
            format!("codex | {SHORT}"),
            format!("codex | {ID}..."),
            format!("codex | {SHORT}a..."),
            format!("codex | {}", ID.to_uppercase()),
            format!("codex | {}", ID.replace('-', "a")),
            format!("codex | {}", ID.replace('a', "-")),
            format!("codex | {ID} | done"),
            format!("title: codex | {ID}"),
            format!("codex {ID}"),
        ] {
            assert_eq!(prefix(&title), None, "{title}");
        }
    }

    #[test]
    fn compressed_and_reverted_rollouts_keep_the_original_thread_id() {
        let start = "rollout-2026-12-14T";
        let base = format!("{start}14-30-09-{ID}");
        let revision = "019ccccd-3344-7856-9123-123456789abc";
        for ext in [".jsonl", ".jsonl.zst"] {
            let name = format!("{base}{ext}");
            assert_eq!(rollout_id(&name, start), Some(ID));
            let reverted = format!("{base}_{revision}{ext}");
            assert_eq!(rollout_id(&reverted, start), Some(ID));
            for invalid in ["", SHORT, "019ccccd-3344-7856-9123-123456789abz"] {
                let name = format!("{base}_{invalid}{ext}");
                assert_eq!(rollout_id(&name, start), None);
            }
        }
        assert_eq!(rollout_id(&format!("{base}.jsonl.zst.zst"), start), None);
    }

    #[test]
    fn resolves_only_unambiguous_ids_in_dated_rollout_files() -> io::Result<()> {
        let root =
            std::env::current_exe()?.with_extension(format!("sessions-{}", std::process::id()));
        fs::create_dir(&root)?;
        let day = root.join("2026/12/14");
        let file = format!("rollout-2026-12-14T14-30-09-{ID}.jsonl");
        fs::create_dir_all(day.join("other"))?;
        fs::write(day.join(&file), [])?;
        let other = "019bcccc-1122-743a-9ff6-abcde9999999";
        let conflicting_file = format!("rollout-2026-12-14T14-30-10-{other}.jsonl");
        fs::write(day.join("other").join(&conflicting_file), [])?;
        fs::write(day.join(format!("rollout-bad-{other}.jsonl")), [])?;
        fs::write(
            day.join(format!("rollout-2026-12-14T25-00-00-{other}.jsonl")),
            [],
        )?;
        let bad_day = root.join("2025/02/29");
        fs::create_dir_all(&bad_day)?;
        fs::write(
            bad_day.join(format!("rollout-2025-02-29T04-00-00-{other}.jsonl")),
            [],
        )?;
        let wanted = [SHORT.into(), ID.into(), other.into()];
        let first = resolve(&root, &wanted)?;
        assert_eq!(first.get(SHORT).map(String::as_str), Some(ID));
        assert_eq!(first.get(ID).map(String::as_str), Some(ID));
        assert!(!first.contains_key(other));
        fs::write(day.join(conflicting_file), [])?;
        let second = resolve(&root, &wanted)?;
        assert!(!second.contains_key(SHORT));
        assert_eq!(second.get(ID).map(String::as_str), Some(ID));
        assert_eq!(second.get(other).map(String::as_str), Some(other));
        fs::remove_dir_all(root)
    }
}
