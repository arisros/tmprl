//! The multi-field overlay, for inputs a single prompt line cannot carry, drawn like the mutation dialog.

use ratatui::Frame;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use tmprl_core::form::Form;

use crate::theme::Theme;

const WIDTH: u16 = 80;
const LABEL: usize = 14;

pub fn render(frame: &mut Frame, form: &Form, t: &Theme) {
    let area = super::centered(frame.area(), WIDTH, frame.area().height);
    let inner_width = area.width.saturating_sub(2) as usize;
    let text_width = inner_width.saturating_sub(LABEL + 6);
    let bold = Modifier::BOLD;

    let mut lines = vec![
        Line::from(vec![
            Span::raw("  "),
            Span::styled(
                format!(" + {} ", form.title.to_uppercase()),
                t.badge(t.accent),
            ),
        ]),
        Line::raw(""),
    ];
    for (i, field) in form.fields.iter().enumerate() {
        let focused = i == form.cursor;
        let box_style = if focused { t.accent } else { t.faint };
        let mut row = vec![
            if focused {
                Span::styled("▶", t.accent.add_modifier(bold))
            } else {
                Span::raw(" ")
            },
            Span::styled(
                format!(" {:<LABEL$}", field.label),
                if focused {
                    t.fg.add_modifier(bold)
                } else {
                    t.dim
                },
            ),
            Span::styled("▕", box_style),
        ];
        let shown = if field.value.is_empty() {
            let hint = field.hint.to_string();
            if focused {
                row.push(Span::styled(" ", t.accent.add_modifier(Modifier::REVERSED)));
                row.push(Span::styled(
                    super::truncate(&hint, text_width.saturating_sub(1)),
                    t.faint,
                ));
                hint.chars().count().min(text_width.saturating_sub(1)) + 1
            } else {
                row.push(Span::styled(super::truncate(&hint, text_width), t.faint));
                hint.chars().count().min(text_width)
            }
        } else {
            let value = super::truncate(&field.value, text_width.saturating_sub(1));
            let n = value.chars().count();
            row.push(Span::styled(value, t.fg));
            if focused {
                row.push(Span::styled(" ", t.accent.add_modifier(Modifier::REVERSED)));
                n + 1
            } else {
                n
            }
        };
        row.push(Span::raw(" ".repeat(text_width.saturating_sub(shown))));
        row.push(Span::styled("▏", box_style));
        lines.push(Line::from(row));
    }
    lines.push(Line::raw(""));

    let buttons = [
        Span::styled("[ Review ]", t.accent),
        Span::raw("   "),
        Span::styled("[ Cancel ]", t.dim),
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
        Span::styled("Enter", key),
        Span::styled(" review  ", t.dim),
        Span::styled("Esc", key),
        Span::styled(" cancel", t.dim),
    ]));

    let height = (lines.len() as u16 + 2).min(frame.area().height);
    let area = super::centered(frame.area(), WIDTH, height);
    if area.height < 3 || area.width < 20 {
        return;
    }
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .borders(Borders::ALL)
                .title(Span::styled(
                    format!(" {} ", form.title),
                    t.accent.add_modifier(bold),
                ))
                .border_style(t.accent),
        ),
        area,
    );
}
