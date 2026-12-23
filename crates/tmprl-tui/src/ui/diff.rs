//! Two runs in two columns, one row per step.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use tmprl_core::WorkflowRow;
use tmprl_core::diff::{Diff, Row, Verdict, short_run};
use tmprl_core::fields::{Compared, Ids};
use tmprl_core::history::{Category, Group};
use tmprl_core::info::{elapsed, interval};
use tmprl_core::payload::Payload;

use super::history::{outcome_glyph, outcome_style};
use super::{highlight, match_style, status_style, truncate};
use crate::app::{App, now_ms};
use crate::theme::Theme;
use crate::view::View;

pub const HEADING: u16 = 3;
const GUTTER: usize = 5;
const RULE: &str = " │ ";
const TOOK: usize = 8;
const TRIES: usize = 4;
const SCROLLBAR: usize = 1;
const MAX_NAME: usize = 40;
const MAX_FIELDS: usize = 1_000;
const MAX_VALUE: usize = 400;

fn column(width: usize) -> usize {
    width.saturating_sub(GUTTER + RULE.chars().count() + SCROLLBAR) / 2
}

pub fn render_heading(frame: &mut Frame, area: Rect, view: &View, t: &Theme) {
    let (Some(left), Some(right)) = (&view.against, &view.viewing) else {
        return;
    };
    let col = column(area.width as usize);
    let name = |w: &WorkflowRow| {
        if left.workflow_id == right.workflow_id {
            format!("{} {}", w.workflow_id, short_run(&w.run_id))
        } else {
            w.workflow_id.clone()
        }
    };
    let mut runs = vec![Span::raw(" ".repeat(GUTTER))];
    runs.extend(run(left, &name(left), view.diff_on_left, col, t));
    runs.push(Span::styled(RULE, t.faint));
    runs.extend(run(right, &name(right), !view.diff_on_left, col, t));

    let mut lines = vec![Line::from(runs)];
    if let Some(diff) = view.diff.value() {
        lines.push(tally(diff, t));
        if let Some(row) = diff.rows().get(view.cursor) {
            lines.push(why(diff, row, t));
        }
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn run<'a>(w: &WorkflowRow, name: &str, chosen: bool, width: usize, t: &Theme) -> Vec<Span<'a>> {
    let status = format!("{} {}  ", w.status.glyph(), w.status.query_name());
    let took = elapsed(w.start_time, w.close_time, now_ms()).unwrap_or_default();
    let room = width.saturating_sub(status.chars().count() + took.chars().count() + 2);
    let id = format!("{:<room$}  ", super::statusline::elide_middle(name, room));
    vec![
        Span::styled(status, status_style(w.status, t)),
        Span::styled(
            id,
            if chosen {
                t.accent.add_modifier(Modifier::BOLD)
            } else {
                t.fg
            },
        ),
        Span::styled(took, t.dim),
    ]
}

fn tally<'a>(diff: &Diff, t: &Theme) -> Line<'a> {
    let c = diff.counts();
    let mut spans = vec![Span::raw(" ".repeat(GUTTER))];
    let parts = [
        (c.changed, "changed", t.warn),
        (c.only_left, "only on the left", t.accent),
        (c.only_right, "only on the right", t.accent),
        (c.same, "the same", t.faint),
    ];
    for (n, what, style) in parts.into_iter().filter(|(n, _, _)| *n > 0) {
        if spans.len() > 1 {
            spans.push(Span::styled(" · ", t.faint));
        }
        spans.push(Span::styled(format!("{n} {what}"), style));
    }
    if diff.only_changes() {
        spans.push(Span::styled(", hidden (zd)", t.faint));
    }
    Line::from(spans)
}

fn why<'a>(diff: &Diff, row: &Row, t: &Theme) -> Line<'a> {
    let (left, right) = (diff.left_step(row), diff.right_step(row));
    let name = left.or(right).map(label).unwrap_or_default();
    let mut spans = vec![
        Span::raw(" ".repeat(GUTTER)),
        Span::styled(name, t.fg.add_modifier(Modifier::BOLD)),
    ];
    for reason in diff.reasons(row) {
        spans.push(Span::styled(format!(" · {reason}"), t.warn));
    }
    if let Some(f) = [right, left]
        .into_iter()
        .flatten()
        .find_map(|g| g.failure.as_ref())
    {
        spans.push(Span::styled(
            format!(" · {}", f.root().headline().replace('\n', " ")),
            t.err,
        ));
    }
    Line::from(spans)
}

pub fn payload_lines<'a>(view: &View, app: &App, t: &Theme) -> Vec<Line<'a>> {
    let (Some(diff), Some(left), Some(right)) = (view.diff.value(), &view.against, &view.viewing)
    else {
        return Vec::new();
    };
    let Some(row) = diff.rows().get(view.cursor) else {
        return Vec::new();
    };
    let ids = Ids {
        left: [&left.workflow_id, &left.run_id],
        right: [&right.workflow_id, &right.run_id],
    };
    let (l, r) = (diff.left_payloads(row), diff.right_payloads(row));
    let find = |side: &'_ [(String, Payload)], name: &str| side.iter().position(|(n, _)| n == name);
    let whole =
        |name: String, p: &Payload| super::detail::payload_lines(&[(name, p.clone())], app, t);
    let names = l
        .iter()
        .chain(r.iter().filter(|(n, _)| !l.iter().any(|(m, _)| m == n)))
        .map(|(n, _)| n);

    let mut lines = Vec::new();
    for name in names {
        match (
            find(l, name).map(|i| &l[i].1),
            find(r, name).map(|i| &r[i].1),
        ) {
            (Some(a), Some(b)) => match app.compared(a, b, ids) {
                Some(c) => lines.extend(compared_lines(name, &c, t)),
                None => {
                    lines.extend(whole(format!("{name} on the left"), a));
                    lines.extend(whole(format!("{name} on the right"), b));
                }
            },
            (Some(p), None) => lines.extend(whole(format!("{name}, only on the left"), p)),
            (None, Some(p)) => lines.extend(whole(format!("{name}, only on the right"), p)),
            (None, None) => {}
        }
    }
    lines
}

fn compared_lines<'a>(name: &str, c: &Compared, t: &Theme) -> Vec<Line<'a>> {
    let mut tail = Vec::new();
    if c.changes.is_empty() {
        tail.push("no difference".to_string());
    }
    if c.same > 0 {
        tail.push(format!("{} the same", c.same));
    }
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("  {name}"), t.accent.add_modifier(Modifier::BOLD)),
        Span::styled(format!("  {}", tail.join(" · ")), t.faint),
    ])];
    let field = |sign: char, path: &str, value: &str, style: Style| {
        let value = truncate(value, MAX_VALUE);
        Line::from(Span::styled(
            if path.is_empty() {
                format!("  {sign} {value}")
            } else {
                format!("  {sign} {path} = {value}")
            },
            style,
        ))
    };
    for change in c.changes.iter().take(MAX_FIELDS) {
        if let Some(value) = &change.left {
            lines.push(field('-', &change.path, value, t.err));
        }
        if let Some(value) = &change.right {
            lines.push(field('+', &change.path, value, t.ok));
        }
    }
    let hidden = c.changes.len().saturating_sub(MAX_FIELDS);
    if hidden > 0 {
        lines.push(Line::from(Span::styled(
            format!("    … {hidden} more fields differ"),
            t.faint,
        )));
    }
    if !c.expected.is_empty() {
        lines.push(Line::from(Span::styled(
            format!(
                "    ids and times, different in every run: {}",
                truncate(&c.expected.join(", "), MAX_VALUE)
            ),
            t.faint,
        )));
    }
    lines
}

pub fn label(g: &Group) -> String {
    match g.category {
        Category::Activity => g.subject.clone(),
        c => format!("{} {}", super::category_label(c), g.subject),
    }
}

pub fn render(frame: &mut Frame, area: Rect, view: &View, app: &App, t: &Theme) {
    if area.height == 0 {
        return;
    }
    let message = match view.diff.value() {
        Some(diff) if diff.rows().is_empty() => Some("neither run has a step to compare".into()),
        Some(_) => None,
        None => Some(match view.diff.error() {
            Some(e) => super::failed(e),
            None => format!("reading both histories… {} events", view.diff_read),
        }),
    };
    let diff = match (message, view.diff.value()) {
        (None, Some(diff)) => diff,
        (message, _) => {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    format!("  {}", message.unwrap_or_default()),
                    t.faint,
                )),
                area,
            );
            return;
        }
    };

    let total = diff.rows().len();
    let col = column(area.width as usize);
    let area = super::list_scrollbar(frame, area, view.cursor, total, t);
    let height = area.height as usize;
    let first = view
        .cursor
        .saturating_sub(height.saturating_sub(1) / 2)
        .min(total.saturating_sub(height));
    let lines: Vec<Line> = diff
        .rows()
        .iter()
        .enumerate()
        .skip(first)
        .take(height)
        .map(|(n, row)| step_line(diff, row, n, col, view, t))
        .map(|l| highlight(l, &app.search, match_style()))
        .collect();
    view.rows_drawn.set(Some(crate::view::RowsDrawn {
        area: tmprl_ui::Rect::new(area.x, area.y, area.width, lines.len() as u16),
        first,
    }));
    frame.render_widget(Paragraph::new(lines), area);
}

fn step_line<'a>(diff: &Diff, row: &Row, n: usize, col: usize, view: &View, t: &Theme) -> Line<'a> {
    let focused = n == view.cursor;
    let mut spans = vec![Span::styled(
        super::gutter(n, view.cursor),
        if focused { t.warn } else { t.faint },
    )];
    let selected = view.is_selected(n);
    let base = |on_side: bool| match (focused && on_side, row.verdict) {
        (true, _) => t.fg.patch(t.sel).add_modifier(Modifier::BOLD),
        (false, _) if selected => t.fg.patch(t.sel),
        (false, Verdict::Same) => t.faint,
        (false, _) => t.fg,
    };
    spans.extend(cell(
        diff.left_step(row),
        row.verdict,
        base(view.diff_on_left),
        col,
        t,
    ));
    spans.push(Span::styled(RULE, t.faint));
    spans.extend(cell(
        diff.right_step(row),
        row.verdict,
        base(!view.diff_on_left),
        col,
        t,
    ));
    Line::from(spans)
}

fn cell<'a>(
    step: Option<&Group>,
    verdict: Verdict,
    base: Style,
    width: usize,
    t: &Theme,
) -> Vec<Span<'a>> {
    let Some(g) = step else {
        return vec![Span::styled(" ".repeat(width), base)];
    };
    let same = verdict == Verdict::Same;
    let (sign, sign_style) = match verdict {
        Verdict::Same | Verdict::Whole => (' ', t.faint),
        Verdict::Changed => ('~', t.warn.add_modifier(Modifier::BOLD)),
        Verdict::OnlyLeft | Verdict::OnlyRight => ('+', t.accent.add_modifier(Modifier::BOLD)),
    };
    let tries = if g.attempts > 1 {
        format!("×{}", g.attempts)
    } else {
        String::new()
    };
    let took = match g.duration_ms() {
        Some(ms) => interval(ms),
        None if g.is_open() && g.category != Category::Marker => "…".into(),
        None => String::new(),
    };
    let free = width.saturating_sub(4 + TRIES + TOOK);
    let room = free.min(MAX_NAME);
    vec![
        Span::styled(format!("{sign} "), sign_style),
        Span::styled(
            format!("{} ", outcome_glyph(g.outcome)),
            if same {
                t.faint
            } else {
                outcome_style(g.outcome, t)
            },
        ),
        Span::styled(format!("{:<room$}", truncate(&label(g), room)), base),
        Span::styled(
            format!("{tries:>TRIES$}"),
            if same { t.faint } else { t.warn },
        ),
        Span::styled(format!("{took:>TOOK$}"), if same { t.faint } else { t.dim }),
        Span::raw(" ".repeat(free - room)),
    ]
}
