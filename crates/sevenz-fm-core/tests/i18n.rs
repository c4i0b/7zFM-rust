use sevenz_fm_core::{Locale, Str};

#[test]
fn every_shipped_table_has_a_translation_for_every_key() {
    for locale in Locale::ALL {
        for key in Str::ALL {
            let value = key.text(locale);
            assert!(!value.is_empty(), "missing {key:?} for {locale:?}");
            assert!(
                value != key.text(Locale::En)
                    || locale == Locale::En
                    || is_intentionally_identical(locale, key),
                "{locale:?} fell back to English for {key:?}"
            );
        }
    }
}

fn is_intentionally_identical(locale: Locale, key: Str) -> bool {
    if matches!(
        key,
        Str::AppTitle
            | Str::LocaleEnglish
            | Str::LocalePtBr
            | Str::LocaleEs
            | Str::LocaleZhCn
            | Str::LocaleRu
            | Str::LocaleDe
            | Str::LocaleFr
            | Str::OptionsSummary
            | Str::CopyInfoLayout
            | Str::CopyInfoItem
            | Str::FormatSevenZ
            | Str::FormatZip
            | Str::MethodLzma2
            | Str::MethodLzma
            | Str::Ok
            | Str::LevelNormal
            | Str::LevelUltra
            | Str::AboutVersion
            | Str::AboutDate
            | Str::AboutCopyright
            | Str::AboutHomepage
            | Str::BrowseEllipsis
            | Str::MenuCrc
            | Str::MenuSevenZip
            | Str::MenuHashCrc32
            | Str::MenuHashCrc64
            | Str::MenuHashXxh64
            | Str::MenuHashMd5
            | Str::MenuHashSha1
            | Str::MenuHashSha256
            | Str::MenuHashSha384
            | Str::MenuHashSha512
            | Str::MenuHashSha3_256
            | Str::MenuHashBlake2Sp
            | Str::MenuHashAll
            | Str::PageSevenZip
            | Str::PageEditor
            | Str::EditorLabel
            | Str::ThemeFluent
            | Str::MenuMode
    ) {
        return true;
    }
    match locale {
        Locale::PtBr => matches!(key, Str::Bytes | Str::MenuBenchmark),
        Locale::Es => matches!(
            key,
            Str::Bytes | Str::ErrorPrefix | Str::No | Str::MenuBenchmark
        ),
        Locale::De => matches!(
            key,
            Str::ColumnName
                | Str::RowName
                | Str::FormatLabel
                | Str::LevelLabel
                | Str::Threads
                | Str::ColumnBlock
                | Str::MenuBenchmark
        ),
        Locale::Fr => matches!(
            key,
            Str::LevelMaximum
                | Str::RowType
                | Str::Options
                | Str::MenuOptions
                | Str::MessageColumn
                | Str::MenuBenchmark
        ),
        Locale::En | Locale::Ru | Locale::ZhCn => false,
    }
}

#[test]
fn upstream_string_rows_use_exact_english_captions_parity_s_error_renaming_parity_s_folders_history()
 {
    assert_eq!(
        Str::ErrorRenaming.text(Locale::En),
        "Error Renaming File or Folder"
    );
    assert_eq!(Str::FoldersHistoryTitle.text(Locale::En), "Folders History");
}

#[test]
fn upstream_engine_captions_use_exact_resource_and_help_strings_parity_m_crc32_parity_m_benchmark_parity_s_checksum_information()
 {
    assert_eq!(Str::MenuCrc.text(Locale::En), "CRC");
    assert_eq!(Str::MenuHashCrc32.text(Locale::En), "CRC-32");
    assert_eq!(Str::MenuHashCrc64.text(Locale::En), "CRC-64");
    assert_eq!(Str::MenuHashXxh64.text(Locale::En), "XXH64");
    assert_eq!(Str::MenuHashMd5.text(Locale::En), "MD5");
    assert_eq!(Str::MenuHashSha1.text(Locale::En), "SHA-1");
    assert_eq!(Str::MenuHashSha256.text(Locale::En), "SHA-256");
    assert_eq!(Str::MenuHashSha384.text(Locale::En), "SHA-384");
    assert_eq!(Str::MenuHashSha512.text(Locale::En), "SHA-512");
    assert_eq!(Str::MenuHashSha3_256.text(Locale::En), "SHA3-256");
    assert_eq!(Str::MenuHashBlake2Sp.text(Locale::En), "BLAKE2sp");
    assert_eq!(Str::MenuHashAll.text(Locale::En), "*");
    assert_eq!(Str::MenuBenchmark.text(Locale::En), "Benchmark");
    assert_eq!(
        Str::MenuDeleteFromArchive.text(Locale::En),
        "Delete files from archive"
    );
    assert_eq!(
        Str::MenuRenameInArchive.text(Locale::En),
        "Rename files in archive"
    );
    assert_eq!(
        Str::ChecksumCalculating.text(Locale::En),
        "Checksum calculating..."
    );
    assert_eq!(
        Str::ChecksumInformation.text(Locale::En),
        "Checksum information"
    );
    assert_eq!(
        Str::ChecksumCrcData.text(Locale::En),
        "CRC checksum for data:"
    );
}

#[test]
fn menu_accelerators_use_the_upstream_key_names() {
    for (key, accelerator) in [
        (Str::MenuOpen, "Enter"),
        (Str::MenuOpenInside, "Ctrl+PgDn"),
        (Str::MenuOpenOutside, "Shift+Enter"),
        (Str::MenuFileView, "F3"),
        (Str::MenuFileEdit, "F4"),
        (Str::MenuRename, "F2"),
        (Str::MenuCopyTo, "F5"),
        (Str::MenuMoveTo, "F6"),
        (Str::MenuDelete, "Del"),
        (Str::MenuProperties, "Alt+Enter"),
        (Str::CreateFolder, "F7"),
        (Str::MenuCreateFile, "Ctrl+N"),
    ] {
        assert_eq!(key.accelerator(), Some(accelerator), "{key:?}");
    }
    assert_eq!(Str::MenuSplitFile.accelerator(), None);
    assert_eq!(Str::MenuCombineFiles.accelerator(), None);
}

#[test]
fn folder_tree_toggle_uses_the_owner_chosen_ctrl_b_accelerator() {
    assert_eq!(Str::ShowFolderTree.accelerator(), Some("Ctrl+B"));
}

#[test]
fn formatting_replaces_every_placeholder() {
    let value = Str::ObjectsSelected.fmt(Locale::En, &[("{n}", "3")]);
    assert_eq!(value, "3 object(s) selected");
}

#[test]
fn unsupported_or_absent_locale_defaults_to_english() {
    assert_eq!(Locale::from_values(None, None, None), Locale::En);
    assert_eq!(
        Locale::from_values(Some("C"), Some("POSIX"), None),
        Locale::En
    );
    assert_eq!(
        Locale::from_values(None, None, Some("ja_JP.UTF-8")),
        Locale::En
    );
    assert_eq!(
        Locale::from_values(None, None, Some("zh_TW.UTF-8")),
        Locale::En
    );
}

#[test]
fn locale_detection_honors_lc_all_then_lc_messages_then_lang() {
    assert_eq!(
        Locale::from_values(Some("de_DE.UTF-8"), Some("es_ES.UTF-8"), Some("fr_FR")),
        Locale::De
    );
    assert_eq!(
        Locale::from_values(None, Some("ru_RU.UTF-8"), Some("pt_BR.UTF-8")),
        Locale::Ru
    );
    assert_eq!(Locale::from_values(None, None, Some("pt-BR")), Locale::PtBr);
    assert_eq!(
        Locale::from_values(None, None, Some("zh_CN.UTF-8")),
        Locale::ZhCn
    );
    assert_eq!(Locale::from_values(None, None, Some("es")), Locale::Es);
    assert_eq!(
        Locale::from_values(None, None, Some("de_DE@euro")),
        Locale::De
    );
}

#[test]
fn only_chinese_is_marked_as_cjk() {
    assert!(Locale::ZhCn.is_cjk());
    for locale in Locale::ALL {
        if locale != Locale::ZhCn {
            assert!(!locale.is_cjk(), "{locale:?} must use the default font");
        }
    }
}

#[test]
fn label_helpers_map_to_table_keys() {
    use sevenz_fm_core::SortKey;
    assert_eq!(SortKey::Name.header(), Str::ColumnName);
    assert_eq!(SortKey::Size.header(), Str::ColumnSize);
    assert_eq!(SortKey::Modified.header(), Str::ColumnModified);
    assert_eq!(Str::LevelNormal.text(Locale::En), "Normal");
    assert_eq!(Str::ColumnCreated.text(Locale::En), "Created");
    assert_eq!(Str::ColumnComment.text(Locale::En), "Comment");
    assert_eq!(Str::ColumnFolders.text(Locale::En), "Folders");
    assert_eq!(Str::ColumnFiles.text(Locale::En), "Files");
    assert_eq!(Str::UpdateSynchronize.text(Locale::En), "Synchronize files");
    assert_eq!(Str::MethodLzma2.text(Locale::En), "LZMA2");
}

#[test]
fn folder_name_validation_uses_table_keys() {
    use sevenz_fm_core::validate_folder_name;
    assert_eq!(validate_folder_name(""), Err(Str::EnterFolderName));
    assert_eq!(validate_folder_name("../x"), Err(Str::InvalidFolderName));
    assert_eq!(validate_folder_name("ok"), Ok(()));
}
