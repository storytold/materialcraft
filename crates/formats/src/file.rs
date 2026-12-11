#[cfg(not(target_arch = "wasm32"))]
use crate::{FormatError, Result};

/// Longest file name `safe_file_name` returns, in characters
const MAX_NAME: usize = 100;

/// Leave room under the 255-byte component limit for an added extension and write_atomic's temporary suffix.
const MAX_NAME_BYTES: usize = 220;

/// Longest extension kept when a long name is cut
const MAX_EXT: usize = 16;

/// Shorten a name that exceeds either limit, preserving the extension and hashing the full name.
fn shorten(name: String) -> String {
    if name.len() <= MAX_NAME_BYTES && name.chars().count() <= MAX_NAME {
        return name;
    }

    let hash = name.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.chars().count() <= MAX_EXT => (stem, format!(".{ext}")),
        _ => (name.as_str(), String::new()),
    };
    let keep_chars = MAX_NAME - ext.chars().count() - 9;
    let keep_bytes = MAX_NAME_BYTES - ext.len() - 9;
    let end = stem.char_indices().take(keep_chars).map(|(i, c)| i + c.len_utf8()).take_while(|&n| n <= keep_bytes).last().unwrap_or(0);
    format!("{}-{:08x}{ext}", &stem[..end], hash as u32)
}

pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base.chars().map(|c| if c.is_alphanumeric() || "._- ".contains(c) { c } else { '_' }).collect();
    // Windows drops trailing dots and spaces, so `CON.` would still open the device
    let cleaned = cleaned.trim_start_matches('.').trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        return "resource".into();
    }

    let stem = cleaned.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let mut chars = stem.chars();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$");
    // COM1..COM9 and LPT1..LPT9, also with the superscript digits Windows treats as digits
    let numbered = stem.chars().count() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && chars.next_back().is_some_and(|c| matches!(c, '1'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'));
    let reserved = device || numbered;
    shorten(if reserved { format!("_{cleaned}") } else { cleaned })
}

/// Read a whole regular file of at most `max` bytes: a FIFO, a device or an oversized file is refused before anything is allocated
#[cfg(not(target_arch = "wasm32"))]
pub fn read_capped(path: impl AsRef<std::path::Path>, max: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let path = path.as_ref();
    let io = |e: std::io::Error| FormatError::Io(format!("{}: {e}", path.display()));
    // Check before open: opening a FIFO for reading blocks until a writer appears
    let regular = |m: std::fs::Metadata| if m.is_file() { Ok(m.len()) } else { Err(FormatError::Io(format!("{}: not a regular file", path.display()))) };
    regular(std::fs::metadata(path).map_err(io)?)?;
    let file = std::fs::File::open(path).map_err(io)?;
    let len = regular(file.metadata().map_err(io)?)?;
    if len > max {
        return Err(FormatError::Io(format!("{}: file is larger than {max} bytes", path.display())));
    }

    let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    file.take(max.saturating_add(1)).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() as u64 > max {
        return Err(FormatError::Io(format!("{}: file is larger than {max} bytes", path.display())));
    }
    Ok(bytes)
}

/// The file stem of an exported output: `pattern` with `$(graph)`, `$(identifier)` and `$(usage)` replaced, sanitized for file systems
pub fn output_name(pattern: &str, graph: &str, identifier: &str, usage: &str) -> String {
    let s = pattern.replace("$(graph)", graph).replace("$(identifier)", identifier).replace("$(usage)", usage);
    safe_file_name(&s)
}

/// Write `bytes` to `path` through a temporary file and a rename, so a failed write never leaves a truncated file behind
#[cfg(not(target_arch = "wasm32"))]
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("out");
    let mut file = None;
    let mut tmp = std::path::PathBuf::new();
    for attempt in 0..100u32 {
        tmp = parent.join(format!(".{name}.{}.{attempt}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(opened) => {
                file = Some(opened);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(FormatError::Io(format!("{}: {e}", tmp.display()))),
        }
    }
    let Some(mut file) = file else {
        return Err(FormatError::Io(format!("{}: could not create a temporary file", path.display())));
    };
    let res = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let res = res.and_then(|_| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res.map_err(|e| FormatError::Io(format!("{}: {e}", path.display())))
}

#[cfg(all(test, unix))]
mod tests {
    use super::write_atomic;

    #[test]
    fn write_atomic_does_not_follow_a_planted_temp_symlink() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("mc-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let target = dir.join("out.png");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, b"safe")?;
        std::os::unix::fs::symlink(&victim, dir.join("out.png.tmp"))?;
        write_atomic(&target, b"new").map_err(std::io::Error::other)?;
        assert_eq!(std::fs::read(&victim)?, b"safe");
        assert_eq!(std::fs::read(&target)?, b"new");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
