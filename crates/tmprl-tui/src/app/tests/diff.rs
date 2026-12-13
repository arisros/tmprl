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
    assert_eq!(app.row_count(), 2);
    assert_eq!(app.view.cursor, 0, "Charge finished on one side only");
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
    assert_eq!(app.view.cursor, 1);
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
fn a_row_is_yanked_with_both_sides() {
    let mut app = comparing();
    diffed(&mut app);
    app.run("motion.down", None);
    assert_eq!(
        app.records_selected(),
        r#"{"step":"Ship","left":{"outcome":"Failed","attempts":1,"durationMs":1000},"right":null,"differs":["only on the left"]}"#
    );
}
