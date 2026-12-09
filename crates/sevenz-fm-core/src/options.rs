use crate::Str;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    SevenZ,
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Store,
    Fastest,
    Fast,
    Normal,
    Maximum,
    Ultra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Lzma2,
    Lzma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateMode {
    AddAndReplace,
    UpdateAndAdd,
    FreshenExisting,
    Synchronize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteMode {
    Overwrite,
    Skip,
    RenameNew,
    RenameExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathMode {
    #[default]
    Full,
    NoPaths,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Crc32,
    Crc64,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
    Sha3_256,
    Md5,
    Xxh64,
    Blake2Sp,
    All,
}

impl HashAlgorithm {
    pub fn switch(self) -> &'static str {
        match self {
            Self::Crc32 => "-scrcCRC32",
            Self::Crc64 => "-scrcCRC64",
            Self::Sha1 => "-scrcSHA1",
            Self::Sha256 => "-scrcSHA256",
            Self::Sha384 => "-scrcSHA384",
            Self::Sha512 => "-scrcSHA512",
            Self::Sha3_256 => "-scrcSHA3-256",
            Self::Md5 => "-scrcMD5",
            Self::Xxh64 => "-scrcXXH64",
            Self::Blake2Sp => "-scrcBLAKE2SP",
            Self::All => "-scrc*",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct HashOptions {
    pub algorithm: HashAlgorithm,
    pub paths: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct BenchmarkOptions {
    pub iterations: Option<u32>,
    pub threads: Option<u32>,
    pub dict_mb: Option<u32>,
    pub time_ms: Option<u32>,
}

impl Default for HashOptions {
    fn default() -> Self {
        Self {
            algorithm: HashAlgorithm::Crc32,
            paths: Vec::new(),
        }
    }
}

impl Format {
    pub fn label(self) -> Str {
        match self {
            Self::SevenZ => Str::FormatSevenZ,
            Self::Zip => Str::FormatZip,
        }
    }
}

impl Level {
    pub fn label(self) -> Str {
        match self {
            Self::Store => Str::LevelStore,
            Self::Fastest => Str::LevelFastest,
            Self::Fast => Str::LevelFast,
            Self::Normal => Str::LevelNormal,
            Self::Maximum => Str::LevelMaximum,
            Self::Ultra => Str::LevelUltra,
        }
    }
}

impl Method {
    pub fn label(self) -> Str {
        match self {
            Self::Lzma2 => Str::MethodLzma2,
            Self::Lzma => Str::MethodLzma,
        }
    }
}

impl UpdateMode {
    pub fn label(self) -> Str {
        match self {
            Self::AddAndReplace => Str::UpdateAddReplace,
            Self::UpdateAndAdd => Str::UpdateUpdateAdd,
            Self::FreshenExisting => Str::UpdateFreshen,
            Self::Synchronize => Str::UpdateSynchronize,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct AddOptions {
    pub archive: String,
    pub paths: Vec<String>,
    pub format: Format,
    pub level: Level,
    pub method: Option<Method>,
    pub dict_mb: Option<u32>,
    pub threads: Option<u32>,
    pub update: UpdateMode,
    pub password: Option<String>,
    pub encrypt_filenames: bool,
    pub solid: bool,
    pub split: Option<String>,
    pub compress_shared: bool,
    pub delete_after: bool,
    pub parameters: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExtractOptions {
    pub archive: PathBuf,
    pub paths: Vec<String>,
    pub dest: PathBuf,
    pub password: Option<String>,
    pub overwrite: Option<OverwriteMode>,
    pub path_mode: PathMode,
    pub eliminate_dup: bool,
}

impl fmt::Debug for ExtractOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtractOptions")
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("dest", &self.dest)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("overwrite", &self.overwrite)
            .field("path_mode", &self.path_mode)
            .field("eliminate_dup", &self.eliminate_dup)
            .finish()
    }
}

impl fmt::Debug for AddOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddOptions")
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("format", &self.format)
            .field("level", &self.level)
            .field("method", &self.method)
            .field("dict_mb", &self.dict_mb)
            .field("threads", &self.threads)
            .field("update", &self.update)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("encrypt_filenames", &self.encrypt_filenames)
            .field("solid", &self.solid)
            .field("split", &self.split)
            .field("compress_shared", &self.compress_shared)
            .field("delete_after", &self.delete_after)
            .field("parameters", &self.parameters)
            .finish()
    }
}

impl Default for AddOptions {
    fn default() -> Self {
        Self {
            archive: String::new(),
            paths: Vec::new(),
            format: Format::SevenZ,
            level: Level::Normal,
            method: None,
            dict_mb: None,
            threads: None,
            update: UpdateMode::AddAndReplace,
            password: None,
            encrypt_filenames: false,
            solid: false,
            split: None,
            compress_shared: false,
            delete_after: false,
            parameters: None,
        }
    }
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            archive: PathBuf::new(),
            paths: Vec::new(),
            dest: PathBuf::new(),
            password: None,
            overwrite: None,
            path_mode: PathMode::Full,
            eliminate_dup: false,
        }
    }
}

pub fn validate_add_options(options: &AddOptions) -> io::Result<()> {
    if options.paths.is_empty() {
        return Err(io::Error::other("no files selected"));
    }
    if options.password.as_deref().is_some_and(str::is_empty) {
        return Err(io::Error::other(
            "password must not be empty: 7zz -p with no value waits on a TTY prompt",
        ));
    }
    if options.encrypt_filenames && options.password.is_none() {
        return Err(io::Error::other(
            "encrypting filenames requires a password: without one 7zz (26.06, null stdin) \
             silently creates the archive unencrypted",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_labels_are_table_keys() {
        use crate::Locale;
        assert_eq!(Format::SevenZ.label(), Str::FormatSevenZ);
        assert_eq!(Format::Zip.label(), Str::FormatZip);
        assert_eq!(Level::Store.label(), Str::LevelStore);
        assert_eq!(Level::Ultra.label(), Str::LevelUltra);
        assert_eq!(Method::Lzma2.label(), Str::MethodLzma2);
        assert_eq!(UpdateMode::Synchronize.label(), Str::UpdateSynchronize);
        assert_eq!(Str::LevelStore.text(Locale::En), "Store");
    }

    #[test]
    fn add_options_debug_never_leaks_the_password() {
        let options = AddOptions {
            password: Some("hunter2".to_owned()),
            ..AddOptions::default()
        };
        let debug = format!("{options:?}");
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn extract_options_debug_never_leaks_the_password() {
        let options = ExtractOptions {
            password: Some("hunter2".to_owned()),
            ..ExtractOptions::default()
        };
        let debug = format!("{options:?}");
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn add_validation_accepts_a_complete_request() {
        let options = AddOptions {
            archive: "/tmp/out.7z".to_owned(),
            paths: vec!["a.txt".to_owned()],
            ..AddOptions::default()
        };
        validate_add_options(&options).expect("complete request");
    }

    #[test]
    fn add_validation_refuses_an_empty_path_list() {
        let error = validate_add_options(&AddOptions::default()).expect_err("bare 7zz adds cwd");
        assert!(error.to_string().contains("no files selected"), "{error}");
    }

    #[test]
    fn add_validation_refuses_an_empty_password() {
        let options = AddOptions {
            paths: vec!["a.txt".to_owned()],
            password: Some(String::new()),
            ..AddOptions::default()
        };
        let error = validate_add_options(&options).expect_err("empty -p waits on a TTY");
        assert!(
            error.to_string().contains("password must not be empty"),
            "{error}"
        );
    }

    #[test]
    fn add_validation_refuses_encrypt_filenames_without_a_password() {
        let options = AddOptions {
            paths: vec!["a.txt".to_owned()],
            encrypt_filenames: true,
            ..AddOptions::default()
        };
        let error = validate_add_options(&options).expect_err("encryption needs a password");
        assert!(error.to_string().contains("password"), "{error}");
    }
}
