//! The confirmation that stands in front of every mutation, and where what it still needs is filled in.

use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use tmprl_core::line::LineEdit;
use tmprl_core::mutation::{Confirm, Focus, Mutation};

use crate::theme::Theme;

const LISTED: usize = 8;
const WIDTH: u16 = 80;
const LABEL: usize = 14;

fn glyph(m: &Mutation) -> &'static str {
    match m {
        Mutation::Reset { .. } => "↺",
        Mutation::Cancel { .. } => "⊘",
        Mutation::Terminate { .. } | Mutation::Delete { .. } | Mutation::DeleteSchedule { .. } => {
            "✕"
        }
        Mutation::Signal { .. } => "↯",
        Mutation::Update { .. } => "⇄",
        Mutation::PauseSchedule { paused: true, .. } => "‖",
        Mutation::PauseSchedule { paused: false, .. } | Mutation::TriggerSchedule { .. } => "▶",
        Mutation::BackfillSchedule { .. } => "⟲",
        Mutation::CreateSchedule { .. } => "+",
    }
}

fn target(m: &Mutation) -> &str {
    m.schedule_id().unwrap_or_else(|| m.workflow_id())
}

pub fn render(frame: &mut Frame, confirm: &Confirm, t: &Theme) {
    let m = confirm.first();
    let tone = if m.destroys_history() {
        t.err
    } else if m.is_destructive() {
        t.warn
    } else {
        t.accent
    };
    let area = super::centered(frame.area(), WIDTH, frame.area().height);
    let inner_width = area.width.saturating_sub(2) as usize;
    let field_width = inner_width.saturating_sub(LABEL + 4);
    let bold = Modifier::BOLD;
    let verb = m.verb();
    let focused = |f: Focus| confirm.focus == f;
    let marker = |f: Focus| {
        if focused(f) {
            Span::styled("▶", t.accent.add_modifier(bold))
        } else {
            Span::raw(" ")
        }
    };
    let label_style = |f: Focus| {
        if focused(f) {
            t.fg.add_modifier(bold)
        } else {
            t.dim
        }
    };

    let heading = if confirm.is_batch() {
        format!("{} {}", confirm.len(), m.subject_plural())
    } else {
        target(m).to_string()
    };
    let mut lines = vec![Line::from(vec![
        Span::raw("  "),
        Span::styled(
            format!(" {} {} ", glyph(m), verb.to_uppercase()),
            t.badge(tone),
        ),
        Span::styled(
            super::truncate(&format!("  {heading}"), inner_width.saturating_sub(20)),
            t.fg.add_modifier(bold),
        ),
    ])];
    let place = if m.schedule_id().is_none() && !confirm.is_batch() {
        format!("  in {} · run {}", m.namespace(), m.run_id())
    } else {
        format!("  in {}", m.namespace())
    };
    lines.push(Line::from(Span::styled(
        super::truncate(&place, inner_width),
        t.dim,
    )));

    if confirm.is_batch() {
        lines.push(Line::raw(""));
        for each in confirm.mutations.iter().take(LISTED) {
            lines.push(Line::from(Span::styled(
                super::truncate(&format!("    {}", target(each)), inner_width),
                t.dim,
            )));
        }
        if confirm.len() > LISTED {
            lines.push(Line::from(Span::styled(
                format!("    and {} more", confirm.len() - LISTED),
                t.faint,
            )));
        }
    }
    lines.push(Line::raw(""));

    if let Mutation::Reset { event_id, .. } = m {
        lines.push(Line::from(vec![
            Span::styled(format!("  {:<LABEL$}", "reset point"), t.dim),
            Span::styled(format!("event {event_id}"), t.warn.add_modifier(bold)),
            Span::styled(", a completed workflow task", t.fg),
        ]));
        lines.push(Line::from(Span::styled(
            format!(
                "  {:LABEL$}{}",
                "", "a new run replays up to it and runs everything after again"
            ),
            t.faint,
        )));
        lines.push(Line::raw(""));
    }

    let field = |lines: &mut Vec<Line<'static>>,
                 focus: Focus,
                 label: &str,
                 edit: &LineEdit,
                 placeholder: &str,
                 problem: Option<String>| {
        let on = focused(focus);
        let wrong = problem.is_some() && confirm.missing == Some(focus);
        let box_style = if wrong {
            t.err
        } else if on {
            t.accent
        } else {
            t.faint
        };
        let mut row = vec![
            marker(focus),
            Span::styled(format!(" {label:<LABEL$}"), label_style(focus)),
            Span::styled("▕", box_style),
        ];
        let text_width = field_width.saturating_sub(2);
        if edit.is_empty() {
            if on {
                row.push(Span::styled(" ", t.accent.add_modifier(Modifier::REVERSED)));
                row.push(Span::styled(
                    format!(
                        "{placeholder:<width$}",
                        width = text_width.saturating_sub(1)
                    ),
                    t.faint,
                ));
            } else {
                row.push(Span::styled(format!("{placeholder:<text_width$}"), t.faint));
            }
        } else if !on {
            let text = super::truncate(edit.as_str(), text_width);
            row.push(Span::styled(format!("{text:<text_width$}"), t.fg));
        } else {
            let spans = super::edit_spans(
                edit,
                text_width,
                t.fg,
                t.accent.add_modifier(Modifier::REVERSED),
            );
            let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
            row.extend(spans);
            row.push(Span::raw(" ".repeat(text_width.saturating_sub(used))));
        }
        row.push(Span::styled("▏", box_style));
        lines.push(Line::from(row));
        if wrong && let Some(problem) = problem {
            lines.push(Line::from(Span::styled(
                super::truncate(&format!("  {:LABEL$}{problem}", ""), inner_width),
                t.err,
            )));
        }
        lines.push(Line::raw(""));
    };

    if let Some(reason) = &confirm.reason {
        field(
            &mut lines,
            Focus::Reason,
            "reason",
            reason,
            "why, for the audit log",
            Some("a reason is required, it goes in the audit log".into()),
        );
    }
    if let Some(name) = &confirm.name {
        let what = if matches!(m, Mutation::Update { .. }) {
            "update"
        } else {
            "signal"
        };
        field(
            &mut lines,
            Focus::Name,
            &format!("{what} name"),
            name,
            &format!("the {what} handler's name"),
            Some(format!("the {what} needs a name")),
        );
    }
    if let Some(range) = &confirm.range {
        let problem = range
            .error
            .clone()
            .filter(|_| !range.text.is_empty())
            .unwrap_or_else(|| "a time range is required".into());
        field(
            &mut lines,
            Focus::Range,
            "time range",
            &range.text,
            "-7d..now skip",
            Some(problem),
        );
    }
    if let Some(word) = &confirm.typed_word {
        if let Some(caution) = confirm.caution() {
            lines.push(Line::from(Span::styled(
                format!("  {caution}"),
                t.err.add_modifier(bold),
            )));
        }
        field(
            &mut lines,
            Focus::Word,
            &format!("type `{word}`"),
            &confirm.entered,
            "",
            Some(format!("type `{word}` exactly to go ahead")),
        );
    }

    if confirm.is_reset() {
        let exclude = confirm.exclude();
        for (focus, ticked, what) in [
            (Focus::ExcludeSignals, exclude.signals, "Signals"),
            (Focus::ExcludeUpdates, exclude.updates, "Updates"),
        ] {
            lines.push(Line::from(vec![
                marker(focus),
                Span::raw(" "),
                Span::styled(
                    if ticked { "[x]" } else { "[ ]" },
                    if ticked {
                        t.accent.add_modifier(bold)
                    } else if focused(focus) {
                        t.fg
                    } else {
                        t.dim
                    },
                ),
                Span::styled(
                    format!(" Exclude {what} that happened after the reset point"),
                    label_style(focus),
                ),
            ]));
        }
        lines.push(Line::raw(""));
    }

    lines.push(Line::from(Span::styled(
        if confirm.is_batch() {
            "  the equivalent command, for the first:"
        } else {
            "  the equivalent command:"
        },
        t.faint,
    )));
    for chunk in super::wrap(&m.cli(), inner_width.saturating_sub(4)) {
        lines.push(Line::from(Span::styled(format!("    {chunk}"), t.ok)));
    }
    lines.push(Line::raw(""));

    let button = |focus: Focus, text: &str, hot: Style| {
        if focused(focus) {
            Span::styled(format!(" {text} "), t.badge(hot))
        } else {
            Span::styled(format!("[ {text} ]"), hot)
        }
    };
    let buttons = [
        button(Focus::Go, verb, tone),
        Span::raw("   "),
        button(Focus::Cancel, "Cancel", t.dim),
    ];
    let used: usize = buttons.iter().map(|s| s.content.chars().count()).sum();
    let mut row = vec![Span::raw(" ".repeat(inner_width.saturating_sub(used + 2)))];
    row.extend(buttons);
    lines.push(Line::from(row));
    lines.push(Line::raw(""));

    let key = t.accent.add_modifier(bold);
    let mut help = vec![
        Span::raw("  "),
        Span::styled("Tab", key),
        Span::styled(" next  ", t.dim),
    ];
    if confirm.is_reset() {
        help.push(Span::styled("Space", key));
        help.push(Span::styled(" tick  ", t.dim));
    }
    help.extend([
        Span::styled("Enter", key),
        Span::styled(format!(" {}  ", verb.to_lowercase()), t.dim),
        Span::styled("Esc", key),
        Span::styled(" cancel", t.dim),
    ]);
    lines.push(Line::from(help));

    let height = (lines.len() as u16 + 2).min(frame.area().height);
    let area = super::centered(frame.area(), WIDTH, height);
    if area.height < 3 || area.width < 20 {
        return;
    }
    let title = if confirm.is_batch() {
        format!(
            " {} {} {} ",
            verb.to_lowercase(),
            confirm.len(),
            m.subject_plural()
        )
    } else {
        format!(
            " {} {} ",
            verb.to_lowercase(),
            m.subject_plural().trim_end_matches('s')
        )
    };
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .borders(Borders::ALL)
                .title(Span::styled(title, tone.add_modifier(bold)))
                .border_style(tone),
        ),
        area,
    );
}
