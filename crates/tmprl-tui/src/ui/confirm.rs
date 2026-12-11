//! The confirmation that stands in front of every destructive action.

use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use tmprl_core::mutation::{Confirm, Mutation, ResetFocus, ResetForm};

use crate::theme::Theme;

const LISTED: usize = 8;
const RESET_WIDTH: u16 = 80;
const LABEL: usize = 14;
const PLACEHOLDER: &str = "why, for the audit log";

pub fn render(frame: &mut Frame, confirm: &Confirm, t: &Theme) {
    if let Some(form) = &confirm.reset {
        return render_reset(frame, confirm, form, t);
    }
    let m = confirm.first();
    let accent = if m.destroys_history() {
        t.err
    } else if m.is_destructive() {
        t.warn
    } else {
        t.accent
    };

    let heading = if confirm.is_batch() {
        format!("  {} {} {}", m.verb(), confirm.len(), m.subject_plural())
    } else {
        format!("  {} {}", m.verb(), m.workflow_id())
    };
    let mut lines = vec![
        Line::from(Span::styled(heading, t.fg.add_modifier(Modifier::BOLD))),
        Line::from(Span::styled(format!("  in {}", m.namespace()), t.dim)),
    ];

    if confirm.is_batch() {
        lines.push(Line::raw(""));
        for target in confirm.mutations.iter().take(LISTED) {
            lines.push(Line::from(Span::styled(
                format!("    {}", target.workflow_id()),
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
    lines.push(Line::from(Span::styled(
        if confirm.is_batch() {
            "  the equivalent command, for the first:"
        } else {
            "  the equivalent command:"
        },
        t.faint,
    )));
    for chunk in super::wrap(&m.cli(), 66) {
        lines.push(Line::from(Span::styled(format!("    {chunk}"), t.ok)));
    }
    lines.push(Line::raw(""));

    if let Some(word) = &confirm.typed_word {
        lines.push(Line::from(vec![
            Span::styled("  ", Style::new()),
            Span::styled(
                format!("{} ", confirm.caution().unwrap_or_default()),
                t.err.add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("type `{word}`:"), t.fg),
        ]));
        lines.push(Line::from(vec![
            Span::styled("    ", Style::new()),
            Span::styled(confirm.entered.clone(), t.fg),
            Span::styled("█", accent),
        ]));
        lines.push(Line::raw(""));
    }
    lines.push(Line::from(Span::styled(
        format!("  {}", confirm.prompt()),
        t.faint,
    )));

    let height = (lines.len() as u16 + 2).min(frame.area().height);
    let area = super::centered(frame.area(), 74, height);
    if area.height < 3 || area.width < 20 {
        return;
    }

    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(
            Block::bordered()
                .borders(Borders::ALL)
                .title(Span::styled(
                    format!(" confirm, {} ", m.verb().to_lowercase()),
                    accent.add_modifier(Modifier::BOLD),
                ))
                .border_style(accent),
        ),
        area,
    );
}

fn render_reset(frame: &mut Frame, confirm: &Confirm, form: &ResetForm, t: &Theme) {
    let m = confirm.first();
    let Mutation::Reset {
        run_id, event_id, ..
    } = m
    else {
        return;
    };
    let area = super::centered(frame.area(), RESET_WIDTH, frame.area().height);
    let inner_width = area.width.saturating_sub(2) as usize;
    let field_width = inner_width.saturating_sub(LABEL + 4);
    let bold = Modifier::BOLD;
    let pad = |s: &str| format!("  {s:<LABEL$}");
    let marker = |focus: ResetFocus| {
        if form.focus == focus {
            Span::styled("▶", t.accent.add_modifier(bold))
        } else {
            Span::raw(" ")
        }
    };
    let label_style = |focus: ResetFocus| {
        if form.focus == focus {
            t.fg.add_modifier(bold)
        } else {
            t.dim
        }
    };

    let mut lines = vec![
        Line::from(vec![
            Span::raw("  "),
            Span::styled(" ↺ RESET ", t.badge(t.warn)),
            Span::styled(format!("  {}", m.workflow_id()), t.fg.add_modifier(bold)),
        ]),
        Line::from(Span::styled(
            super::truncate(
                &format!("  in {} · run {run_id}", m.namespace()),
                inner_width,
            ),
            t.dim,
        )),
        Line::raw(""),
        Line::from(vec![
            Span::styled(pad("reset point"), t.dim),
            Span::styled(format!("event {event_id}"), t.warn.add_modifier(bold)),
            Span::styled(", a completed workflow task", t.fg),
        ]),
        Line::from(Span::styled(
            format!(
                "  {:LABEL$}{}",
                "", "a new run replays up to it and runs everything after again"
            ),
            t.faint,
        )),
        Line::raw(""),
    ];

    let reason_focused = form.focus == ResetFocus::Reason;
    let box_style = if form.reason_missing {
        t.err
    } else if reason_focused {
        t.accent
    } else {
        t.faint
    };
    let mut reason = vec![
        marker(ResetFocus::Reason),
        Span::styled(
            format!(" {:<width$}", "reason", width = LABEL),
            label_style(ResetFocus::Reason),
        ),
        Span::styled("▕", box_style),
    ];
    let text_width = field_width.saturating_sub(2);
    if form.reason.is_empty() {
        let mut hint = String::from(PLACEHOLDER);
        if reason_focused {
            reason.push(Span::styled(" ", t.accent.add_modifier(Modifier::REVERSED)));
            hint = format!("{hint:<width$}", width = text_width.saturating_sub(1));
        } else {
            hint = format!("{hint:<text_width$}");
        }
        reason.push(Span::styled(hint, t.faint));
    } else if !reason_focused {
        let text = super::truncate(form.reason.as_str(), text_width);
        reason.push(Span::styled(format!("{text:<text_width$}"), t.fg));
    } else {
        let spans = super::edit_spans(
            &form.reason,
            text_width,
            t.fg,
            t.accent.add_modifier(Modifier::REVERSED),
        );
        let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
        reason.extend(spans);
        reason.push(Span::raw(" ".repeat(text_width.saturating_sub(used))));
    }
    reason.push(Span::styled("▏", box_style));
    lines.push(Line::from(reason));
    if form.reason_missing {
        lines.push(Line::from(Span::styled(
            format!(
                "  {:LABEL$}a reason is required, it goes in the audit log",
                ""
            ),
            t.err,
        )));
    }
    lines.push(Line::raw(""));

    let exclude = confirm.exclude();
    for (focus, ticked, what) in [
        (ResetFocus::ExcludeSignals, exclude.signals, "Signals"),
        (ResetFocus::ExcludeUpdates, exclude.updates, "Updates"),
    ] {
        let focused = form.focus == focus;
        lines.push(Line::from(vec![
            marker(focus),
            Span::raw(" "),
            Span::styled(
                if ticked { "[x]" } else { "[ ]" },
                if ticked {
                    t.accent.add_modifier(bold)
                } else if focused {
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

    lines.push(Line::from(Span::styled(
        "  the equivalent command:",
        t.faint,
    )));
    for chunk in super::wrap(&m.cli(), inner_width.saturating_sub(4)) {
        lines.push(Line::from(Span::styled(format!("    {chunk}"), t.ok)));
    }
    lines.push(Line::raw(""));

    let button = |focus: ResetFocus, text: &str, hot: Style| {
        if form.focus == focus {
            Span::styled(format!(" {text} "), t.badge(hot))
        } else {
            Span::styled(format!("[ {text} ]"), hot)
        }
    };
    let buttons = [
        button(ResetFocus::Reset, "Reset", t.warn),
        Span::raw("   "),
        button(ResetFocus::Cancel, "Cancel", t.dim),
    ];
    let used: usize = buttons.iter().map(|s| s.content.chars().count()).sum();
    let mut row = vec![Span::raw(" ".repeat(inner_width.saturating_sub(used + 2)))];
    row.extend(buttons);
    lines.push(Line::from(row));
    lines.push(Line::raw(""));

    let key = t.accent.add_modifier(bold);
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled("Tab", key),
        Span::styled(" next  ", t.dim),
        Span::styled("Space", key),
        Span::styled(" tick  ", t.dim),
        Span::styled("Enter", key),
        Span::styled(" reset  ", t.dim),
        Span::styled("Esc", key),
        Span::styled(" cancel", t.dim),
    ]));

    let height = (lines.len() as u16 + 2).min(frame.area().height);
    let area = super::centered(frame.area(), RESET_WIDTH, height);
    if area.height < 3 || area.width < 20 {
        return;
    }
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .borders(Borders::ALL)
                .title(Span::styled(" reset workflow ", t.warn.add_modifier(bold)))
                .border_style(t.warn),
        ),
        area,
    );
}
