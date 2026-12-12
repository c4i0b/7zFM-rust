use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{FsEntry, Locale, Str};
use sevenz_fm_next::{
    App, CJK_FONT, Command, LocaleText, OperationKind, OperationOutcome, OperationRequest,
    OperationRetry, OperationRunner, OperationSpec, PromptAnswer, render, setup_test,
};

fn app() -> App {
    App::with_entries(
        PathBuf::from("/home/caio/Downloads"),
        vec![
            FsEntry {
                name: "one.txt".into(),
                is_dir: false,
                size: Some(1),
                ..FsEntry::default()
            },
            FsEntry {
                name: "two.txt".into(),
                is_dir: false,
                size: Some(2),
                ..FsEntry::default()
            },
        ],
    )
}

fn harness(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app)
}

fn labels<'a>(nodes: impl Iterator<Item = egui_kittest::Node<'a>>) -> Vec<String> {
    nodes
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn top_level(harness: &Harness<'static, App>, locale: Locale) -> Vec<String> {
    let expected = [
        Str::MenuFile,
        Str::MenuEdit,
        Str::MenuView,
        Str::MenuFavorites,
        Str::MenuTools,
        Str::MenuHelp,
    ]
    .map(|key| key.text(locale).to_owned());
    let shown = labels(harness.root().query_all_by_role(Role::Button));
    expected
        .into_iter()
        .filter(|label| shown.contains(label))
        .collect()
}

fn open_language_menu(harness: &mut Harness<'static, App>, locale: Locale) {
    harness.get_by_label(Str::MenuView.text(locale)).click();
    harness.run();
    harness
        .get_by_label(Str::MenuAppearance.text(locale))
        .click();
    harness.run();
    harness
        .get_by_label(Str::LanguageLabel.text(locale))
        .click();
    harness.run();
}

fn wait_until(
    harness: &mut Harness<'static, App>,
    predicate: impl Fn(&Harness<'static, App>) -> bool,
) {
    for _ in 0..100 {
        harness.step();
        if predicate(harness) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("condition did not become true");
}

fn locale_name(locale: Locale) -> Str {
    match locale {
        Locale::En => Str::LocaleEnglish,
        Locale::PtBr => Str::LocalePtBr,
        Locale::Es => Str::LocaleEs,
        Locale::ZhCn => Str::LocaleZhCn,
        Locale::Ru => Str::LocaleRu,
        Locale::De => Str::LocaleDe,
        Locale::Fr => Str::LocaleFr,
    }
}

fn not_implemented(locale: Locale, key: Str) -> String {
    Str::NotImplementedLabel
        .text(locale)
        .replace("{label}", key.text(locale))
}

#[test]
fn the_app_locale_seam_forces_a_locale_and_falls_back_to_english() {
    assert_eq!(
        app()
            .with_locale_detection(Some("de_DE.UTF-8"), None, None)
            .locale(),
        Locale::De
    );
    assert_eq!(
        app()
            .with_locale_detection(None, None, Some("ja_JP.UTF-8"))
            .locale(),
        Locale::En
    );
    assert_eq!(
        app().with_locale_detection(None, None, None).locale(),
        Locale::En
    );
}

#[test]
fn a_session_language_switch_retranslates_every_rendered_surface() {
    let mut harness = harness(app().with_locale_detection(Some("pt_BR.UTF-8"), None, None));
    harness.run();
    let pt = Locale::PtBr;
    assert_eq!(
        top_level(&harness, pt),
        [
            Str::MenuFile.text(pt),
            Str::MenuEdit.text(pt),
            Str::MenuView.text(pt),
            Str::MenuFavorites.text(pt),
            Str::MenuTools.text(pt),
            Str::MenuHelp.text(pt),
        ]
    );
    assert!(
        !top_level(&harness, Locale::En).iter().any(|label| {
            labels(harness.root().query_all_by_role(Role::Button)).contains(label)
        })
    );

    let toolbar = [
        Str::AddButton,
        Str::ToolExtract,
        Str::ToolTest,
        Str::ToolCopy,
        Str::ToolMove,
        Str::MenuDelete,
        Str::ToolInfo,
    ]
    .map(|key| key.text(pt));
    let shown = labels(harness.root().query_all_by_role(Role::Button));
    for label in toolbar {
        assert!(
            shown.iter().any(|shown| shown == label),
            "no toolbar button {label:?}"
        );
    }
    assert!(
        harness
            .root()
            .query_by_label(Str::AddressLabel.text(pt))
            .is_some()
    );
    let headers = labels(harness.root().query_all_by_role(Role::ColumnHeader));
    for key in [Str::ColumnName, Str::ColumnSize, Str::ColumnModified] {
        assert!(
            headers.iter().any(|header| header == key.text(pt)),
            "no column {key:?}"
        );
    }
    let selection = Str::ObjectsSelected.fmt(pt, &[("{n}", "0 / 2")]);
    assert!(harness.root().query_by_label(&selection).is_some());

    open_language_menu(&mut harness, pt);
    let entries: Vec<String> = labels(
        harness
            .root()
            .query_all_by_role(Role::MenuItemCheckBox)
            .filter(|node| {
                node.accesskit_node().label().is_some_and(|label| {
                    Locale::ALL
                        .iter()
                        .any(|locale| locale_name(*locale).text(pt) == label)
                })
            }),
    );
    for locale in Locale::ALL {
        assert!(
            entries
                .iter()
                .any(|entry| entry == locale_name(locale).text(pt)),
            "no language entry for {locale:?}"
        );
    }
    let checked: Vec<String> = harness
        .root()
        .query_all_by_role(Role::MenuItemCheckBox)
        .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| {
            Locale::ALL
                .iter()
                .any(|locale| locale_name(*locale).text(pt) == *label)
        })
        .collect();
    assert_eq!(checked, [locale_name(pt).text(pt).to_owned()]);

    harness
        .get_by_label(locale_name(Locale::Ru).text(pt))
        .click();
    harness.run();
    assert_eq!(harness.state().locale(), Locale::Ru);
    let ru = Locale::Ru;
    let shown = labels(harness.root().query_all_by_role(Role::Button));
    assert!(!shown.iter().any(|label| label == Str::MenuFile.text(pt)));
    assert!(shown.iter().any(|label| label == Str::MenuFile.text(ru)));
    assert!(
        harness
            .root()
            .query_by_label(&Str::ObjectsSelected.fmt(ru, &[("{n}", "0 / 2")]))
            .is_some()
    );
    assert!(
        harness
            .root()
            .query_by_label(Str::ColumnName.text(ru))
            .is_some()
    );
    assert!(
        harness
            .root()
            .query_by_label(Str::AddressLabel.text(ru))
            .is_some()
    );

    harness.get_by_label(Str::MenuHelp.text(ru)).click();
    harness.run();
    harness.get_by_label(Str::MenuAboutShort.text(ru)).click();
    harness.run();
    assert!(
        harness
            .root()
            .get_by_role_and_label(Role::Window, Str::AboutTitle.text(ru))
            .query_by_label(Str::AboutDescription.text(ru))
            .is_some()
    );
}

#[test]
fn switching_language_retranslates_a_status_and_an_error_in_place() {
    let mut error_harness = harness(app());
    error_harness.run();
    error_harness
        .state_mut()
        .dispatch(Command::NotImplemented(Str::MenuFavorites));
    error_harness.run();
    assert_eq!(
        error_harness.state().error(),
        Some(not_implemented(Locale::En, Str::MenuFavorites))
    );
    error_harness
        .state_mut()
        .dispatch(Command::SetLocale(Locale::De));
    error_harness.run();
    let expected = not_implemented(Locale::De, Str::MenuFavorites);
    assert_eq!(error_harness.state().error(), Some(expected.clone()));
    assert!(
        error_harness
            .root()
            .query_by_label(expected.as_str())
            .is_some()
    );

    let runner: OperationRunner = Arc::new(|_, _| Ok(OperationOutcome::Completed));
    let mut status_harness = harness(app().with_operation_runner(runner));
    status_harness.run();
    status_harness
        .state_mut()
        .dispatch(Command::StartOperation(OperationRequest {
            kind: OperationKind::Test,
            description: LocaleText::key(Str::ProgressAdding),
            args: Vec::new(),
        }));
    wait_until(&mut status_harness, |status_harness| {
        status_harness.state().status() == Some(Str::TestedOk.text(Locale::En).to_owned())
    });
    status_harness
        .state_mut()
        .dispatch(Command::SetLocale(Locale::Fr));
    status_harness.run();
    assert_eq!(
        status_harness.state().status(),
        Some(Str::TestedOk.text(Locale::Fr).to_owned())
    );
    assert!(
        status_harness
            .root()
            .query_by_label(Str::TestedOk.text(Locale::Fr))
            .is_some()
    );
}

#[test]
fn a_running_operation_title_and_password_prompt_follow_the_locale() {
    let results = Arc::new(Mutex::new(VecDeque::from([
        Err(io::Error::other("password required: 7zz prompted")),
        Ok(OperationOutcome::Completed),
    ])));
    let runner: OperationRunner =
        Arc::new(move |_, _| results.lock().unwrap().pop_front().unwrap());
    let answers = Arc::new(Mutex::new(Vec::new()));
    let recorded_answers = answers.clone();
    let retry = OperationRetry::new(PathBuf::from("/tmp/a.7z"), true, false, move |answer| {
        recorded_answers.lock().unwrap().push(answer.clone());
        OperationRequest {
            kind: OperationKind::Extract,
            description: LocaleText::key(Str::ProgressExtracting),
            args: Vec::new(),
        }
    });
    let mut harness = harness(app().with_operation_runner(runner));
    harness
        .state_mut()
        .dispatch(Command::StartOperationWithRetry(OperationSpec {
            request: OperationRequest {
                kind: OperationKind::Extract,
                description: LocaleText::key(Str::ProgressExtracting),
                args: Vec::new(),
            },
            retry: Some(retry),
        }));
    wait_until(&mut harness, |harness| {
        harness
            .root()
            .query_by_label(Str::EnterPasswordWindow.text(Locale::En))
            .is_some()
    });
    harness.state_mut().dispatch(Command::SetLocale(Locale::Fr));
    harness.run();
    let fr = Locale::Fr;
    let window = harness
        .root()
        .get_by_role_and_label(Role::Window, Str::EnterPasswordWindow.text(fr));
    assert!(
        window
            .query_by_label(Str::EnterPasswordLabel.text(fr))
            .is_some()
    );
    assert!(window.query_by_label(Str::ShowPassword.text(fr)).is_some());
    assert!(window.query_by_label(Str::Ok.text(fr)).is_some());
    assert!(window.query_by_label(Str::Cancel.text(fr)).is_some());
    assert!(window.query_by_label(Str::PasswordField.text(fr)).is_some());
    assert!(
        window
            .query_by_label_contains("password required")
            .is_some()
    );
    harness.state_mut().password_prompt.as_mut().unwrap().value = "secret".into();
    harness.get_by_label(Str::Ok.text(fr)).click();
    wait_until(&mut harness, |_| {
        answers.lock().unwrap().as_slice() == [PromptAnswer::Password("secret".into())]
    });
}

#[test]
fn the_embedded_cjk_font_is_a_real_font_for_chinese_labels() {
    assert!(CJK_FONT.len() > 1000);
    assert_eq!(&CJK_FONT[..4], &[0x00, 0x01, 0x00, 0x00]);
    let mut harness = harness(app().with_locale_detection(None, None, Some("zh_CN.UTF-8")));
    harness.run();
    assert_eq!(harness.state().locale(), Locale::ZhCn);
    assert!(
        harness
            .root()
            .query_by_label(Str::MenuFile.text(Locale::ZhCn))
            .is_some()
    );
}
