use cap_std::fs::{Dir, OpenOptions, OpenOptionsExt};
use rmcp::schemars;
use serde::Deserialize;
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const FILE_LIMIT: u64 = 1024 * 1024;
const OUTPUT_LIMIT: usize = 32 * 1024;
const ENTRY_LIMIT: usize = 4000;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadFile {
    pub path: String,
    /// First line, starting at 1.
    pub start: Option<usize>,
    /// Number of lines, up to 500.
    pub lines: Option<usize>,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriteFile {
    pub path: String,
    pub text: String,
    /// Must be true to replace existing files.
    #[serde(default)]
    pub overwrite: bool,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub path: String,
    /// Must occur exactly once.
    pub old: String,
    pub new: String,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct List {
    pub path: Option<String>,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub query: String,
    pub path: Option<String>,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Glob {
    pub pattern: String,
    pub path: Option<String>,
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}
fn load(dir: &Dir, path: &Path) -> io::Result<String> {
    let f = dir.open_with(
        path,
        OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK),
    )?;
    let meta = f.metadata()?;
    if !meta.is_file() || meta.len() > FILE_LIMIT {
        return Err(invalid("Expected a regular file up to 1 MiB"));
    }
    let mut s = String::new();
    f.take(FILE_LIMIT + 1).read_to_string(&mut s)?;
    if (s.len() as u64) > FILE_LIMIT || s.contains('\0') {
        return Err(invalid("Expected UTF-8 text up to 1 MiB"));
    }
    Ok(s)
}
pub fn read(dir: &Dir, arg: ReadFile) -> io::Result<String> {
    let s = load(dir, Path::new(&arg.path))?;
    let first = arg.start.unwrap_or(1).max(1);
    let mut out = String::new();
    for (i, line) in s
        .lines()
        .enumerate()
        .skip(first - 1)
        .take(arg.lines.unwrap_or(200).min(500))
    {
        out.push_str(&format!("{}: {}\n", i + 1, line));
        if out.len() >= OUTPUT_LIMIT {
            return Ok(truncate(out));
        }
    }
    Ok(out)
}
fn truncate(mut text: String) -> String {
    if text.len() > OUTPUT_LIMIT {
        text.truncate(text.floor_char_boundary(OUTPUT_LIMIT));
        text.push_str("\n[truncated]");
    }
    text
}
pub fn write(dir: &Dir, arg: WriteFile) -> io::Result<String> {
    if arg.text.len() as u64 > FILE_LIMIT {
        return Err(invalid("Maximum file size is 1 MiB"));
    }
    let path = Path::new(&arg.path);
    let name = path
        .file_name()
        .ok_or_else(|| invalid("Expected a file name"))?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = dir.open_dir(parent)?;
    let perms = match dir.symlink_metadata(name) {
        Ok(meta) if meta.is_file() && arg.overwrite => Some(meta.permissions()),
        Ok(_) => {
            return Err(invalid(
                "Target exists. Use overwrite only for regular files.",
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let tmp = format!(".tw-{:032x}", rand::random::<u128>());
    let mut file = dir.open_with(
        &tmp,
        OpenOptions::new().create_new(true).write(true).mode(0o600),
    )?;
    let result = (|| -> io::Result<()> {
        file.write_all(arg.text.as_bytes())?;
        if let Some(mode) = perms {
            file.set_permissions(mode)?
        }
        file.sync_all()?;
        if arg.overwrite {
            dir.rename(&tmp, &dir, name)?
        } else {
            dir.hard_link(&tmp, &dir, name)?
        }
        Ok(())
    })();
    if !arg.overwrite || result.is_err() {
        let _ = dir.remove_file(tmp);
    }
    result?;
    Ok(format!("Wrote {} bytes", arg.text.len()))
}
pub fn edit(dir: &Dir, arg: Edit) -> io::Result<String> {
    let s = load(dir, Path::new(&arg.path))?;
    if arg.old.is_empty() || s.matches(&arg.old).count() != 1 {
        return Err(invalid("Expected exactly one match"));
    }
    write(
        dir,
        WriteFile {
            path: arg.path,
            text: s.replacen(&arg.old, &arg.new, 1),
            overwrite: true,
        },
    )
}

pub enum Mode {
    List,
    Search(String),
    Glob(String),
}
pub fn walk(dir: &Dir, path: Option<String>, mode: Mode) -> io::Result<String> {
    let base = dir.open_dir(path.unwrap_or_else(|| ".".into()))?;
    let mut stack = vec![PathBuf::new()];
    let pattern = if let Mode::Glob(ref s) = mode {
        if s.len() > 256 {
            return Err(invalid("Pattern too long"));
        }
        Some(
            globset::GlobBuilder::new(s)
                .literal_separator(true)
                .build()
                .map_err(|_| invalid("Invalid glob"))?
                .compile_matcher(),
        )
    } else {
        None
    };
    let mut scanned = 0;
    let mut bytes = 0;
    let mut out = String::new();
    while let Some(rel) = stack.pop() {
        let folder = if rel.as_os_str().is_empty() {
            base.try_clone()?
        } else {
            base.open_dir(&rel)?
        };
        for entry in folder.entries()? {
            let entry = entry?;
            let name = entry.file_name();
            let file = rel.join(&name);
            let kind = entry.file_type()?;
            scanned += 1;
            if scanned > ENTRY_LIMIT || bytes > 16 * 1024 * 1024 || out.len() >= OUTPUT_LIMIT {
                out.push_str("[scan limit reached]");
                return Ok(truncate(out));
            }
            if matches!(mode, Mode::List) {
                out.push_str(&format!(
                    "{}{}\n",
                    file.display(),
                    if kind.is_dir() { "/" } else { "" }
                ));
            } else if kind.is_dir() {
                if name != ".git"
                    && name != "node_modules"
                    && name != "target"
                    && file.components().count() < 32
                {
                    stack.push(file)
                }
            } else if kind.is_file() {
                if let Some(ref p) = pattern {
                    if p.is_match(&file) {
                        out.push_str(&format!("{}\n", file.display()))
                    }
                } else if let Mode::Search(ref q) = mode {
                    if q.is_empty() {
                        return Err(invalid("Expected a literal query"));
                    }
                    if let Ok(s) = load(&folder, Path::new(&name)) {
                        bytes += s.len();
                        for (i, line) in s.lines().enumerate().filter(|(_, s)| s.contains(q)) {
                            out.push_str(&format!("{}:{}:{}\n", file.display(), i + 1, line));
                            if out.len() >= OUTPUT_LIMIT {
                                return Ok(truncate(out));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}
