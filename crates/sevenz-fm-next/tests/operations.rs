use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use sevenz_fm_core::FsEntry;
use sevenz_fm_next::{
    App, Command, OperationKind, OperationOutcome, OperationRequest, OperationRunner, render,
    setup_test,
};

fn harness_with(runner: OperationRunner) -> Harness<'static, App> {
    let app = App::with_entries(PathBuf::from("/tmp"), Vec::<FsEntry>::new())
        .with_operation_runner(runner);
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_context_setup(setup_test)
        .build_ui_state(render, app)
}

fn request(kind: OperationKind) -> OperationRequest {
    OperationRequest {
        kind,
        description: format!("{kind:?}ing an archive").into(),
        args: Vec::new(),
    }
}

fn labels<'a>(nodes: impl Iterator<Item = Node<'a>>) -> Vec<String> {
    nodes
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

#[test]
fn streaming_operation_lines_render_in_the_progress_window() {
    let runner: OperationRunner = Arc::new(|_, mut control| {
        control.emit_line("first streamed line");
        control.emit_line("second streamed line");
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    });
    let mut harness = harness_with(runner);
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Test)));
    wait_until(&mut harness, |harness| {
        harness
            .root()
            .query_by_label("second streamed line")
            .is_some()
    });
    let streamed = labels(harness.root().query_all_by_label_contains("streamed line"));
    insta::assert_snapshot!(streamed.join("\n"));
    assert!(harness.root().query_by_label("Cancel").is_some());
    assert!(harness.state().is_operation_running(OperationKind::Test));
}

#[test]
fn progress_window_keeps_only_the_last_ten_streamed_lines() {
    let runner: OperationRunner = Arc::new(|_, mut control| {
        for index in 0..12 {
            control.emit_line(format!("line {index:02}"));
        }
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    });
    let mut harness = harness_with(runner);
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Extract)));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("line 11").is_some()
    });
    let streamed = labels(harness.root().query_all_by_label_contains("line "));
    assert_eq!(streamed.len(), 10);
    assert!(!streamed.iter().any(|label| label == "line 01"));
    assert!(streamed.iter().any(|label| label == "line 11"));
}

#[test]
fn a_second_operation_of_the_same_kind_is_rejected_visibly() {
    let runner: OperationRunner = Arc::new(|_, mut control| {
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    });
    let mut harness = harness_with(runner);
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Test)));
    harness.step();
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Test)));
    harness.step();
    assert_eq!(
        harness.state().error().as_deref(),
        Some("a test is already running")
    );
    let shown = labels(
        harness
            .root()
            .query_all_by_label_contains("already running"),
    );
    insta::assert_snapshot!(shown.join("\n"));
    assert!(harness.state().is_operation_running(OperationKind::Test));
    assert!(!harness.state().is_operation_running(OperationKind::Add));
}

#[test]
fn cancel_asks_for_confirmation_before_signalling_the_worker() {
    let runner: OperationRunner = Arc::new(|_, mut control| {
        control.emit_line("still running");
        control.wait_for_cancel();
        Ok(OperationOutcome::Cancelled)
    });
    let mut harness = harness_with(runner);
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Extract)));
    wait_until(&mut harness, |harness| {
        harness.root().query_by_label("still running").is_some()
    });
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(
        harness
            .root()
            .query_by_label("Are you sure you want to cancel?")
            .is_some()
    );
    assert!(harness.state().is_operation_running(OperationKind::Extract));
    harness.get_by_label("No").click();
    harness.run();
    assert!(
        harness
            .root()
            .query_by_label("Are you sure you want to cancel?")
            .is_none()
    );
    assert!(harness.state().is_operation_running(OperationKind::Extract));
    harness.get_by_label("Cancel").click();
    harness.run();
    harness.get_by_label("Yes").click();
    wait_until(&mut harness, |harness| {
        !harness.state().is_operation_running(OperationKind::Extract)
    });
    assert_eq!(harness.state().status().as_deref(), Some("cancelled"));
    assert_eq!(harness.state().error().as_deref(), None);
}

#[test]
fn a_finished_operation_sets_status_and_frees_the_slot() {
    let runner: OperationRunner = Arc::new(|_, control| {
        control.emit_line("final line");
        Ok(OperationOutcome::Completed)
    });
    let mut harness = harness_with(runner);
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Test)));
    wait_until(&mut harness, |harness| {
        harness.state().status().as_deref() == Some("tested OK")
    });
    assert_eq!(harness.state().status().as_deref(), Some("tested OK"));
    assert_eq!(harness.state().error().as_deref(), None);
    assert!(!harness.state().is_operation_running(OperationKind::Test));
    assert!(harness.root().query_by_label("tested OK").is_some());
}

#[test]
fn a_failed_operation_routes_the_error_to_the_status_bar() {
    let runner: OperationRunner = Arc::new(|_, _| Err(io::Error::other("engine failed")));
    let mut harness = harness_with(runner);
    harness
        .state_mut()
        .dispatch(Command::StartOperation(request(OperationKind::Add)));
    wait_until(&mut harness, |harness| {
        harness.state().error().as_deref().is_some()
    });
    assert_eq!(harness.state().error().as_deref(), Some("engine failed"));
    assert_eq!(harness.state().status().as_deref(), None);
    assert!(!harness.state().is_operation_running(OperationKind::Add));
    assert!(harness.root().query_by_label("engine failed").is_some());
}

#[test]
fn operation_request_debug_redacts_arguments() {
    let request = OperationRequest {
        kind: OperationKind::Add,
        description: "Adding".into(),
        args: vec!["-psecret".into()],
    };
    let debug = format!("{request:?}");
    assert!(!debug.contains("secret"));
    assert!(debug.contains("<redacted>"));
    let command = Command::StartOperation(request);
    assert!(!format!("{command:?}").contains("secret"));
}
