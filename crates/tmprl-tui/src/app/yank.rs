//! Yanking: the field, the row as JSON, and the payloads under the cursor.

use super::*;

impl App {
    pub(super) fn field_under_cursor(&self) -> String {
        match self.view.screen {
            Screen::Profiles => self
                .profile_rows()
                .get(self.view.cursor)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            Screen::Namespaces => self
                .namespace_rows()
                .get(self.view.cursor)
                .map(|n| n.name.clone())
                .unwrap_or_default(),
            Screen::Workflows => self
                .workflow_rows()
                .get(self.view.cursor)
                .map(|w| w.workflow_id.clone())
                .unwrap_or_default(),
            Screen::History => self.history_field_under_cursor(),
            Screen::Schedules => self
                .view
                .schedule_rows()
                .get(self.view.cursor)
                .map(|s| s.schedule_id.clone())
                .unwrap_or_default(),
            Screen::Dashboard => self
                .dashboard_item()
                .map(|i| i.field().to_string())
                .unwrap_or_default(),
            Screen::Diff => self
                .diff_step()
                .map(|g| g.subject.clone())
                .unwrap_or_default(),
        }
    }

    pub(super) fn history_field_under_cursor(&self) -> String {
        let Some(outline) = self.view.history.value() else {
            return String::new();
        };
        match outline.row_at(self.view.cursor) {
            Some(Row::Group { group, .. }) => outline
                .group(group)
                .map(|g| match g.id(outline.events()) {
                    Some(id) => id.to_string(),
                    None if g.subject.is_empty() => format!("{:?}", g.category),
                    None => g.subject.clone(),
                })
                .unwrap_or_default(),
            Some(Row::Event { event, .. }) => outline
                .event(event)
                .map(|e| e.name.to_string())
                .unwrap_or_default(),
            None => String::new(),
        }
    }

    pub(super) fn records_selected(&self) -> String {
        let (lo, hi) = self
            .selection()
            .unwrap_or((self.view.cursor, self.view.cursor));
        let take = hi.saturating_sub(lo) + 1;
        let picked: Vec<String> = match self.view.screen {
            Screen::Profiles => self
                .profile_rows()
                .iter()
                .skip(lo)
                .take(take)
                .map(|p| {
                    format!(
                        r#"{{"name":{},"address":{},"namespace":{}}}"#,
                        json_string(&p.name),
                        json_string(p.address.as_deref().unwrap_or_default()),
                        json_string(p.namespace.as_deref().unwrap_or_default())
                    )
                })
                .collect(),
            Screen::Namespaces => self
                .namespace_rows()
                .iter()
                .skip(lo)
                .take(take)
                .map(|n| {
                    format!(
                        r#"{{"name":{},"state":{},"retentionDays":{}}}"#,
                        json_string(&n.name),
                        json_string(&n.state),
                        n.retention_days
                    )
                })
                .collect(),
            Screen::Workflows => self
                .workflow_rows()
                .iter()
                .skip(lo)
                .take(take)
                .map(workflow_json)
                .collect(),
            Screen::History => self.history_records(lo, take),
            Screen::Diff => self
                .view
                .diff
                .value()
                .map(|d| diff_records(d, lo, take))
                .unwrap_or_default(),
            Screen::Schedules => self
                .view
                .schedule_rows()
                .iter()
                .skip(lo)
                .take(take)
                .map(schedule_json)
                .collect(),
            Screen::Dashboard => self
                .view
                .dashboard_items()
                .skip(lo)
                .take(take)
                .map(|item| match item {
                    Item::Status { status, count } => format!(
                        r#"{{"status":{},"count":{count}}}"#,
                        json_string(status.query_name())
                    ),
                    Item::Workflow(w) => workflow_json(w),
                    Item::Type { name, count, .. } => {
                        format!(
                            r#"{{"workflowType":{},"count":{count}}}"#,
                            json_string(name)
                        )
                    }
                    Item::Queue(q) => format!(
                        r#"{{"namespace":{},"taskQueue":{},"running":{}}}"#,
                        json_string(&q.namespace),
                        json_string(&q.name),
                        q.running
                    ),
                    Item::Schedule(s) => schedule_json(s),
                    Item::Retry { row, activity } => format!(
                        r#"{{"workflow":{},"activityType":{},"attempt":{},"maximumAttempts":{},"lastFailure":{}}}"#,
                        workflow_json(row),
                        json_string(&activity.activity_type),
                        activity.attempt,
                        activity.maximum_attempts,
                        json_string(
                            &activity
                                .last_failure
                                .as_ref()
                                .map(|f| f.root().headline())
                                .unwrap_or_default()
                        ),
                    ),
                    Item::Bucket {
                        from_ms,
                        to_ms,
                        count,
                    } => format!(
                        r#"{{"from":{},"to":{},"count":{count}}}"#,
                        json_string(&tmprl_core::clock::rfc3339_utc(*from_ms)),
                        json_string(&tmprl_core::clock::rfc3339_utc(*to_ms)),
                    ),
                })
                .collect(),
        };
        match picked.len() {
            0 => String::new(),
            1 => picked.into_iter().next().unwrap(),
            _ => format!("[{}]", picked.join(",")),
        }
    }

    pub(super) fn history_records(&self, lo: usize, take: usize) -> Vec<String> {
        let Some(outline) = self.view.history.value() else {
            return Vec::new();
        };
        (lo..lo.saturating_add(take))
            .map_while(|r| outline.row_at(r))
            .filter_map(|row| match row {
                Row::Group { group, .. } => outline.group(group).map(|g| {
                    format!(
                        r#"{{"group":{},"category":{},"outcome":{},"attempts":{},"events":{}}}"#,
                        json_string(&g.subject),
                        json_string(&format!("{:?}", g.category)),
                        json_string(g.outcome.label()),
                        g.attempts,
                        g.events.len()
                    )
                }),
                Row::Event { event, .. } => outline.event(event).map(|e| {
                    format!(
                        r#"{{"eventId":{},"event":{},"subject":{}}}"#,
                        e.id,
                        json_string(e.name),
                        json_string(&e.subject)
                    )
                }),
            })
            .collect()
    }

    pub(super) fn yank_execution(&mut self, pick: fn(&WorkflowRow) -> &String) {
        match self.execution_field(pick) {
            Some(value) => self.yank(value),
            None => self.note = Some(("no workflow here".into(), Note::Warn)),
        }
    }

    pub(super) fn execution_field(&self, pick: fn(&WorkflowRow) -> &String) -> Option<String> {
        let row = match self.view.screen {
            Screen::Workflows => self.workflow_rows().get(self.view.cursor),
            Screen::History => self.view.viewing.as_ref(),
            Screen::Diff => self.diff_run(),
            _ => None,
        };
        row.map(|w| pick(w).clone())
    }

    pub(super) fn yank_payload(&mut self, part: PayloadPart) {
        if self.view.screen != Screen::History {
            self.note = Some(("payloads are on a workflow history".into(), Note::Warn));
            return;
        }
        let picked: Vec<_> = self
            .payloads_under_cursor()
            .into_iter()
            .filter(|(label, _)| match part {
                PayloadPart::All => true,
                PayloadPart::Input => label == "input" || label.starts_with("input["),
                PayloadPart::Result => label == "result" || label.starts_with("result["),
            })
            .collect();

        if picked.is_empty() {
            self.note = Some((
                match part {
                    PayloadPart::All => "nothing to yank here".into(),
                    PayloadPart::Input => "no input on this row".to_string(),
                    PayloadPart::Result => "no result on this row".to_string(),
                },
                Note::Warn,
            ));
            return;
        }

        let (json, skipped) = tmprl_core::payload::payloads_as_json(&picked);
        let Some(json) = json else {
            self.note = Some((
                format!("cannot yank: {} is not decoded text", skipped.join(", ")),
                Note::Warn,
            ));
            return;
        };

        let text = if picked.len() == 1 {
            tmprl_core::payload::unwrap_single(&json).unwrap_or(json)
        } else {
            json
        };
        self.yank(text);
        if !skipped.is_empty()
            && let Some((note, _)) = self.note.as_mut()
        {
            note.push_str(&format!(" ({} skipped)", skipped.join(", ")));
        }
    }

    pub(super) fn yank(&mut self, text: String) {
        if text.is_empty() {
            self.note = Some(("nothing to yank".into(), Note::Warn));
            return;
        }
        let n = text.len();
        if n > self.yank_max {
            self.yank_to_file(&text);
            return;
        }
        match crate::clipboard::yank(&text, self.yank_max) {
            Ok(()) => {
                self.note = Some((format!("yanked {n} bytes to clipboard"), Note::Info));
                self.view.anchor = None;
                self.mode = Mode::Normal;
            }
            Err(e) => self.note = Some((format!("yank failed: {e}"), Note::Error)),
        }
    }

    fn yank_to_file(&mut self, text: &str) {
        let n = text.len();
        let max = self.yank_max;
        match write_yank_file(text) {
            Ok(path) => {
                self.note = Some((
                    format!(
                        "{n} bytes is over the yank limit ({max}), written to {}",
                        path.display()
                    ),
                    Note::Warn,
                ));
                self.view.anchor = None;
                self.mode = Mode::Normal;
            }
            Err(e) => {
                self.note = Some((
                    format!("yank failed: {n} bytes is over the limit ({max}) and {e}"),
                    Note::Error,
                ));
            }
        }
    }
}

fn diff_records(diff: &tmprl_core::diff::Diff, lo: usize, take: usize) -> Vec<String> {
    let side = |g: Option<&tmprl_core::history::Group>| match g {
        None => "null".to_string(),
        Some(g) => format!(
            r#"{{"outcome":{},"attempts":{},"durationMs":{}}}"#,
            json_string(g.outcome.label()),
            g.attempts,
            g.duration_ms().map_or("null".into(), |ms| ms.to_string()),
        ),
    };
    diff.rows()
        .iter()
        .skip(lo)
        .take(take)
        .map(|row| {
            let (left, right) = (diff.left_step(row), diff.right_step(row));
            let reasons: Vec<String> = diff.reasons(row).iter().map(|r| json_string(r)).collect();
            format!(
                r#"{{"step":{},"left":{},"right":{},"differs":[{}]}}"#,
                json_string(left.or(right).map_or("", |g| g.subject.as_str())),
                side(left),
                side(right),
                reasons.join(","),
            )
        })
        .collect()
}

pub(super) fn write_yank_file(text: &str) -> Result<std::path::PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("tmprl-{}", uuid::Uuid::new_v4()));
    super::payload::create_private_dir(&dir)
        .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let name = if text.starts_with(['{', '[']) {
        "yank.json"
    } else {
        "yank.txt"
    };
    let path = dir.join(name);
    if let Err(e) = super::payload::write_private_file(&path, text.as_bytes()) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!("could not write {}: {e}", path.display()));
    }
    Ok(path)
}

pub(super) fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn workflow_json(w: &WorkflowRow) -> String {
    format!(
        r#"{{"namespace":{},"workflowId":{},"runId":{},"type":{},"taskQueue":{},"status":{},"historyLength":{}}}"#,
        json_string(&w.namespace),
        json_string(&w.workflow_id),
        json_string(&w.run_id),
        json_string(&w.workflow_type),
        json_string(&w.task_queue),
        json_string(w.status.query_name()),
        w.history_length
    )
}

fn schedule_json(s: &ScheduleRow) -> String {
    format!(
        r#"{{"namespace":{},"scheduleId":{},"workflowType":{},"paused":{},"spec":{}}}"#,
        json_string(&s.namespace),
        json_string(&s.schedule_id),
        json_string(&s.workflow_type),
        s.paused,
        json_string(&s.spec)
    )
}
