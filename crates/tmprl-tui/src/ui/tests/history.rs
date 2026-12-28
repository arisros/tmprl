//! The history outline.

use super::*;

#[test]
fn the_history_shows_one_row_per_group_not_per_event() {
    let mut app = app_with_history();
    let out = draw(&mut app, 110, 12);

    assert!(out.contains("ChargeCard"), "activity missing:\n{out}");
    assert!(out.contains("ShipOrder"), "activity missing:\n{out}");
    assert!(out.contains("activity"), "category missing:\n{out}");
    let rows = out
        .lines()
        .filter(|l| l.contains("activity") || l.contains("workflow "))
        .count();
    assert_eq!(rows, 3, "expected one row per group:\n{out}");
}

#[test]
fn a_retried_group_shows_its_attempt_count_and_failure() {
    let mut app = app_with_history();
    let out = draw(&mut app, 110, 12);
    assert!(
        out.contains("×3"),
        "the retry count must be visible:\n{out}"
    );
    assert!(out.contains("card declined"), "failure missing:\n{out}");
}

#[test]
fn k_shows_the_whole_failure_chain_the_row_had_no_room_for() {
    use tmprl_core::history::Failure;

    let failure = Failure {
        message: "activity task failed".into(),
        cause: Some(Box::new(Failure {
            message: "card declined".into(),
            kind: Some("PaymentDeclined".into()),
            source: Some("JavaSDK".into()),
            non_retryable: true,
            stack_trace: Some("at com.example.shop.Charge.run(Charge.java:42)".into()),
            cause: Some(Box::new(Failure::new("Read timed out"))),
        })),
        ..Failure::default()
    };
    let mut app = app_with_failure(failure);

    app.run("motion.bottom", None);
    app.run("history.detail", None);
    let out = draw(&mut app, 110, 24);

    assert!(out.contains("PaymentDeclined"), "type missing:\n{out}");
    assert!(out.contains("caused by"), "the chain is the point:\n{out}");
    assert!(out.contains("Read timed out"), "root cause missing:\n{out}");
    assert!(
        out.contains("not retryable"),
        "retryability missing:\n{out}"
    );
    assert!(out.contains("JavaSDK"), "source missing:\n{out}");
    assert!(
        out.contains("Charge.java:42"),
        "stack trace missing:\n{out}"
    );
}

#[test]
fn folding_a_group_open_reveals_its_events_indented() {
    let mut app = app_with_history();
    app.run("motion.down", None);
    app.run("history.fold", None);
    let out = draw(&mut app, 110, 14);

    assert!(out.contains("EVENT"), "event rows missing:\n{out}");
    assert!(out.contains('▾'), "an open fold marker is expected:\n{out}");
}

#[test]
fn the_workflow_bar_names_the_workflow_and_counts_failures_not_the_header() {
    let mut app = app_with_history();
    let out = draw(&mut app, 110, 12);
    let mut lines = out.lines();
    let header = lines.next().unwrap();
    let bar = lines.next().unwrap();
    assert!(
        header.contains("› history"),
        "the header says where:\n{out}"
    );
    assert!(
        !header.contains("order-1001"),
        "the id belongs to the bar:\n{out}"
    );
    assert!(bar.contains("order-1001"), "workflow id missing:\n{out}");
    assert!(bar.contains("failed"), "failure tally missing:\n{out}");
    assert!(bar.contains("gi info"), "the key that opens more:\n{out}");
}

#[test]
fn a_narrow_workflow_bar_keeps_the_status_the_id_and_the_failures() {
    let mut app = app_with_history();
    let out = draw(&mut app, 44, 12);
    let bar = out.lines().nth(1).unwrap();
    assert!(bar.contains("order-1001"), "{bar}");
    assert!(bar.contains("failed"), "{bar}");
    assert!(
        !bar.contains("events"),
        "the least needed goes first:\n{bar}"
    );
}

#[test]
fn a_history_of_nothing_but_plumbing_says_so() {
    use tmprl_core::history::{Category as C, GroupRef as G, NormalizedEvent, Role as R};
    let events = vec![
        NormalizedEvent::new(1, "E", C::WorkflowTask, G::Opened(1), R::Opens),
        NormalizedEvent::new(2, "E", C::WorkflowTask, G::Opened(1), R::Closes),
    ];
    let groups = tmprl_core::history::group_events(&events);
    let mut app = app_with_history();
    app.view.history = Loadable::loaded(tmprl_core::outline::Outline::new(events, groups));

    let out = draw(&mut app, 110, 12);
    assert!(
        out.contains("nothing but workflow tasks"),
        "an empty pane would look broken:\n{out}"
    );
}

#[test]
fn activities_only_is_badged_and_says_when_there_are_none() {
    use tmprl_core::history::{Category as C, GroupRef as G, NormalizedEvent, Role as R};
    let mut app = app_with_history();
    assert!(!draw(&mut app, 110, 12).contains("ACTIVITIES"));
    app.run("history.activities", None);
    let out = draw(&mut app, 110, 12);
    assert!(out.contains("ACTIVITIES"), "badge missing:\n{out}");

    let events = vec![
        NormalizedEvent::new(1, "E", C::Workflow, G::Workflow, R::Opens),
        NormalizedEvent::new(2, "E", C::Timer, G::Opened(2), R::Opens),
    ];
    let groups = tmprl_core::history::group_events(&events);
    app.view.history = Loadable::loaded(tmprl_core::outline::Outline::new(events, groups));
    app.run("history.activities", None);
    let out = draw(&mut app, 110, 12);
    assert!(out.contains("no activities loaded"), "{out}");
}

#[test]
fn a_long_scope_never_runs_into_the_header_summary() {
    let mut app = app_with_history();
    app.view.viewing = Some(wf(
        "default",
        "a24368a8-fcaf-4c19-bc07-0334f59ee9b1-and-then-some-more",
        WorkflowStatus::Running,
        0,
    ));
    for width in [60u16, 80, 110] {
        let out = draw(&mut app, width, 10);
        let header = out.lines().next().unwrap();
        assert!(
            header.contains("  ") || header.trim().is_empty(),
            "header should keep a gap at width {width}:\n{header}"
        );
        assert!(
            !header.contains("failed") || header.contains(" failed"),
            "the summary must not be run into by the scope at width {width}:\n{header}"
        );
    }
}

#[test]
fn following_is_announced_in_the_statusline() {
    let mut app = app_with_history();
    assert!(!draw(&mut app, 110, 12).contains("FOLLOW"));

    app.view.following = true;
    let out = draw(&mut app, 110, 12);
    assert!(out.contains("FOLLOW"), "follow indicator missing:\n{out}");
    assert!(out.contains("NORMAL"), "the mode is still shown:\n{out}");
}

#[test]
fn the_history_screen_renders_at_a_cramped_size() {
    let mut app = app_with_history();
    let _ = draw(&mut app, 20, 4);
    let _ = draw(&mut app, 8, 3);
    app.run("history.expand-all", None);
    let _ = draw(&mut app, 20, 4);
}

#[test]
fn a_retry_in_progress_shows_on_its_row() {
    let mut app = app_with_retrying_activity();
    let out = draw(&mut app, 120, 8);
    assert!(out.contains("×4/10"), "live attempt missing:\n{out}");
    assert!(out.contains("retry in"), "backoff missing:\n{out}");
    assert!(
        out.contains("card declined"),
        "last failure missing:\n{out}"
    );
}

#[test]
fn a_pending_entry_for_another_activity_changes_nothing() {
    let mut app = app_with_retrying_activity();
    app.view.pending[0].activity_id = "2".into();
    let out = draw(&mut app, 120, 8);
    assert!(!out.contains("×4"), "matched the wrong activity:\n{out}");
    assert!(!out.contains("card declined"), "{out}");
}

fn resetting() -> App {
    use tmprl_core::history::Outcome;
    let mut app = app_with_history();
    let mut events = app.view.history.value().unwrap().events().to_vec();
    events[2].outcome = Outcome::Completed;
    let groups = tmprl_core::history::group_events(&events);
    app.view.history = Loadable::loaded(tmprl_core::outline::Outline::new(events, groups));
    app.run("motion.bottom", None);
    app.run("workflow.reset", None);
    app
}

#[test]
fn every_mutation_dialog_looks_like_the_reset_one() {
    for (command, badge, field, button) in [
        (
            "workflow.terminate",
            "✕ TERMINATE",
            "▶ reason",
            "[ Terminate ]",
        ),
        ("workflow.cancel", "⊘ CANCEL", "", " Cancel "),
        ("workflow.signal", "↯ SIGNAL", "▶ signal name", "[ Signal ]"),
        ("workflow.update", "⇄ UPDATE", "▶ update name", "[ Update ]"),
        (
            "workflow.delete",
            "✕ DELETE",
            "▶ type `delete`",
            "[ Delete ]",
        ),
    ] {
        let mut app = app_with_history();
        app.run(command, None);
        let out = draw(&mut app, 120, 40);
        for want in [
            badge,
            field,
            button,
            "the equivalent command:",
            "Tab next",
            "Esc cancel",
        ] {
            assert!(out.contains(want), "{command}: {want} missing:\n{out}");
        }
        assert!(
            !out.contains("Space tick"),
            "{command}: only reset has boxes"
        );
    }
}

#[test]
fn a_missing_field_turns_red_and_says_what_it_needs() {
    let mut app = app_with_history();
    app.run("workflow.signal", None);
    app.handle(crate::app::Msg::Key(Chord::plain(tmprl_core::Key::Enter)));
    let out = draw(&mut app, 120, 40);
    assert!(out.contains("the signal needs a name"), "{out}");
}

#[test]
fn the_reset_dialog_holds_the_point_the_reason_the_boxes_the_command_and_the_buttons() {
    let mut app = resetting();
    let out = draw(&mut app, 120, 40);
    for want in [
        " reset workflow ",
        "↺ RESET",
        "order-1001",
        "reset point",
        "event 3",
        "reason",
        "why, for the audit log",
        "[x] Exclude Signals that happened after the reset point",
        "[x] Exclude Updates that happened after the reset point",
        "the equivalent command:",
        "--reapply-exclude",
        "Reset",
        "Cancel",
        "Tab next",
    ] {
        assert!(out.contains(want), "{want} missing:\n{out}");
    }
    assert!(out.contains("▶ reason"), "the reason has the focus:\n{out}");
}

#[test]
fn the_focused_control_is_marked_and_the_reset_button_lights_up_in_warn() {
    let mut app = resetting();
    for ch in "bad deploy".chars() {
        app.handle(crate::app::Msg::Key(Chord::ch(ch)));
    }
    for _ in 0..3 {
        app.handle(crate::app::Msg::Key(Chord::plain(tmprl_core::Key::Tab)));
    }
    let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
    term.draw(|f| crate::ui::render(f, &mut app)).unwrap();
    let buf = term.backend().buffer().clone();
    let (x, y) = (0..40u16)
        .find_map(|y| {
            let row: String = (0..120u16).map(|x| buf[(x, y)].symbol()).collect();
            row.find(" Reset ")
                .filter(|_| row.contains("Cancel"))
                .map(|i| (row[..i].chars().count() as u16 + 1, y))
        })
        .expect("the buttons");
    assert_eq!(
        buf[(x, y)].bg,
        app.theme.warn.fg.unwrap(),
        "Reset is focused"
    );

    let out = draw(&mut app, 120, 40);
    assert!(out.contains("bad deploy"), "{out}");
    assert!(out.contains("--reason 'bad deploy'"), "{out}");
}

#[test]
fn enter_without_a_reason_says_it_is_required() {
    let mut app = resetting();
    app.handle(crate::app::Msg::Key(Chord::plain(tmprl_core::Key::Enter)));
    let out = draw(&mut app, 120, 40);
    assert!(out.contains("a reason is required"), "{out}");
}

#[test]
fn a_run_made_by_a_reset_wears_a_badge_and_names_its_origin() {
    let mut app = app_with_history();
    let info = tmprl_core::info::WorkflowInfo {
        workflow_id: "order-1001".into(),
        run_id: "run-1".into(),
        last_reset_time: Some(0),
        ..Default::default()
    };
    app.view.info = Loadable::loaded(info.clone());
    app.view.show_info = true;
    let out = draw(&mut app, 140, 30);
    assert!(out.contains("↺ RESET RUN"), "{out}");
    assert!(out.contains("reset "), "{out}");

    app.view.info = Loadable::loaded(tmprl_core::info::WorkflowInfo {
        reset_run_id: "run-2".into(),
        last_reset_time: None,
        ..info
    });
    let out = draw(&mut app, 140, 30);
    assert!(out.contains("↺ WAS RESET"), "{out}");
    assert!(
        out.contains("reset to") && out.contains("run run-2"),
        "{out}"
    );
}
