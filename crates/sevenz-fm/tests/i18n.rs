use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sevenz_fm::{App, Command, Locale, OpOutcome, Str};
use sevenz_fm_core::parse_slt;
use std::sync::Arc;

const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");

fn app() -> App {
    App::from_entries(Some("sample.7z".to_owned()), parse_slt(FIXTURE))
}

fn make_harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size([800.0, 600.0])
        .with_max_steps(16)
        .with_context_setup(sevenz_fm::install_cjk_font)
        .build_ui_state(|ui, app: &mut App| app.render(ui), app)
}

fn open_file_menu(harness: &mut Harness<'static, App>, locale: Locale) {
    harness
        .root()
        .get_by_label(Str::MenuFile.text(locale))
        .click();
    harness.run();
}

fn open_tools_menu(harness: &mut Harness<'static, App>, locale: Locale) {
    harness
        .root()
        .get_by_label(Str::MenuTools.text(locale))
        .click();
    harness.run();
}

fn switch_language(harness: &mut Harness<'static, App>, locale: Locale) {
    open_tools_menu(harness, Locale::En);
    let name = match locale {
        Locale::En => Str::LocaleEnglish,
        Locale::PtBr => Str::LocalePtBr,
        Locale::Es => Str::LocaleEs,
        Locale::ZhCn => Str::LocaleZhCn,
        Locale::Ru => Str::LocaleRu,
        Locale::De => Str::LocaleDe,
        Locale::Fr => Str::LocaleFr,
    };
    let entry = harness.root().get_by_label(name.text(Locale::En));
    entry.scroll_to_me();
    harness.run();
    harness.root().get_by_label(name.text(Locale::En)).click();
    harness.run();
    if locale.is_cjk() {
        harness.run();
        harness.run();
    } else {
        harness.run();
    }
    assert_eq!(harness.state().locale(), locale);
}

fn assert_rendered_surfaces(harness: &mut Harness<'static, App>, locale: Locale) {
    let root = harness.root();
    root.get_by_label(Str::MenuFile.text(locale));
    root.get_by_label(Str::MenuTools.text(locale));
    root.get_by_label(Str::ToolExtract.text(locale));
    for fragment in Str::ObjectsSelected.text(locale).split("{n}") {
        if !fragment.trim().is_empty() {
            root.get_by_label_contains(fragment);
        }
    }
}

#[test]
fn default_app_uses_english_without_a_supported_locale() {
    let mut harness = make_harness(app());
    harness.run();
    assert_eq!(harness.state().locale(), Locale::En);
    assert_rendered_surfaces(&mut harness, Locale::En);
    harness.root().get_by_label("File");
    harness.root().get_by_label("Extract");
    harness.root().get_by_label_contains("object(s) selected");
}

#[test]
fn supported_locale_is_auto_selected_through_the_injection_seam() {
    let app = App::with_locale_detection(None, None, Some("pt_BR.UTF-8"));
    let mut harness = make_harness(app);
    harness.run();
    assert_eq!(harness.state().locale(), Locale::PtBr);
    assert_rendered_surfaces(&mut harness, Locale::PtBr);
    harness.root().get_by_label("Arquivo");
    harness.root().get_by_label("Extrair");
    harness
        .root()
        .get_by_label_contains("objeto(s) selecionado(s)");

    let chinese = App::with_locale_detection(Some("zh_CN.UTF-8"), None, None);
    let mut harness = make_harness(chinese);
    harness.run();
    harness.run();
    assert_eq!(harness.state().locale(), Locale::ZhCn);
    assert_rendered_surfaces(&mut harness, Locale::ZhCn);
}

#[test]
fn manual_switch_reaches_every_shipped_language() {
    for locale in Locale::ALL {
        let mut harness = make_harness(app());
        harness.run();
        switch_language(&mut harness, locale);
        assert_rendered_surfaces(&mut harness, locale);
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::SetLocale { locale })
        );
    }
}

#[test]
fn dialogs_errors_and_status_follow_the_selected_language() {
    for locale in Locale::ALL {
        let mut harness = make_harness(App::with_locale(Some("sample.7z".to_owned()), locale));
        harness.run();
        open_file_menu(&mut harness, locale);
        harness
            .root()
            .get_by_label(Str::MenuNewArchive.text(locale))
            .click();
        harness.run();
        let dialog = Str::AddToArchive.text(locale);
        assert!(
            harness.root().query_by_label_contains(dialog).is_some(),
            "{locale:?} did not render {dialog:?}"
        );
        let format = Str::FormatLabel.text(locale);
        assert!(
            harness.root().query_by_label_contains(format).is_some(),
            "{locale:?} did not render {format:?}"
        );
    }
}

#[test]
fn localized_error_surface_uses_the_table() {
    for locale in Locale::ALL {
        let mut app = app();
        app.set_locale(locale);
        app.op_runner = Arc::new(|_op, _control| {
            Err(std::io::Error::other(
                "7zz exited with 2: cannot open".to_owned(),
            ))
        });
        let mut harness = make_harness(app);
        harness.run();
        harness.root().get_by_label("hello.txt").click();
        harness.run();
        harness
            .root()
            .get_by_label(Str::ToolExtract.text(locale))
            .click();
        harness.run();
        assert_eq!(
            harness.state().last_command(),
            Some(&Command::RequestExtract {
                paths: vec!["hello.txt".to_owned()]
            }),
            "{locale:?} did not dispatch the extract command"
        );
        harness
            .root()
            .get_by_label_contains(&Str::ExtractTitle.fmt(locale, &[("{archive}", "sample.7z")]))
            .get_by_label(Str::Ok.text(locale))
            .click();
        for _ in 0..500 {
            harness.run();
            if harness.state().error.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let expected =
            Str::ErrorPrefix.fmt(locale, &[("{error}", "7zz exited with 2: cannot open")]);
        assert!(
            harness.root().query_by_label_contains(&expected).is_some(),
            "{locale:?} did not render {expected:?}"
        );
    }
}

#[test]
fn cancel_confirmation_uses_the_selected_language() {
    for locale in Locale::ALL {
        let mut app = app();
        app.set_locale(locale);
        app.op_runner = Arc::new(|_op, mut control| {
            control.emit_line("working".to_owned());
            control.wait_for_cancel();
            Ok(OpOutcome::Cancelled)
        });
        let mut harness = make_harness(app);
        harness.run();
        harness.root().get_by_label("hello.txt").click();
        harness.run();
        harness
            .root()
            .get_by_label(Str::ToolExtract.text(locale))
            .click();
        harness.run();
        harness
            .root()
            .get_by_label_contains(&Str::ExtractTitle.fmt(locale, &[("{archive}", "sample.7z")]))
            .get_by_label(Str::Ok.text(locale))
            .click();
        harness.run();
        harness
            .root()
            .get_by_label(Str::Progress.text(locale))
            .get_by_label(Str::Cancel.text(locale))
            .click();
        harness.run();
        harness
            .root()
            .get_by_label(Str::ProgressAskCancel.text(locale));
        harness
            .root()
            .get_by_label(Str::ProgressAskCancel.text(locale))
            .get_by_label(Str::No.text(locale))
            .click();
        harness.run();
        harness
            .root()
            .get_by_label(Str::Progress.text(locale))
            .get_by_label(Str::Cancel.text(locale))
            .click();
        harness.run();
        harness
            .root()
            .get_by_label(Str::ProgressAskCancel.text(locale))
            .get_by_label(Str::Yes.text(locale))
            .click();
        for _ in 0..500 {
            harness.run();
            if harness.state().status.as_deref() == Some(Str::Cancelled.text(locale)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            harness.state().status.as_deref(),
            Some(Str::Cancelled.text(locale))
        );
    }
}

#[test]
fn chinese_font_installs_glyphs_without_panicking() {
    let ctx = egui::Context::default();
    sevenz_fm::install_cjk_font(&ctx);
    ctx.fonts_mut(|fonts| {
        assert!(
            fonts.has_glyphs(
                &egui::FontId::proportional(14.0),
                &format!(
                    "文件添加解压原生拖放需要启动时取消{}{}",
                    Str::ProgressAskCancel.text(Locale::ZhCn),
                    Str::ProgressErrors.text(Locale::ZhCn)
                ),
            ),
            "the installed CJK font must cover the shipped zh-CN labels"
        );
        assert!(
            fonts.has_glyphs(&egui::FontId::monospace(14.0), "日"),
            "monospace fallback must also cover CJK"
        );
    });
}

#[test]
fn chinese_labels_render_with_the_cjk_font() {
    let mut harness = make_harness(App::with_locale(None, Locale::ZhCn));
    harness.run();
    harness.run();
    harness.root().get_by_label("文件").click();
    harness.run();
    harness.root().get_by_label("打开存档…");
    harness.root().get_by_label("提取");
}
