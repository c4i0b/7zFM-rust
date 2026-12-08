use std::fs;
use std::io;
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
