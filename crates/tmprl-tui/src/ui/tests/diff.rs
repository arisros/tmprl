//! Two runs drawn in two columns.

use super::*;
use tmprl_core::diff::{Diff, Side};
use tmprl_core::history::{Category, Failure, GroupRef, NormalizedEvent, Outcome, Role};

fn step(id: i64, name: &str, outcome: Outcome, took: i64) -> Vec<NormalizedEvent> {
    let at = GroupRef::Opened(id);
    let mut close = NormalizedEvent::new(id + 1, "E", Category::Activity, at, Role::Closes)
        .with_time(Some(took))
        .with_outcome(outcome);
    if outcome == Outcome::Failed {
        close.failure = Some(Failure::new("nil pointer"));
    }
    vec![
        NormalizedEvent::new(id, "E", Category::Activity, at, Role::Opens)
            .with_subject(name)
            .with_time(Some(0)),
        close,
    ]
}

fn diffing() -> App {
    let mut app = app_with_rows();
    let good = [
        step(1, "validate", Outcome::Completed, 120),
        step(3, "duties", Outcome::Completed, 90),
        step(5, "reserve", Outcome::Completed, 4_000),
    ]
    .concat();
    let bad = [
        step(1, "validate", Outcome::Completed, 130),
        step(3, "duties", Outcome::Failed, 12),
    ]
    .concat();
    app.view.screen = Screen::Diff;
    app.view.against = Some(wf("default", "ok-1", WorkflowStatus::Completed, 0));
    app.view.viewing = Some(wf("default", "bad-1", WorkflowStatus::Failed, 0));
    app.view.diff = Loadable::loaded(Diff::new(Side::new(&good), Side::new(&bad)));
    app.view.cursor = 1;
    app
}

fn cell(app: &mut App, needle: &str, nth: usize) -> ratatui::buffer::Cell {
    let mut term = Terminal::new(TestBackend::new(120, 16)).unwrap();
    term.draw(|f| render(f, app)).unwrap();
    let buf = term.backend().buffer().clone();
    let mut seen = 0;
    for y in 4..16u16 {
        for x in 0..120u16 {
            if buf[(x, y)].symbol() == needle {
                if seen == nth {
                    return buf[(x, y)].clone();
                }
                seen += 1;
            }
        }
    }
    panic!("no {needle} number {nth}");
}

#[test]
fn both_runs_share_a_row_per_step() {
    let out = draw(&mut diffing(), 120, 16);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[1].contains("ok-1") && lines[1].contains("bad-1"));
    assert!(lines[2].contains("1 changed · 1 only on the left · 1 the same"));
    assert!(
        lines[3].contains("duties · Completed → Failed · nil pointer"),
        "{out}"
    );
    assert_eq!(lines[4].matches("validate").count(), 2, "{out}");
    assert_eq!(lines[5].matches("~").count(), 2, "{out}");
    assert_eq!(lines[6].matches("reserve").count(), 1, "{out}");
    let (left, right) = lines[6].split_once('│').unwrap();
    assert!(left.contains("+ ✓ reserve"), "{out}");
    assert_eq!(right.trim(), "", "{out}");
}

#[test]
fn the_signs_keep_clear_of_the_outcome_colours() {
    let mut app = diffing();
    let (warn, accent, ok, err) = (
        app.theme.warn.fg,
        app.theme.accent.fg,
        app.theme.ok.fg,
        app.theme.err.fg,
    );
    assert_eq!(Some(cell(&mut app, "~", 0).fg), warn);
    assert_eq!(Some(cell(&mut app, "+", 0).fg), accent);
    assert_eq!(Some(cell(&mut app, "✗", 0).fg), err);
    assert_eq!(Some(cell(&mut app, "✓", 2).fg), ok);
    let faint = app.theme.faint.fg;
    assert_eq!(
        Some(cell(&mut app, "✓", 0).fg),
        faint,
        "an equal row recedes"
    );
}

#[test]
fn a_narrow_terminal_still_shows_both_columns() {
    let out = draw(&mut diffing(), 60, 16);
    let row = out.lines().nth(5).unwrap();
    assert_eq!(row.matches("~").count(), 2, "{out}");
    assert_eq!(row.matches("duti").count(), 2, "{out}");
}

#[test]
fn two_runs_of_one_id_are_named_by_run() {
    let mut app = diffing();
    for (row, run) in [
        (&mut app.view.against, "aaaa-111111"),
        (&mut app.view.viewing, "aaaa-222222"),
    ] {
        let w = row.as_mut().unwrap();
        w.workflow_id = "order-7".into();
        w.run_id = run.into();
    }
    let out = draw(&mut app, 120, 16);
    let heading = out.lines().nth(1).unwrap();
    assert!(heading.contains("order-7 …111111"), "{out}");
    assert!(heading.contains("order-7 …222222"), "{out}");
}

#[test]
fn hidden_steps_are_still_counted() {
    let mut app = diffing();
    app.view
        .diff
        .value_mut()
        .unwrap()
        .show_only_changes(true, 1);
    app.view.cursor = 0;
    let out = draw(&mut app, 120, 16);
    assert!(out.contains("1 the same, hidden (zd)"), "{out}");
    assert!(!out.contains("validate"), "{out}");
}

#[test]
fn reading_says_how_far_it_is() {
    let mut app = diffing();
    app.view.diff = Loadable::Loading;
    app.view.diff_read = 1_500;
    let out = draw(&mut app, 100, 16);
    assert!(out.contains("reading both histories… 1500 events"), "{out}");
}
