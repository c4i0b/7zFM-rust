use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sevenz_fm_core::{Entry, FsEntry, Locale, OverwriteMode};
use sevenz_fm_next::{
    App, ArchiveLister, Command, OperationKind, OperationOutcome, OperationRequest, OperationRetry,
    OperationRunner, OperationSpec, PromptAnswer, render, setup_test,
};

const ARCHIVE: &str = "/tmp/a.7z";

fn failure(text: &str) -> io::Result<OperationOutcome> {
    Err(io::Error::other(text))
}

fn success() -> io::Result<OperationOutcome> {
    Ok(OperationOutcome::Completed)
}

fn fake_runner(
    results: Arc<Mutex<VecDeque<io::Result<OperationOutcome>>>>,
    calls: Arc<Mutex<usize>>,
) -> OperationRunner {
    Arc::new(move |_, _| {
        *calls.lock().unwrap() += 1;
        results.lock().unwrap().pop_front().unwrap_or_else(success)
    })
}

fn retry_spec(
    answers: &Arc<Mutex<Vec<PromptAnswer>>>,
    password: bool,
    overwrite: bool,
) -> OperationSpec {
    let answers = answers.clone();
    let retry = OperationRetry::new(PathBuf::from(ARCHIVE), password, overwrite, move |answer| {
        answers.lock().unwrap().push(answer.clone());
        OperationRequest {
            kind: OperationKind::Extract,
            description: "Retrying extraction".into(),
            args: Vec::new(),
        }
    });
    OperationSpec {
        request: OperationRequest {
            kind: OperationKind::Extract,
            description: "Extracting".into(),
            args: Vec::new(),
        },
        retry: Some(retry),
    }
}

fn harness(runner: OperationRunner) -> Harness<'static, App> {
    let app = App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
        .with_operation_runner(runner);
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app)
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

fn window<'a>(harness: &'a Harness<'static, App>, title: &'a str) -> egui_kittest::Node<'a> {
    harness.root().get_by_role_and_label(Role::Window, title)
}

fn dialog_buttons(harness: &Harness<'static, App>, title: &str) -> Vec<String> {
    window(harness, title)
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn dialog_labels(harness: &Harness<'static, App>, title: &str) -> Vec<String> {
    window(harness, title)
        .query_all_by(|node| matches!(node.role(), Role::Label | Role::CheckBox | Role::TextInput))
        .filter_map(|node| {
            let node = node.accesskit_node();
            if node.role() == Role::Label {
                node.value()
            } else {
                node.label()
            }
        })
        .collect()
}

#[test]
fn a_password_failure_shows_the_shared_dialog_and_the_answer_retries_the_operation() {
    let answers = Arc::new(Mutex::new(Vec::new()));
    let results = Arc::new(Mutex::new(VecDeque::from([
        failure("wrong password: Cannot open encrypted archive. Wrong password?"),
        success(),
    ])));
    let calls = Arc::new(Mutex::new(0));
    let mut harness = harness(fake_runner(results, calls.clone()));
    harness
        .state_mut()
        .dispatch(Command::StartOperationWithRetry(retry_spec(
            &answers, true, false,
        )));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    assert!(!harness.state().is_operation_running(OperationKind::Extract));
    assert_eq!(
        harness.state().remembered_password(Path::new(ARCHIVE)),
        None
    );
    insta::assert_snapshot!(dialog_buttons(&harness, "Enter password").join("\n"));
    insta::assert_snapshot!(dialog_labels(&harness, "Enter password").join("\n"));
    assert!(
        window(&harness, "Enter password")
            .query_by_role(Role::CheckBox)
            .is_some()
    );
    window(&harness, "Enter password")
        .get_by_label("Show password")
        .click();
    harness.run();
    assert!(
        harness
            .state()
            .password_prompt
            .as_ref()
            .unwrap()
            .show_password
    );

    harness.state_mut().password_prompt.as_mut().unwrap().value = "open-sesame".to_owned();
    harness.get_by_label("OK").click();
    harness.run();
    {
        let seen = answers.lock().unwrap();
        assert!(
            matches!(seen.as_slice(), [PromptAnswer::Password(value)] if value == "open-sesame")
        );
    }
    assert_eq!(
        harness.state().remembered_password(Path::new(ARCHIVE)),
        Some("open-sesame")
    );
    assert_eq!(
        harness.state().remembered_password(Path::new("/tmp/b.7z")),
        None
    );
    assert!(harness.state().password_prompt.is_none());
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("extracted")
    });
    assert_eq!(*calls.lock().unwrap(), 2);
}

#[test]
fn a_wrong_password_reprompts_with_the_7zz_message_and_a_cleared_field() {
    let answers = Arc::new(Mutex::new(Vec::new()));
    let results = Arc::new(Mutex::new(VecDeque::from([
        failure("password required: 7zz prompted for a password"),
        failure("wrong password: Cannot open encrypted archive. Wrong password?"),
        success(),
    ])));
    let calls = Arc::new(Mutex::new(0));
    let mut harness = harness(fake_runner(results, calls.clone()));
    harness
        .state_mut()
        .dispatch(Command::StartOperationWithRetry(retry_spec(
            &answers, true, false,
        )));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    harness.state_mut().password_prompt.as_mut().unwrap().value = "bad".to_owned();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .password_prompt
            .as_ref()
            .is_some_and(|prompt| prompt.message.text(Locale::En).contains("Wrong password?"))
    });
    assert_eq!(harness.state().password_prompt.as_ref().unwrap().value, "");
    assert_eq!(
        harness.state().remembered_password(Path::new(ARCHIVE)),
        None
    );
    assert!(
        harness
            .root()
            .query_by_label_contains("Wrong password?")
            .is_some()
    );

    harness.state_mut().password_prompt.as_mut().unwrap().value = "right".to_owned();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("extracted")
    });
    assert_eq!(answers.lock().unwrap().len(), 2);
    assert_eq!(
        harness.state().remembered_password(Path::new(ARCHIVE)),
        Some("right")
    );
    assert_eq!(*calls.lock().unwrap(), 3);
}

#[test]
fn cancelling_the_password_prompt_never_retries_and_leaves_the_slot_free() {
    let answers = Arc::new(Mutex::new(Vec::new()));
    let results = Arc::new(Mutex::new(VecDeque::from([failure(
        "password required: 7zz prompted for a password",
    )])));
    let calls = Arc::new(Mutex::new(0));
    let mut harness = harness(fake_runner(results, calls.clone()));
    harness
        .state_mut()
        .dispatch(Command::StartOperationWithRetry(retry_spec(
            &answers, true, false,
        )));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    window(&harness, "Enter password")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert!(harness.state().password_prompt.is_none());
    assert!(harness.root().query_by_label("Enter password").is_none());
    assert!(!harness.state().is_operation_running(OperationKind::Extract));
    assert_eq!(harness.state().error().as_deref(), None);
    assert_eq!(harness.state().status().as_deref(), None);
    assert!(answers.lock().unwrap().is_empty());
    assert_eq!(*calls.lock().unwrap(), 1);
}

#[test]
fn an_empty_password_is_refused_without_dispatching_a_retry() {
    let answers = Arc::new(Mutex::new(Vec::new()));
    let results = Arc::new(Mutex::new(VecDeque::from([failure(
        "password required: 7zz prompted for a password",
    )])));
    let calls = Arc::new(Mutex::new(0));
    let mut harness = harness(fake_runner(results, calls.clone()));
    harness
        .state_mut()
        .dispatch(Command::StartOperationWithRetry(retry_spec(
            &answers, true, false,
        )));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    harness.get_by_label("OK").click();
    harness.run();
    assert!(harness.state().password_prompt.is_some());
    assert_eq!(
        harness
            .state()
            .password_prompt
            .as_ref()
            .unwrap()
            .message
            .text(Locale::En),
        "enter a password"
    );
    assert!(answers.lock().unwrap().is_empty());
    assert_eq!(*calls.lock().unwrap(), 1);
}

#[test]
fn overwrite_choices_reach_the_retry_seam_as_verified_core_modes() {
    for (button, expected) in [
        ("Yes", OverwriteMode::Overwrite),
        ("Yes to All", OverwriteMode::Overwrite),
        ("Auto Rename", OverwriteMode::RenameNew),
        ("No", OverwriteMode::Skip),
        ("No to All", OverwriteMode::Skip),
    ] {
        let answers = Arc::new(Mutex::new(Vec::new()));
        let results = Arc::new(Mutex::new(VecDeque::from([
            failure("destination file already exists: 7zz asked whether to overwrite"),
            success(),
        ])));
        let calls = Arc::new(Mutex::new(0));
        let mut harness = harness(fake_runner(results, calls.clone()));
        harness
            .state_mut()
            .dispatch(Command::StartOperationWithRetry(retry_spec(
                &answers, false, true,
            )));
        wait_until(&mut harness, |harness| {
            harness
                .root()
                .query_by_label("Confirm File Replace")
                .is_some()
        });
        if button == "Yes" {
            insta::assert_snapshot!(dialog_buttons(&harness, "Confirm File Replace").join("\n"));
            insta::assert_snapshot!(dialog_labels(&harness, "Confirm File Replace").join("\n"));
        }
        window(&harness, "Confirm File Replace")
            .get_by_label(button)
            .click();
        wait_until(&mut harness, |harness| {
            harness.state().status().as_deref() == Some("extracted")
        });
        assert_eq!(
            answers.lock().unwrap().as_slice(),
            [PromptAnswer::Overwrite(expected)],
            "button {button}"
        );
        assert_eq!(*calls.lock().unwrap(), 2);
    }
}

#[test]
fn cancelling_the_overwrite_prompt_never_retries_and_leaves_the_slot_free() {
    let answers = Arc::new(Mutex::new(Vec::new()));
    let results = Arc::new(Mutex::new(VecDeque::from([failure(
        "destination file already exists: 7zz asked whether to overwrite",
    )])));
    let calls = Arc::new(Mutex::new(0));
    let mut harness = harness(fake_runner(results, calls.clone()));
    harness
        .state_mut()
        .dispatch(Command::StartOperationWithRetry(retry_spec(
            &answers, false, true,
        )));
    wait_until(&mut harness, |harness| {
        harness
            .root()
            .query_by_label("Confirm File Replace")
            .is_some()
    });
    window(&harness, "Confirm File Replace")
        .get_by_label("Cancel")
        .click();
    harness.run();
    assert!(harness.state().overwrite_prompt.is_none());
    assert!(
        harness
            .root()
            .query_by_label("Confirm File Replace")
            .is_none()
    );
    assert!(!harness.state().is_operation_running(OperationKind::Extract));
    assert_eq!(harness.state().error().as_deref(), None);
    assert_eq!(harness.state().status().as_deref(), None);
    assert!(answers.lock().unwrap().is_empty());
    assert_eq!(*calls.lock().unwrap(), 1);
}

#[test]
fn a_password_error_without_a_retry_descriptor_stays_in_the_error_banner() {
    let results = Arc::new(Mutex::new(VecDeque::from([failure(
        "password required: 7zz prompted for a password",
    )])));
    let calls = Arc::new(Mutex::new(0));
    let mut harness = harness(fake_runner(results, calls));
    harness
        .state_mut()
        .dispatch(Command::StartOperation(OperationRequest {
            kind: OperationKind::Test,
            description: "Testing".into(),
            args: Vec::new(),
        }));
    wait_until(&mut harness, |harness| {
        harness.state().error().as_deref().is_some()
    });
    assert!(
        harness
            .state()
            .error()
            .unwrap()
            .contains("password required")
    );
    assert!(harness.root().query_by_label("Enter password").is_none());
    assert!(!harness.state().is_operation_running(OperationKind::Test));
}

#[test]
fn opening_an_encrypted_archive_uses_the_same_password_prompt() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = seen.clone();
    let lister: ArchiveLister = Arc::new(move |_, password| {
        recorded.lock().unwrap().push(password.map(str::to_owned));
        match password {
            Some("open-sesame") => Ok(vec![Entry {
                path: "file.txt".to_owned(),
                ..Entry::default()
            }]),
            _ => Err(io::Error::other(
                "password required: 7zz prompted for a password",
            )),
        }
    });
    let app =
        App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new()).with_archive_lister(lister);
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app);
    harness
        .state_mut()
        .dispatch(Command::OpenArchive(PathBuf::from(ARCHIVE), None));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("Enter password").is_some()
    });
    harness.state_mut().password_prompt.as_mut().unwrap().value = "open-sesame".to_owned();
    harness.get_by_label("OK").click();
    wait_until(&mut harness, |harness| {
        harness.state().archive_path() == Some(Path::new(ARCHIVE))
    });
    assert_eq!(
        seen.lock().unwrap().as_slice(),
        [None, Some("open-sesame".to_owned())]
    );
    assert_eq!(
        harness.state().remembered_password(Path::new(ARCHIVE)),
        Some("open-sesame")
    );
    assert!(harness.state().password_prompt.is_none());
    assert!(harness.state().visible_entries().len() > 1);
}
