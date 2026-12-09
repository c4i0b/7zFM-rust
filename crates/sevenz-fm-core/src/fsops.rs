use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOverwrite {
    Yes,
    YesToAll,
    No,
    NoToAll,
    AutoRename,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictInfo {
    pub source: String,
    pub destination: String,
    pub existing_size: Option<u64>,
    pub existing_modified: Option<u64>,
    pub new_size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOpOutcome {
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRequest {
    pub sources: Vec<PathBuf>,
    pub dest: PathBuf,
    pub move_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub accessed: Option<u64>,
    pub attributes: String,
}

fn epoch(
    metadata: &fs::Metadata,
    pick: fn(&fs::Metadata) -> io::Result<std::time::SystemTime>,
) -> Option<u64> {
    pick(metadata)
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
}

fn failure(action: &str, path: &Path, error: io::Error) -> io::Error {
    io::Error::other(format!("cannot {action} {}: {error}", path.display()))
}

fn name_of(path: &Path) -> io::Result<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| io::Error::other(format!("invalid path: {}", path.display())))
}

pub fn auto_rename_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (stem, extension) = match name.rfind('.') {
        Some(index) if index > 0 => (&name[..index], &name[index..]),
        _ => (name.as_str(), ""),
    };
    for counter in 1u64.. {
        let candidate = format!("{stem}_{counter}{extension}");
        let candidate_path = match path.parent() {
            Some(parent) => parent.join(&candidate),
            None => PathBuf::from(&candidate),
        };
        if !candidate_path.exists() {
            return candidate_path;
        }
    }
    unreachable!()
}

enum Mode {
    Ask,
    Overwrite,
    Skip,
    Rename,
}

enum Decision {
    Write(PathBuf),
    Skip,
    Cancel,
}

fn resolve_conflict(
    mode: &mut Mode,
    target: &Path,
    source: &Path,
    ask: &mut dyn FnMut(&ConflictInfo) -> FileOverwrite,
) -> io::Result<Decision> {
    let existing = fs::metadata(target).map_err(|error| failure("inspect", target, error))?;
    let choice = match *mode {
        Mode::Overwrite => FileOverwrite::Yes,
        Mode::Skip => FileOverwrite::No,
        Mode::Rename => FileOverwrite::AutoRename,
        Mode::Ask => {
            let info = ConflictInfo {
                source: source.display().to_string(),
                destination: target.display().to_string(),
                existing_size: (!existing.is_dir()).then_some(existing.len()),
                existing_modified: epoch(&existing, fs::Metadata::modified),
                new_size: fs::metadata(source)
                    .ok()
                    .filter(|metadata| !metadata.is_dir())
                    .map(|metadata| metadata.len()),
            };
            ask(&info)
        }
    };
    match choice {
        FileOverwrite::Yes => Ok(Decision::Write(target.to_path_buf())),
        FileOverwrite::YesToAll => {
            *mode = Mode::Overwrite;
            Ok(Decision::Write(target.to_path_buf()))
        }
        FileOverwrite::No => Ok(Decision::Skip),
        FileOverwrite::NoToAll => {
            *mode = Mode::Skip;
            Ok(Decision::Skip)
        }
        FileOverwrite::AutoRename => {
            *mode = Mode::Rename;
            Ok(Decision::Write(auto_rename_path(target)))
        }
        FileOverwrite::Cancel => Ok(Decision::Cancel),
    }
}

fn copy_entry(
    source: &Path,
    dest_dir: &Path,
    move_mode: bool,
    mode: &mut Mode,
    progress: &mut dyn FnMut(String),
    ask: &mut dyn FnMut(&ConflictInfo) -> FileOverwrite,
    cancelled: &mut dyn FnMut() -> bool,
) -> io::Result<FileOpOutcome> {
    if cancelled() {
        return Ok(FileOpOutcome::Cancelled);
    }
    let metadata = fs::metadata(source).map_err(|error| failure("read", source, error))?;
    let target = dest_dir.join(name_of(source)?);
    if metadata.is_dir() {
        if target.exists() {
            let existing =
                fs::metadata(&target).map_err(|error| failure("inspect", &target, error))?;
            if !existing.is_dir() {
                return Err(io::Error::other(format!(
                    "cannot replace file with folder with same name: {}",
                    target.display()
                )));
            }
        } else {
            progress(format!("creating {}", target.display()));
            fs::create_dir_all(&target).map_err(|error| failure("create", &target, error))?;
        }
        let mut children: Vec<PathBuf> = fs::read_dir(source)
            .map_err(|error| failure("read", source, error))?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<io::Result<Vec<_>>>()
            .map_err(|error| failure("read", source, error))?;
        children.sort();
        for child in children {
            if copy_entry(&child, &target, move_mode, mode, progress, ask, cancelled)?
                == FileOpOutcome::Cancelled
            {
                return Ok(FileOpOutcome::Cancelled);
            }
        }
        if move_mode {
            fs::remove_dir(source).map_err(|error| failure("remove", source, error))?;
        }
        return Ok(FileOpOutcome::Completed);
    }
    let mut target = target;
    if target.exists() {
        let existing = fs::metadata(&target).map_err(|error| failure("inspect", &target, error))?;
        if existing.is_dir() {
            return Err(io::Error::other(format!(
                "cannot replace folder with file with same name: {}",
                target.display()
            )));
        }
        match resolve_conflict(mode, &target, source, ask)? {
            Decision::Write(chosen) => target = chosen,
            Decision::Skip => return Ok(FileOpOutcome::Completed),
            Decision::Cancel => return Ok(FileOpOutcome::Cancelled),
        }
    }
    progress(format!(
        "copying {} -> {}",
        source.display(),
        target.display()
    ));
    fs::copy(source, &target).map_err(|error| {
        io::Error::other(format!(
            "cannot copy {} to {}: {error}",
            source.display(),
            target.display()
        ))
    })?;
    if move_mode {
        fs::remove_file(source).map_err(|error| failure("remove", source, error))?;
    }
    Ok(FileOpOutcome::Completed)
}

fn check_copy_request(request: &CopyRequest) -> io::Result<()> {
    let dest_meta =
        fs::metadata(&request.dest).map_err(|error| failure("read", &request.dest, error))?;
    if !dest_meta.is_dir() {
        return Err(io::Error::other(format!(
            "destination is not a folder: {}",
            request.dest.display()
        )));
    }
    let canonical_dest = fs::canonicalize(&request.dest).unwrap_or_else(|_| request.dest.clone());
    for source in &request.sources {
        let source_meta = fs::metadata(source).map_err(|error| failure("read", source, error))?;
        let canonical_source = fs::canonicalize(source).unwrap_or_else(|_| source.clone());
        if canonical_dest.join(name_of(source)?) == canonical_source {
            return Err(io::Error::other("cannot copy files onto itself"));
        }
        if source_meta.is_dir() && canonical_dest.starts_with(&canonical_source) {
            return Err(io::Error::other(format!(
                "cannot copy a folder into itself: {}",
                source.display()
            )));
        }
    }
    Ok(())
}

pub fn copy_items(
    request: &CopyRequest,
    progress: &mut dyn FnMut(String),
    ask: &mut dyn FnMut(&ConflictInfo) -> FileOverwrite,
    cancelled: &mut dyn FnMut() -> bool,
) -> io::Result<FileOpOutcome> {
    check_copy_request(request)?;
    let mut mode = Mode::Ask;
    for source in &request.sources {
        if copy_entry(
            source,
            &request.dest,
            request.move_mode,
            &mut mode,
            progress,
            ask,
            cancelled,
        )? == FileOpOutcome::Cancelled
        {
            return Ok(FileOpOutcome::Cancelled);
        }
    }
    Ok(FileOpOutcome::Completed)
}

pub fn delete_items(
    paths: &[PathBuf],
    progress: &mut dyn FnMut(String),
    cancelled: &mut dyn FnMut() -> bool,
) -> io::Result<FileOpOutcome> {
    for path in paths {
        if cancelled() {
            return Ok(FileOpOutcome::Cancelled);
        }
        let metadata = fs::symlink_metadata(path).map_err(|error| failure("read", path, error))?;
        progress(format!("deleting {}", path.display()));
        if metadata.is_dir() {
            fs::remove_dir_all(path).map_err(|error| failure("delete", path, error))?;
        } else {
            fs::remove_file(path).map_err(|error| failure("delete", path, error))?;
        }
    }
    Ok(FileOpOutcome::Completed)
}

pub fn rename_item(path: &Path, new_name: &str) -> io::Result<()> {
    if crate::validate_folder_name(new_name).is_err() {
        return Err(io::Error::other(format!("invalid name: {new_name}")));
    }
    let target = path.with_file_name(new_name);
    fs::rename(path, &target).map_err(|error| failure("rename", path, error))
}

pub fn create_folder(path: &Path) -> io::Result<()> {
    fs::create_dir(path).map_err(|error| failure("create folder", path, error))
}

pub fn create_file(path: &Path) -> io::Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(|_| ())
        .map_err(|error| failure("create file", path, error))
}

pub fn parse_volume_sizes(input: &str) -> Option<Vec<u64>> {
    let bytes = input.as_bytes();
    let mut values: Vec<u64> = Vec::new();
    let mut previous_was_number = false;
    let mut index = 0;
    while index < bytes.len() {
        let c = bytes[index] as char;
        index += 1;
        if c == ' ' {
            continue;
        }
        if c == '-' {
            return Some(values);
        }
        if previous_was_number {
            previous_was_number = false;
            let bits = match c.to_ascii_lowercase() {
                'b' => Some(0u32),
                'k' => Some(10),
                'm' => Some(20),
                'g' => Some(30),
                't' => Some(40),
                _ => None,
            };
            if let Some(bits) = bits {
                let value = values.last_mut()?;
                if bits != 0 {
                    if *value >= (1u64 << (64 - bits)) {
                        return None;
                    }
                    *value <<= bits;
                }
                while index < bytes.len() && bytes[index] == b' ' {
                    index += 1;
                }
                continue;
            }
        }
        index -= 1;
        let start = index;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if start == end {
            return None;
        }
        let value: u64 = input[start..end].parse().ok()?;
        if value == 0 {
            return None;
        }
        values.push(value);
        previous_was_number = true;
        index = end;
    }
    Some(values)
}

pub fn split_volume_count(size: u64, volumes: &[u64]) -> Option<u64> {
    let last = *volumes.last()?;
    let mut remaining = size;
    for (index, volume) in volumes.iter().enumerate() {
        if *volume >= remaining {
            return Some(index as u64 + 1);
        }
        remaining -= volume;
    }
    if last == 0 {
        return None;
    }
    Some(volumes.len() as u64 + remaining.saturating_sub(1) / last + 1)
}

pub fn split_volume_digits(count: u64) -> usize {
    count.to_string().len().max(3)
}

pub fn split_volume_file_name(base: &str, index: u64, digits: usize) -> String {
    format!("{base}.{index:0digits$}")
}

fn volume_parts(path: &Path) -> Option<(&str, u64, usize)> {
    let name = path.file_name()?.to_str()?;
    let (base, suffix) = name.rsplit_once('.')?;
    if suffix.len() < 2 || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((base, suffix.parse().ok()?, suffix.len()))
}

pub fn discover_split_volumes(path: &Path) -> io::Result<Vec<PathBuf>> {
    let (base, _, digits) = volume_parts(path).ok_or_else(|| {
        io::Error::other(format!("cannot detect {} as split file", path.display()))
    })?;
    let directory = path.parent().unwrap_or_else(|| Path::new(""));
    let mut parts = Vec::new();
    for index in 1u64.. {
        let candidate = directory.join(split_volume_file_name(base, index, digits));
        if !candidate.is_file() {
            break;
        }
        parts.push(candidate);
    }
    Ok(parts)
}

pub fn split_file(
    path: &Path,
    dest_dir: &Path,
    volumes: &[u64],
    progress: &mut dyn FnMut(String),
    cancelled: &mut dyn FnMut() -> bool,
) -> io::Result<FileOpOutcome> {
    let metadata = fs::metadata(path).map_err(|error| failure("read", path, error))?;
    if metadata.is_dir() {
        return Err(io::Error::other(format!(
            "cannot split a folder: {}",
            path.display()
        )));
    }
    let count = split_volume_count(metadata.len(), volumes)
        .ok_or_else(|| io::Error::other("no volume size"))?;
    if count <= 1 {
        return Err(io::Error::other(
            "volume size must be smaller than size of original file",
        ));
    }
    fs::create_dir_all(dest_dir).map_err(|error| failure("create", dest_dir, error))?;
    let base = name_of(path)?;
    let digits = split_volume_digits(count);
    let mut input = fs::File::open(path).map_err(|error| failure("read", path, error))?;
    let mut buffer = vec![0u8; 1 << 20];
    let mut output: Option<fs::File> = None;
    let mut written = 0u64;
    let mut volume_index = 0usize;
    let mut file_index = 0u64;
    let mut last_report = 0u64;
    loop {
        if cancelled() {
            return Ok(FileOpOutcome::Cancelled);
        }
        let volume_size = volumes[volume_index.min(volumes.len() - 1)];
        let want = (volume_size - written).min(buffer.len() as u64) as usize;
        let read = input
            .read(&mut buffer[..want])
            .map_err(|error| failure("read", path, error))?;
        if read == 0 {
            break;
        }
        if output.is_none() {
            file_index += 1;
            let name = split_volume_file_name(&base, file_index, digits);
            let target = dest_dir.join(&name);
            progress(format!("creating {}", target.display()));
            output = Some(
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                    .map_err(|error| failure("create", &target, error))?,
            );
            written = 0;
        }
        output
            .as_mut()
            .expect("volume output")
            .write_all(&buffer[..read])
            .map_err(|error| failure("write", dest_dir, error))?;
        written += read as u64;
        if written == volume_size {
            output = None;
            written = 0;
            if volume_index + 1 < volumes.len() {
                volume_index += 1;
            }
        }
        if written.saturating_sub(last_report) >= 4 << 20 {
            last_report = written;
            progress(format!("writing {}", dest_dir.display()));
        }
    }
    Ok(FileOpOutcome::Completed)
}

pub fn combine_files(
    parts: &[PathBuf],
    dest_dir: &Path,
    progress: &mut dyn FnMut(String),
    cancelled: &mut dyn FnMut() -> bool,
) -> io::Result<FileOpOutcome> {
    if parts.len() < 2 {
        return Err(io::Error::other(
            "cannot find more than one part of split file",
        ));
    }
    let mut parsed = Vec::new();
    for part in parts {
        let (base, index, digits) = volume_parts(part).ok_or_else(|| {
            io::Error::other(format!("cannot detect {} as split file", part.display()))
        })?;
        parsed.push((part, base.to_owned(), index, digits));
    }
    let first_base = parsed[0].1.clone();
    let first_digits = parsed[0].3;
    for (part, base, index, digits) in &parsed {
        if *base != first_base || *digits != first_digits || *index == 0 {
            return Err(io::Error::other(format!(
                "cannot combine {} with the other parts",
                part.display()
            )));
        }
    }
    parsed.sort_by_key(|(_, _, index, _)| *index);
    for (position, (part, _, index, _)) in parsed.iter().enumerate() {
        if *index != position as u64 + 1 {
            let missing = split_volume_file_name(&first_base, position as u64 + 1, first_digits);
            return Err(io::Error::other(format!(
                "missing part {missing} next to {}",
                part.display()
            )));
        }
    }
    fs::create_dir_all(dest_dir).map_err(|error| failure("create", dest_dir, error))?;
    let output_path = dest_dir.join(first_base);
    if output_path.exists() {
        return Err(io::Error::other(format!(
            "file {} is already exist",
            output_path.display()
        )));
    }
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output_path)
        .map_err(|error| failure("create", &output_path, error))?;
    let mut buffer = vec![0u8; 1 << 20];
    let mut total = 0u64;
    for (part, _, _, _) in &parsed {
        if cancelled() {
            return Ok(FileOpOutcome::Cancelled);
        }
        progress(format!("reading {}", part.display()));
        let mut input = fs::File::open(part).map_err(|error| failure("read", part, error))?;
        loop {
            let read = input
                .read(&mut buffer)
                .map_err(|error| failure("read", part, error))?;
            if read == 0 {
                break;
            }
            output
                .write_all(&buffer[..read])
                .map_err(|error| failure("write", &output_path, error))?;
            total += read as u64;
            if total >= 4 << 20 {
                total = 0;
                progress(format!("writing {}", output_path.display()));
            }
        }
    }
    Ok(FileOpOutcome::Completed)
}

pub fn file_info(path: &Path) -> io::Result<FileInfo> {
    let metadata = fs::metadata(path).map_err(|error| failure("read", path, error))?;
    let mut attributes = String::new();
    attributes.push(if metadata.is_dir() { 'D' } else { 'A' });
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o222 == 0 {
            attributes.push('R');
        }
    }
    #[cfg(not(unix))]
    if metadata.permissions().readonly() {
        attributes.push('R');
    }
    Ok(FileInfo {
        name: name_of(path)?,
        path: path.display().to_string(),
        is_dir: metadata.is_dir(),
        size: (!metadata.is_dir()).then_some(metadata.len()),
        modified: epoch(&metadata, fs::Metadata::modified),
        created: epoch(&metadata, fs::Metadata::created),
        accessed: epoch(&metadata, fs::Metadata::accessed),
        attributes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_sizes_parse_upstream_units_spaces_and_the_stop_marker() {
        assert_eq!(parse_volume_sizes("10M"), Some(vec![10 << 20]));
        assert_eq!(parse_volume_sizes("10 M"), Some(vec![10 << 20]));
        assert_eq!(parse_volume_sizes("650M - CD"), Some(vec![650 << 20]));
        assert_eq!(
            parse_volume_sizes("4 2K 1G"),
            Some(vec![4, 2 << 10, 1 << 30])
        );
        assert_eq!(parse_volume_sizes("1b"), Some(vec![1]));
        assert_eq!(parse_volume_sizes("0"), None);
        assert_eq!(parse_volume_sizes("10X"), None);
        assert_eq!(parse_volume_sizes(""), Some(Vec::new()));
    }

    #[test]
    fn volume_count_matches_the_upstream_split_formula() {
        assert_eq!(split_volume_count(10, &[4, 4]), Some(3));
        assert_eq!(split_volume_count(8, &[4, 4]), Some(2));
        assert_eq!(split_volume_count(10, &[4, 2]), Some(4));
        assert_eq!(split_volume_count(10, &[10]), Some(1));
        assert_eq!(split_volume_count(10, &[]), None);
    }

    #[test]
    fn volume_names_use_at_least_three_digit_sequences() {
        assert_eq!(
            split_volume_file_name("payload.bin", 1, 3),
            "payload.bin.001"
        );
        assert_eq!(split_volume_digits(3), 3);
        assert_eq!(split_volume_digits(999), 3);
        assert_eq!(split_volume_digits(1000), 4);
    }
}
