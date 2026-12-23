//! Comparing two runs: the picker, the replies, and opening a step.

use super::*;
use tmprl_core::diff::{Diff, Side};

fn other() -> WorkflowRow {
    WorkflowRow {
        status: WorkflowStatus::Completed,
        ..wf("default", "r9", 50)
    }
}

fn offered(app: &mut App, rows: Vec<WorkflowRow>) {
    app.handle(Msg::Comparable {
        from: ("default".into(), "r1".into()),
        result: Ok(rows),
    });
}

fn comparing() -> App {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    offered(&mut app, vec![other()]);
    app.handle(Msg::Key(Chord::plain(Key::Enter)));
    app
}

fn diffed(app: &mut App) {
    let reply = Msg::Diffed {
        view: app.tabs.current().focused(),
        generation: app.view.generation,
        result: Ok(Box::new(Diff::new(
            Side::new(&history_events()),
            Side::new(&running_history()),
        ))),
    };
    app.handle(reply);
}

#[test]
fn the_picker_offers_every_run_but_this_one() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    offered(&mut app, vec![wf("default", "r1", 100), other()]);
    assert_eq!(app.picker.as_ref().unwrap().kind, picker::Kind::Compare);
    assert_eq!(picker_labels(&app), ["order-r9"]);
}

#[test]
fn with_nothing_to_compare_no_picker_opens() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    offered(&mut app, vec![wf("default", "r1", 100)]);
    assert!(app.picker.is_none());
    assert!(app.note.as_ref().unwrap().0.contains("no other run"));
}

#[test]
fn an_offer_for_a_workflow_the_cursor_left_is_dropped() {
    let mut app = app();
    loaded(
        &mut app,
        vec![wf("default", "r1", 100), wf("default", "r2", 90)],
        vec![],
    );
    app.run("motion.down", None);
    offered(&mut app, vec![other()]);
    assert!(app.picker.is_none());
}

#[test]
fn the_picked_run_is_on_the_left_and_the_cursor_on_the_first_difference() {
    let mut app = comparing();
    assert_eq!(app.view.screen, Screen::Diff);
    assert!(app.view.diff.is_loading());
    assert_eq!(app.view.against.as_ref().unwrap().run_id, "r9");
    assert_eq!(app.view.viewing.as_ref().unwrap().run_id, "r1");
    diffed(&mut app);
    assert_eq!(app.row_count(), 3, "the workflow, then its steps");
    assert_eq!(app.view.cursor, 1, "Charge finished on one side only");
}

#[test]
fn a_reply_to_an_earlier_diff_is_dropped() {
    let mut app = comparing();
    let view = app.tabs.current().focused();
    let generation = app.view.generation;
    app.run("app.refresh", None);
    app.handle(Msg::DiffRead {
        view,
        generation,
        events: 7,
    });
    assert_eq!(app.view.diff_read, 0);
    app.handle(Msg::Diffed {
        view,
        generation,
        result: Err(Fault::from("late".to_string())),
    });
    assert!(app.view.diff.is_loading());
}

#[test]
fn a_reply_reaches_the_pane_that_asked_after_focus_moved() {
    let mut app = comparing();
    let (view, generation) = (app.tabs.current().focused(), app.view.generation);
    app.run("window.split-right", None);
    assert_ne!(app.tabs.current().focused(), view);
    app.handle(Msg::DiffRead {
        view,
        generation,
        events: 7,
    });
    assert_eq!(app.parked_view(view).unwrap().diff_read, 7);
    assert_eq!(app.view.diff_read, 0);
}

#[test]
fn esc_while_reading_goes_back_where_it_came_from() {
    let mut app = comparing();
    app.run("app.cancel", None);
    assert_eq!(app.view.screen, Screen::Workflows);
    assert!(app.view.diff_task.is_none());
}

#[test]
fn enter_opens_the_step_on_the_chosen_side_and_back_keeps_the_diff() {
    let mut app = comparing();
    diffed(&mut app);
    app.run("motion.down", None);
    app.run("nav.open", None);
    assert_eq!(app.view.screen, Screen::Diff);
    assert!(app.note.as_ref().unwrap().0.contains("no such step"));

    app.run("motion.left", None);
    app.run("nav.open", None);
    assert_eq!(app.view.screen, Screen::History);
    assert_eq!(app.view.viewing.as_ref().unwrap().run_id, "r9");
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((history_events(), Vec::new())),
    });
    assert_eq!(app.field_under_cursor(), "Ship");

    app.run("nav.jump-back", None);
    assert_eq!(app.view.screen, Screen::Diff);
    assert!(app.view.diff.value().is_some(), "not read again");
    assert_eq!(app.view.cursor, 2);
}

#[test]
fn a_step_past_the_first_page_is_still_found() {
    let mut app = comparing();
    diffed(&mut app);
    app.run("motion.down", None);
    app.run("motion.left", None);
    app.run("nav.open", None);
    let (first, rest) = {
        let mut all = history_events();
        let rest = all.split_off(6);
        (all, rest)
    };
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((first, vec![1])),
    });
    assert!(app.view.loading_more, "it asks for the page with the step");
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((rest, Vec::new())),
    });
    assert_eq!(app.field_under_cursor(), "Ship");
    assert_eq!(app.view.seek_event, None);
}

#[test]
fn runs_of_the_same_id_are_told_apart_and_offered_once() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    let earlier = WorkflowRow {
        workflow_id: "order-r1".into(),
        ..wf("default", "r0", 10)
    };
    offered(&mut app, vec![earlier.clone(), other(), earlier]);
    assert_eq!(picker_labels(&app), ["order-r1  run r0", "order-r9"]);
    let notes: Vec<bool> = app
        .picker
        .as_ref()
        .unwrap()
        .rows()
        .map(|(i, _)| i.note.starts_with("same id"))
        .collect();
    assert_eq!(notes, [true, false]);
}

#[test]
fn a_run_found_by_id_can_be_compared_too() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    offered(&mut app, vec![other()]);
    type_into_picker(&mut app, "order-r77");
    assert!(app.picker_wants_server());
    app.handle(Msg::PickerFound {
        search: app.picker_search,
        result: Ok(vec![wf("default", "r1", 100), wf("default", "r77", 5)]),
    });
    assert_eq!(picker_labels(&app), ["order-r77"], "never itself");
    app.handle(Msg::Key(Chord::plain(Key::Enter)));
    assert_eq!(app.view.screen, Screen::Diff);
    assert_eq!(app.view.against.as_ref().unwrap().run_id, "r77");
}

#[test]
fn the_change_keys_walk_the_differences_and_stop_at_the_ends() {
    let mut app = comparing();
    diffed(&mut app);
    app.run("diff.next-change", None);
    assert_eq!(app.view.cursor, 2);
    app.run("diff.next-change", None);
    assert_eq!(app.view.cursor, 2);
    assert!(app.note.as_ref().unwrap().0.contains("no difference below"));
    app.run("diff.prev-change", None);
    assert_eq!(app.view.cursor, 1);
}

#[test]
fn the_diff_keys_say_so_on_another_screen() {
    let mut app = viewing_history();
    for id in ["diff.next-change", "diff.only-changes"] {
        app.run(id, None);
        assert!(app.note.as_ref().unwrap().0.contains("<leader>d"), "{id}");
    }
}

#[test]
fn hiding_equal_steps_survives_a_refresh() {
    let reply = |app: &mut App| {
        let mut left = history_events();
        left[5].outcome = tmprl_core::history::Outcome::Failed;
        let msg = Msg::Diffed {
            view: app.tabs.current().focused(),
            generation: app.view.generation,
            result: Ok(Box::new(Diff::new(
                Side::new(&left),
                Side::new(&history_events()),
            ))),
        };
        app.handle(msg);
    };
    let mut app = comparing();
    reply(&mut app);
    assert_eq!(app.row_count(), 3);
    app.run("diff.only-changes", None);
    assert_eq!(app.row_count(), 2);
    app.run("app.refresh", None);
    reply(&mut app);
    assert_eq!(app.row_count(), 2);
    app.run("diff.only-changes", None);
    assert_eq!(app.row_count(), 3);
}

#[test]
fn equal_runs_have_nothing_to_hide_the_rest_of() {
    let mut app = comparing();
    let msg = Msg::Diffed {
        view: app.tabs.current().focused(),
        generation: app.view.generation,
        result: Ok(Box::new(Diff::new(
            Side::new(&history_events()),
            Side::new(&history_events()),
        ))),
    };
    app.handle(msg);
    app.run("diff.only-changes", None);
    assert_eq!(app.row_count(), 3, "not an empty screen");
}

#[tokio::test]
async fn both_sides_payloads_are_decoded_under_the_cursor_and_kept() {
    let locked = |byte: u8| {
        let mut events = history_events();
        events[3].payloads.push((
            "input".into(),
            Payload::new("binary/encrypted", vec![byte; 8]),
        ));
        Side::new(&events)
    };
    let reply = |app: &mut App| {
        let msg = Msg::Diffed {
            view: app.tabs.current().focused(),
            generation: app.view.generation,
            result: Ok(Box::new(Diff::new(locked(1), locked(2)))),
        };
        app.handle(msg);
    };
    let mut app = comparing();
    app.view.show_detail = true;
    app.codec = Some(Arc::new(Codec::new("http://127.0.0.1:1", None)));
    reply(&mut app);
    assert!(app.decoding.is_empty(), "the workflow carries nothing");
    app.run("motion.down", None);
    assert_eq!(app.decoding.len(), 2, "one for each side");

    let keys: Vec<u64> = app.decoding.iter().copied().collect();
    let plain = Payload::new("json/plain", b"1".to_vec());
    app.handle(Msg::Decoded(Ok(keys
        .into_iter()
        .map(|k| (k, plain.clone()))
        .collect())));
    let decoded = |app: &App| {
        let diff = app.view.diff.value().unwrap();
        let row = diff.rows()[1];
        [diff.left_payloads(&row), diff.right_payloads(&row)].map(|p| p[0].1.clone())
    };
    assert_eq!(decoded(&app), [plain.clone(), plain.clone()]);

    app.run("app.refresh", None);
    reply(&mut app);
    assert_eq!(decoded(&app), [plain.clone(), plain]);
}

#[test]
fn a_row_is_yanked_with_both_sides() {
    let mut app = comparing();
    diffed(&mut app);
    app.run("motion.down", None);
    assert_eq!(
        app.records_selected(),
        r#"{"step":"Ship","left":{"outcome":"Failed","attempts":1,"durationMs":1000},"right":null,"differs":["only on the left"]}"#
    );
}
