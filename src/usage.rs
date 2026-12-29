//! What Cortex was asked and what it answered, on this computer only. It serves
//! the person who wants to know whether the memories help.
use crate::{Result, root};
use akasha_cortex_store::now;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

/// Beyond this the older half is forgotten.
const LARGEST: u64 = 1 << 20;

/// Where to record, unless the person turned it off.
pub struct Log(Option<PathBuf>);

impl Log {
    /// Call it only while the store is open, which keeps an erasure waiting.
    pub fn open() -> Result<Self> {
        Ok(Self(root::records_usage()?.then(root::usage).transpose()?))
    }
    /// Nothing depends on the record, so a failure must not cost the answer.
    pub fn note(&self, mut entry: Value) {
        if let Some(file) = &self.0 {
            entry["at"] = json!(now());
            let _ = append(file, &format!("{entry}\n"));
        }
    }
    /// The memories a hook brought into a conversation since it last started
    /// over.
    pub fn shown(&self, session: &str) -> BTreeSet<String> {
        let mut shown = BTreeSet::new();
        for entry in self
            .0
            .as_deref()
            .map(entries)
            .and_then(io::Result::ok)
            .unwrap_or_default()
        {
            if entry["session"] != session {
                continue;
            }
            if entry["start"] == true {
                shown.clear();
            }
            let ids = entry["ids"].as_array().into_iter().flatten();
            shown.extend(ids.filter_map(Value::as_str).map(str::to_owned));
        }
        shown
    }
}

fn append(path: &Path, line: &str) -> io::Result<()> {
    if path.is_symlink() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut options = fs::File::options();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.lock()?;
    if file.metadata()?.len() + line.len() as u64 > LARGEST {
        let mut all = vec![];
        file.read_to_end(&mut all)?;
        let half = &all[all.len() / 2..];
        let newer = half.iter().position(|&b| b == b'\n').map(|at| at + 1);
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&half[newer.unwrap_or(half.len())..])?;
    }
    if file.seek(SeekFrom::End(0))? > 0 {
        let mut last = [0];
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last != *b"\n" {
            file.write_all(b"\n")?;
        }
    }
    file.write_all(line.as_bytes())
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(vec![]),
        read => read,
    }
}

/// A line that was cut short says nothing.
fn entries(path: &Path) -> io::Result<Vec<Value>> {
    let text = read(path)?;
    let lines = text.split(|&b| b == b'\n');
    Ok(lines
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect())
}

/// How many entries hold a text.
pub fn find(text: &str) -> Result<usize> {
    let holds = |value: &Value| value.as_str().is_some_and(|s| s.contains(text));
    let quoted = json!(text).to_string();
    let written = &quoted[1..quoted.len() - 1];
    let record = read(&root::usage()?).map_err(|_| "storage_error")?;
    let found = record.split(|&b| b == b'\n').filter(|line| {
        let Ok(entry) = serde_json::from_slice::<Value>(line) else {
            // Cut short, it can still hold what must not be kept.
            return String::from_utf8_lossy(line).contains(written);
        };
        let ids = entry["ids"].as_array().into_iter().flatten();
        ["query", "from"].iter().any(|key| holds(&entry[key])) || ids.into_iter().any(holds)
    });
    Ok(found.count())
}

/// Forget everything. The caller holds the store for writing, so that nothing
/// is being recorded.
pub fn erase() -> Result<()> {
    match fs::remove_file(root::usage()?) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err("storage_error"),
        _ => Ok(()),
    }
}

pub fn measure() -> Result<Value> {
    let entries = entries(&root::usage()?).map_err(|_| "storage_error")?;
    let (mut recalls, mut empty, mut reminders) = (0, 0, 0);
    let mut times = BTreeMap::<&str, usize>::new();
    for entry in &entries {
        let ids: Vec<_> = entry["ids"].as_array().into_iter().flatten().collect();
        if entry["reminder"] == true {
            reminders += 1;
        } else if entry["start"] != true {
            recalls += 1;
            empty += usize::from(ids.is_empty());
        }
        for id in ids.into_iter().filter_map(Value::as_str) {
            *times.entry(id).or_default() += 1;
        }
    }
    let mut items: Vec<_> = times.into_iter().collect();
    items.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let items: Vec<_> = items
        .into_iter()
        .map(|(id, times)| json!({"id":id,"times":times}))
        .collect();
    let since = entries.first().map(|entry| &entry["at"]);
    Ok(json!({"since":since,"recalls":recalls,"empty":empty,"reminders":reminders,"items":items}))
}
