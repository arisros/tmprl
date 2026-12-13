//! A workflow's own state from `DescribeWorkflowExecution`, laid out as the info card.

use crate::history::ResetOrigin;
use crate::payload::Payload;
use crate::pending::{PendingActivity, PendingState, PendingTimer, RetryPolicy};
use crate::workflow::{WorkflowRow, WorkflowStatus};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Execution {
    pub workflow_id: String,
    pub run_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PendingChild {
    pub workflow_id: String,
    pub run_id: String,
    pub workflow_type: String,
    pub initiated_id: i64,
    pub parent_close_policy: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PendingWorkflowTask {
    pub state: &'static str,
    pub scheduled_at: Option<i64>,
    pub started_at: Option<i64>,
    pub attempt: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkflowInfo {
    pub workflow_id: String,
    pub run_id: String,
    pub first_run_id: String,
    pub workflow_type: String,
    pub status: WorkflowStatus,
    pub task_queue: String,
    pub start_time: Option<i64>,
    pub execution_time: Option<i64>,
    pub close_time: Option<i64>,
    pub history_length: i64,
    pub history_size_bytes: i64,
    pub execution_timeout_ms: Option<i64>,
    pub run_timeout_ms: Option<i64>,
    pub task_timeout_ms: Option<i64>,
    pub parent: Option<Execution>,
    pub root: Option<Execution>,
    pub memo: Vec<(String, Payload)>,
    pub search_attributes: Vec<(String, Payload)>,
    pub pending_children: Vec<PendingChild>,
    pub workflow_task: Option<PendingWorkflowTask>,
    /// The run a reset of this one made, empty if it was never reset.
    pub reset_run_id: String,
    /// Set on a run a reset made.
    pub last_reset_time: Option<i64>,
}

/// How a run is tied to a reset, for the badge on the workflow bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMark {
    /// A reset made this run.
    Made,
    /// This run was reset; the server moved on to another.
    Replaced,
}

impl WorkflowInfo {
    pub fn reset_mark(&self, origin: Option<&ResetOrigin>) -> Option<ResetMark> {
        if !self.reset_run_id.is_empty() && self.reset_run_id != self.run_id {
            Some(ResetMark::Replaced)
        } else if origin.is_some() || self.last_reset_time.is_some() {
            Some(ResetMark::Made)
        } else {
            None
        }
    }

    pub fn reset_facts(
        &self,
        origin: Option<&ResetOrigin>,
        stamp: impl Fn(i64) -> String,
    ) -> Vec<(&'static str, String)> {
        let mut facts = Vec::new();
        match origin {
            Some(o) => {
                let mut from = format!("run {} at event {}", o.base_run_id, o.event_id);
                if let Some(at) = self.last_reset_time {
                    from.push_str(&format!(", {}", stamp(at)));
                }
                facts.push(("reset from", from));
                if !o.reason.is_empty() {
                    facts.push(("reason", o.reason.clone()));
                }
            }
            None => {
                if let Some(at) = self.last_reset_time {
                    facts.push(("reset", stamp(at)));
                }
            }
        }
        if !self.reset_run_id.is_empty() && self.reset_run_id != self.run_id {
            facts.push(("reset to", format!("run {}", self.reset_run_id)));
        }
        facts
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Normal,
    Retrying,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub waiting: Vec<String>,
    /// One per line of `waiting`.
    pub states: Vec<Wait>,
    pub tone: Tone,
    pub facts: Vec<(&'static str, String)>,
    pub wide: Vec<(&'static str, String)>,
    pub empty: Vec<&'static str>,
}

/// Where one thing the workflow waits on stands: what the info card colours it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Running,
    Queued,
    Retrying,
    Held,
    Timer,
    Quiet,
}

impl Wait {
    pub fn of(p: &PendingActivity) -> Wait {
        if p.is_retrying() {
            return Wait::Retrying;
        }
        match p.state {
            PendingState::Started => Wait::Running,
            PendingState::Paused | PendingState::PauseRequested | PendingState::CancelRequested => {
                Wait::Held
            }
            PendingState::Scheduled | PendingState::Unspecified => Wait::Queued,
        }
    }
}

pub const MAX_LISTED: usize = 3;
const VALUE_WIDTH: usize = 120;
/// Past this a describe reply is old enough to say so. Following reads one every 5 seconds.
const STALE_MS: i64 = 15_000;
const TIMERS_UNKNOWN: &str = "timers unknown until the whole history is loaded";

impl WorkflowInfo {
    /// `read_at_ms` is when the describe reply behind `self` and `pending` arrived. `timers` is
    /// `None` while part of the history is unread, when an open timer may have fired since.
    pub fn card(
        &self,
        now_ms: i64,
        read_at_ms: i64,
        pending: &[PendingActivity],
        timers: Option<&[PendingTimer]>,
        stamp: impl Fn(i64) -> String,
    ) -> Card {
        let (waiting, states, tone) = self.waiting_on(now_ms, read_at_ms, pending, timers);
        let mut facts = vec![("run", self.run_id.clone())];
        if !self.first_run_id.is_empty() && self.first_run_id != self.run_id {
            facts.push(("first run", self.first_run_id.clone()));
        }
        if let Some(start) = self.start_time {
            let age = match self.close_time {
                Some(_) => String::new(),
                None => format!(" ({} ago)", span(now_ms - start)),
            };
            facts.push(("started", format!("{}{age}", stamp(start))));
        }
        if let Some(at) = self
            .execution_time
            .filter(|&at| Some(at) != self.start_time)
        {
            facts.push(("first task", stamp(at)));
        }
        if let Some(close) = self.close_time {
            facts.push(("closed", stamp(close)));
        }
        let timeouts = self.timeouts();
        if !timeouts.is_empty() {
            facts.push(("timeouts", timeouts.join(" · ")));
        }
        facts.push((
            "history",
            format!(
                "{} events · {}",
                self.history_length,
                bytes(self.history_size_bytes)
            ),
        ));
        if let Some(parent) = &self.parent {
            facts.push(("parent", execution(parent)));
        }
        if let Some(root) = self
            .root
            .as_ref()
            .filter(|r| r.workflow_id != self.workflow_id || r.run_id != self.run_id)
            .filter(|r| self.parent.as_ref() != Some(*r))
        {
            facts.push(("root", execution(root)));
        }

        let mut wide = listed("memo", &self.memo);
        wide.extend(listed("search", &self.search_attributes));

        let mut empty = Vec::new();
        if self.close_time.is_none() && timers.is_none() {
            empty.push(TIMERS_UNKNOWN);
        }
        if self.parent.is_none() {
            empty.push("no parent");
        }
        if self.memo.is_empty() {
            empty.push("no memo");
        }
        if self.search_attributes.is_empty() {
            empty.push("no search attributes");
        }
        if self.close_time.is_none() && self.pending_children.is_empty() {
            empty.push("no children");
        }
        match (
            set(self.execution_timeout_ms),
            set(self.run_timeout_ms),
            set(self.task_timeout_ms),
        ) {
            (false, false, false) => empty.push("no timeouts"),
            (false, false, true) => empty.push("no execution or run timeout"),
            _ => {}
        }

        Card {
            waiting,
            states,
            tone,
            facts,
            wide,
            empty,
        }
    }

    pub fn payloads_mut(&mut self) -> impl Iterator<Item = &mut Payload> {
        self.memo
            .iter_mut()
            .chain(self.search_attributes.iter_mut())
            .map(|(_, p)| p)
    }

    pub fn payloads(&self) -> impl Iterator<Item = &Payload> {
        self.memo
            .iter()
            .chain(self.search_attributes.iter())
            .map(|(_, p)| p)
    }

    fn waiting_on(
        &self,
        now_ms: i64,
        read_at_ms: i64,
        pending: &[PendingActivity],
        timers: Option<&[PendingTimer]>,
    ) -> (Vec<String>, Vec<Wait>, Tone) {
        if self.close_time.is_some() {
            return (
                vec!["nothing, the workflow is closed".into()],
                vec![Wait::Quiet],
                Tone::Quiet,
            );
        }
        let mut items = Vec::new();
        let mut tone = Tone::Normal;
        for p in pending {
            let state = Wait::of(p);
            if state == Wait::Retrying {
                tone = Tone::Retrying;
            }
            items.push((activity(p, now_ms, read_at_ms), state));
        }
        if let Some((next, later)) = timers.and_then(<[_]>::split_first) {
            items.push((timer(next, later.len(), now_ms, read_at_ms), Wait::Timer));
        }
        if let Some(task) = &self.workflow_task {
            let state = if task.attempt > 1 {
                tone = Tone::Retrying;
                Wait::Retrying
            } else if task.started_at.is_some() {
                Wait::Running
            } else {
                Wait::Queued
            };
            items.push((format!("workflow task {}", waiting(task, now_ms)), state));
        }
        for child in &self.pending_children {
            items.push((
                format!("child {} {}", child.workflow_type, child.workflow_id),
                Wait::Running,
            ));
        }
        if items.is_empty() {
            let nothing = match timers {
                Some(_) => "nothing pending",
                None => "no activity or child pending",
            };
            return (vec![nothing.into()], vec![Wait::Quiet], Tone::Quiet);
        }
        if items.len() > MAX_LISTED {
            let more = items.len() - MAX_LISTED;
            items.truncate(MAX_LISTED);
            items.push((format!("+{more} more"), Wait::Quiet));
        }
        let (items, states) = items.into_iter().unzip();
        (items, states, tone)
    }

    fn timeouts(&self) -> Vec<String> {
        [
            ("execution", self.execution_timeout_ms),
            ("run", self.run_timeout_ms),
            ("workflow task", self.task_timeout_ms),
        ]
        .into_iter()
        .filter(|(_, ms)| set(*ms))
        .map(|(name, ms)| format!("{name} {}", span(ms.unwrap_or_default())))
        .collect()
    }
}

/// The card for a list row: what `ListWorkflowExecutions` already returned, so nothing pending.
/// How long it has run is the heading's, not a fact.
pub fn preview(row: &WorkflowRow, stamp: impl Fn(i64) -> String) -> Card {
    let mut facts = vec![
        ("type", row.workflow_type.clone()),
        ("queue", row.task_queue.clone()),
    ];
    if let Some(start) = row.start_time {
        facts.push(("started", stamp(start)));
    }
    if let Some(at) = row.execution_time.filter(|&at| Some(at) != row.start_time) {
        facts.push(("first task", stamp(at)));
    }
    if let Some(close) = row.close_time {
        facts.push(("closed", stamp(close)));
    }
    // Visibility records the length only when the run closes.
    if row.history_length > 0 {
        facts.push((
            "history",
            match row.history_size_bytes {
                0 => format!("{} events", row.history_length),
                size => format!("{} events · {}", row.history_length, bytes(size)),
            },
        ));
    }
    if let Some(parent) = &row.parent {
        facts.push(("parent", execution(parent)));
    }
    if let Some(root) = row
        .root
        .as_ref()
        .filter(|r| r.workflow_id != row.workflow_id || r.run_id != row.run_id)
        .filter(|r| row.parent.as_ref() != Some(*r))
    {
        facts.push(("root", execution(root)));
    }
    facts.push(("run", row.run_id.clone()));
    if !row.first_run_id.is_empty() && row.first_run_id != row.run_id {
        facts.push(("first run", row.first_run_id.clone()));
    }

    let mut wide = listed("search", &row.search_attributes);
    wide.extend(listed("memo", &row.memo));

    let mut empty = Vec::new();
    if row.parent.is_none() {
        empty.push("no parent");
    }
    if row.search_attributes.is_empty() {
        empty.push("no search attributes");
    }
    if row.memo.is_empty() {
        empty.push("no memo");
    }

    Card {
        waiting: Vec::new(),
        states: Vec::new(),
        tone: Tone::Quiet,
        facts,
        wide,
        empty,
    }
}

pub fn elapsed(start: Option<i64>, close: Option<i64>, now_ms: i64) -> Option<String> {
    let start = start?;
    Some(match close {
        Some(end) => format!("took {}", span(end - start)),
        None => span(now_ms - start),
    })
}

// Aged from when it was read: aged from now, a healthy activity would look silent for as long
// as nobody refreshed.
fn heartbeat(p: &PendingActivity, now_ms: i64, read_at_ms: i64) -> Option<String> {
    let timeout = p.heartbeat_timeout_ms.filter(|_| p.is_running());
    let said = match (p.heartbeat_at(), timeout) {
        (Some(at), _) => format!("heartbeat {} ago", span(read_at_ms - at)),
        (None, Some(_)) => "no heartbeat yet".to_string(),
        (None, None) => return None,
    };
    let mut notes = Vec::new();
    if let Some(ms) = timeout {
        notes.push(format!("timeout {}", interval(ms)));
    }
    notes.extend(stale(now_ms, read_at_ms));
    Some(if notes.is_empty() {
        said
    } else {
        format!("{said} ({})", notes.join(", "))
    })
}

fn stale(now_ms: i64, read_at_ms: i64) -> Option<String> {
    let age = now_ms - read_at_ms;
    (age > STALE_MS).then(|| format!("read {} ago", span(age)))
}

fn timer(next: &PendingTimer, later: usize, now_ms: i64, read_at_ms: i64) -> String {
    let mut out = format!("timer {}", next.timer_id);
    if next.fires_at > now_ms {
        out.push_str(&format!(" · fires in {}", interval(next.fires_at - now_ms)));
    } else {
        out.push_str(" · due");
        if let Some(note) = stale(now_ms, read_at_ms) {
            out.push_str(&format!(" ({note})"));
        }
    }
    out.push_str(&format!(" · set for {}", interval(next.duration_ms)));
    if later > 0 {
        out.push_str(&format!(" · {later} more after it"));
    }
    out
}

fn backoff(r: &RetryPolicy) -> String {
    let mut out = format!("backoff {}", interval(r.initial_ms));
    if r.coefficient_percent > 100 {
        out.push_str(&format!(" ×{}", r.coefficient_percent as f64 / 100.0));
        if let Some(max) = r.maximum_ms {
            out.push_str(&format!(", max {}", interval(max)));
        }
    }
    out
}

fn interval(ms: i64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        span(ms)
    }
}

fn activity(p: &PendingActivity, now_ms: i64, read_at_ms: i64) -> String {
    let mut out = format!("activity {}", p.activity_type);
    match p.status(now_ms) {
        Some(status) => out.push_str(&format!(" · {status}")),
        None => {
            if let Some(at) = p.last_started_at {
                out.push_str(&format!(" · started {} ago", span(now_ms - at)));
            }
        }
    }
    if let Some(heartbeat) = heartbeat(p, now_ms, read_at_ms) {
        out.push_str(&format!(" · {heartbeat}"));
    }
    out.push_str(&format!(" · attempt {}", p.attempts_label()));
    if let Some(retry) = p.retry.as_ref().filter(|_| p.is_retrying()) {
        out.push_str(&format!(" · {}", backoff(retry)));
    }
    if let Some(f) = &p.last_failure {
        out.push_str(&format!(" · last: {}", f.message));
    }
    out
}

fn listed(label: &'static str, values: &[(String, Payload)]) -> Vec<(&'static str, String)> {
    let mut rows: Vec<(&'static str, String)> = values
        .iter()
        .take(MAX_LISTED)
        .enumerate()
        .map(|(i, (k, p))| {
            (
                if i == 0 { label } else { "" },
                format!("{k} {}", p.summary(VALUE_WIDTH)),
            )
        })
        .collect();
    if values.len() > MAX_LISTED {
        rows.push(("", format!("+{} more", values.len() - MAX_LISTED)));
    }
    rows
}

fn set(ms: Option<i64>) -> bool {
    ms.is_some_and(|ms| ms > 0)
}

fn waiting(task: &PendingWorkflowTask, now_ms: i64) -> String {
    let mut what = task.state.to_string();
    if let Some(at) = task.started_at.or(task.scheduled_at) {
        what.push_str(&format!(" {} ago", span(now_ms - at)));
    }
    if task.attempt > 1 {
        what.push_str(&format!(", attempt {}", task.attempt));
    }
    what
}

fn execution(e: &Execution) -> String {
    if e.run_id.is_empty() {
        e.workflow_id.clone()
    } else {
        format!("{} / {}", e.workflow_id, e.run_id)
    }
}

pub fn span(ms: i64) -> String {
    let secs = ms.max(0) / 1000;
    let units = [("d", 86_400), ("h", 3_600), ("m", 60), ("s", 1)];
    let mut parts = Vec::new();
    let mut rest = secs;
    for (name, size) in units {
        if rest >= size || (name == "s" && parts.is_empty()) {
            parts.push(format!("{}{name}", rest / size));
            rest %= size;
        }
        if parts.len() == 2 {
            break;
        }
    }
    parts.join(" ")
}

fn bytes(n: i64) -> String {
    match n {
        n if n < 1024 => format!("{n} B"),
        n if n < 1024 * 1024 => format!("{:.1} KiB", n as f64 / 1024.0),
        n => format!("{:.1} MiB", n as f64 / (1024.0 * 1024.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Failure;
    use crate::pending::PendingState;

    fn running() -> WorkflowInfo {
        WorkflowInfo {
            workflow_id: "order-123".into(),
            run_id: "r2".into(),
            first_run_id: "r2".into(),
            workflow_type: "OrderWorkflow".into(),
            status: WorkflowStatus::Running,
            task_queue: "orders".into(),
            start_time: Some(0),
            execution_time: Some(0),
            history_length: 124,
            history_size_bytes: 2048,
            task_timeout_ms: Some(10_000),
            ..Default::default()
        }
    }

    fn card(info: &WorkflowInfo, now: i64, pending: &[PendingActivity]) -> Card {
        info.card(now, now, pending, Some(&[]), |ms| format!("t{ms}"))
    }

    fn fact<'a>(card: &'a Card, label: &str) -> Option<&'a str> {
        card.facts
            .iter()
            .find(|(l, _)| *l == label)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn a_plain_running_workflow_has_a_short_card() {
        let c = card(&running(), 4_860_000, &[]);
        assert_eq!(c.waiting, ["nothing pending"]);
        assert_eq!(c.tone, Tone::Quiet);
        let labels: Vec<&str> = c.facts.iter().map(|(l, _)| *l).collect();
        assert_eq!(labels, ["run", "started", "timeouts", "history"]);
        assert_eq!(fact(&c, "started"), Some("t0 (1h 21m ago)"));
        assert_eq!(fact(&c, "timeouts"), Some("workflow task 10s"));
        assert!(c.wide.is_empty());
        assert_eq!(
            c.empty,
            [
                "no parent",
                "no memo",
                "no search attributes",
                "no children",
                "no execution or run timeout"
            ]
        );
    }

    #[test]
    fn the_card_does_not_repeat_what_the_bar_shows() {
        let c = card(&running(), 0, &[]);
        let all: Vec<&str> = c
            .facts
            .iter()
            .chain(&c.wide)
            .map(|(_, v)| v.as_str())
            .collect();
        assert!(!all.contains(&"order-123"), "{all:?}");
        assert!(!all.contains(&"orders"), "{all:?}");
    }

    #[test]
    fn a_pending_activity_is_named_with_its_age_and_attempt() {
        let p = PendingActivity {
            activity_type: "check_s1_pd_model".into(),
            state: PendingState::Started,
            attempt: 1,
            last_started_at: Some(56_000),
            ..Default::default()
        };
        let c = card(&running(), 60_000, &[p]);
        assert_eq!(
            c.waiting,
            ["activity check_s1_pd_model · started 4s ago · attempt 1/∞"]
        );
        assert_eq!(c.states, [Wait::Running]);
        assert_eq!(c.tone, Tone::Normal);
    }

    fn importing() -> PendingActivity {
        PendingActivity {
            activity_type: "ImportRows".into(),
            state: PendingState::Started,
            attempt: 1,
            last_started_at: Some(0),
            last_heartbeat_at: Some(120_000),
            ..Default::default()
        }
    }

    #[test]
    fn a_running_activity_says_how_long_ago_it_sent_a_heartbeat() {
        let c = card(&running(), 2_400_000, &[importing()]);
        assert_eq!(
            c.waiting,
            ["activity ImportRows · started 40m ago · heartbeat 38m ago · attempt 1/∞"]
        );
    }

    #[test]
    fn a_heartbeat_does_not_grow_old_because_nobody_refreshed() {
        let waiting = |now| {
            running()
                .card(now, 125_000, &[importing()], None, |_| String::new())
                .waiting
                .remove(0)
        };
        assert!(waiting(130_000).contains("· heartbeat 5s ago ·"));
        assert!(waiting(725_000).contains("· heartbeat 5s ago (read 10m ago) ·"));
    }

    #[test]
    fn a_heartbeat_is_shown_against_its_timeout() {
        let mut p = importing();
        p.heartbeat_timeout_ms = Some(30_000);
        let waiting = |now, p: &PendingActivity| {
            running()
                .card(now, 125_000, std::slice::from_ref(p), None, |_| {
                    String::new()
                })
                .waiting
                .remove(0)
        };
        assert!(waiting(125_000, &p).contains("· heartbeat 5s ago (timeout 30s) ·"));
        assert!(waiting(725_000, &p).contains("5s ago (timeout 30s, read 10m ago) ·"));

        p.last_heartbeat_at = None;
        assert!(waiting(125_000, &p).contains("· no heartbeat yet (timeout 30s) ·"));

        p.heartbeat_timeout_ms = None;
        assert!(!waiting(125_000, &p).contains("heartbeat"), "none expected");

        p.heartbeat_timeout_ms = Some(30_000);
        p.state = PendingState::Scheduled;
        assert!(!waiting(125_000, &p).contains("heartbeat"), "not running");
    }

    fn approval(fires_at: i64) -> PendingTimer {
        PendingTimer {
            timer_id: "12".into(),
            fires_at,
            duration_ms: 86_400_000,
        }
    }

    #[test]
    fn a_sleeping_workflow_waits_on_its_next_timer() {
        let timers = [approval(11_520_000), approval(20_000_000)];
        let at = |now, read_at| running().card(now, read_at, &[], Some(&timers), |_| String::new());

        let c = at(0, 0);
        assert_eq!(
            c.waiting,
            ["timer 12 · fires in 3h 12m · set for 1d · 1 more after it"]
        );
        assert_eq!(c.states, [Wait::Timer]);
        assert_eq!(c.tone, Tone::Normal);

        assert!(at(11_520_000, 11_520_000).waiting[0].starts_with("timer 12 · due · set"));
        assert!(
            at(11_640_000, 11_520_000).waiting[0].starts_with("timer 12 · due (read 2m ago) ·"),
            "it has likely fired since"
        );
    }

    #[test]
    fn timers_are_not_guessed_from_part_of_a_history() {
        let mut info = running();
        let c = info.card(0, 0, &[], None, |_| String::new());
        assert_eq!(c.waiting, ["no activity or child pending"]);
        assert!(c.empty.contains(&TIMERS_UNKNOWN));

        info.close_time = Some(1);
        let c = info.card(0, 0, &[], None, |_| String::new());
        assert!(!c.empty.contains(&TIMERS_UNKNOWN), "a closed one has none");
    }

    #[test]
    fn the_backoff_is_shown_only_while_it_matters() {
        let mut p = importing();
        p.last_heartbeat_at = None;
        p.retry = Some(RetryPolicy {
            initial_ms: 500,
            coefficient_percent: 150,
            maximum_ms: Some(3_600_000),
        });
        let waiting = |p: &PendingActivity| {
            card(&running(), 0, std::slice::from_ref(p))
                .waiting
                .remove(0)
        };
        assert!(
            !waiting(&p).contains("backoff"),
            "the first attempt is fine"
        );

        p.attempt = 3;
        p.last_failure = Some(Failure::new("boom"));
        assert!(
            waiting(&p).ends_with("· attempt 3/∞ · backoff 500ms ×1.5, max 1h · last: boom"),
            "{}",
            waiting(&p)
        );

        p.retry = Some(RetryPolicy {
            initial_ms: 10_000,
            coefficient_percent: 100,
            maximum_ms: Some(1_000_000),
        });
        assert!(
            waiting(&p).contains("· backoff 10s ·"),
            "a fixed interval never reaches a maximum"
        );
    }

    #[test]
    fn each_thing_waited_on_has_its_own_state() {
        let activity = |state, attempt| PendingActivity {
            activity_type: "A".into(),
            state,
            attempt,
            ..Default::default()
        };
        let mut info = running();
        info.workflow_task = Some(PendingWorkflowTask {
            state: "scheduled",
            scheduled_at: Some(0),
            ..Default::default()
        });
        let c = card(
            &info,
            0,
            &[
                activity(PendingState::Scheduled, 1),
                activity(PendingState::Started, 3),
                activity(PendingState::Paused, 1),
            ],
        );
        assert_eq!(
            c.states,
            [Wait::Queued, Wait::Retrying, Wait::Held, Wait::Quiet]
        );
        assert_eq!(c.states.len(), c.waiting.len());
        assert_eq!(card(&running(), 0, &[]).states, [Wait::Quiet]);
    }

    #[test]
    fn a_retrying_activity_says_when_it_tries_again_and_why_it_failed() {
        let p = PendingActivity {
            activity_type: "ChargeCard".into(),
            state: PendingState::Scheduled,
            attempt: 4,
            maximum_attempts: 10,
            next_attempt_at: Some(72_000),
            last_failure: Some(Failure::new("card declined")),
            ..Default::default()
        };
        let c = card(&running(), 60_000, &[p]);
        assert_eq!(
            c.waiting,
            ["activity ChargeCard · retry in 12s · attempt 4/10 · last: card declined"]
        );
        assert_eq!(c.tone, Tone::Retrying);
    }

    #[test]
    fn more_than_three_things_waiting_are_counted_not_listed() {
        let mut info = running();
        info.workflow_task = Some(PendingWorkflowTask {
            state: "scheduled",
            scheduled_at: Some(0),
            ..Default::default()
        });
        for id in ["a", "b", "c"] {
            info.pending_children.push(PendingChild {
                workflow_id: id.into(),
                workflow_type: "Child".into(),
                ..Default::default()
            });
        }
        let c = card(&info, 240_000, &[]);
        assert_eq!(
            c.waiting,
            [
                "workflow task scheduled 4m ago",
                "child Child a",
                "child Child b",
                "+1 more"
            ]
        );
        assert!(!c.empty.contains(&"no children"));
    }

    #[test]
    fn a_closed_workflow_waits_on_nothing_whatever_the_server_still_lists() {
        let mut info = running();
        info.close_time = Some(90_000);
        info.workflow_task = Some(PendingWorkflowTask::default());
        let c = card(&info, 1_000_000, &[]);
        assert_eq!(c.waiting, ["nothing, the workflow is closed"]);
        assert_eq!(fact(&c, "closed"), Some("t90000"));
        assert_eq!(fact(&c, "started"), Some("t0"), "no age once it is closed");
        assert!(!c.empty.contains(&"no children"));
    }

    #[test]
    fn rows_that_only_sometimes_matter_appear_only_then() {
        let mut info = running();
        info.first_run_id = "r1".into();
        info.execution_time = Some(30_000);
        info.parent = Some(Execution {
            workflow_id: "payment-9".into(),
            run_id: "p1".into(),
        });
        info.root = Some(Execution {
            workflow_id: "checkout-1".into(),
            run_id: "c1".into(),
        });
        let c = card(&info, 0, &[]);
        assert_eq!(fact(&c, "first run"), Some("r1"));
        assert_eq!(fact(&c, "first task"), Some("t30000"));
        assert_eq!(fact(&c, "parent"), Some("payment-9 / p1"));
        assert_eq!(fact(&c, "root"), Some("checkout-1 / c1"));
        assert!(!c.empty.contains(&"no parent"));
    }

    #[test]
    fn a_child_whose_parent_is_the_root_names_it_once() {
        let mut info = running();
        let parent = Execution {
            workflow_id: "checkout-1".into(),
            run_id: "c1".into(),
        };
        info.parent = Some(parent.clone());
        info.root = Some(parent);
        assert_eq!(fact(&card(&info, 0, &[]), "root"), None);
    }

    #[test]
    fn every_timeout_that_is_set_shares_one_row() {
        let mut info = running();
        info.execution_timeout_ms = Some(86_400_000);
        info.run_timeout_ms = Some(7_200_000);
        let c = card(&info, 0, &[]);
        assert_eq!(
            fact(&c, "timeouts"),
            Some("execution 1d · run 2h · workflow task 10s")
        );
        assert!(!c.empty.iter().any(|e| e.contains("timeout")));
    }

    #[test]
    fn memo_and_search_attributes_get_a_row_per_key_and_cap_at_three() {
        let mut info = running();
        for k in ["a", "b", "c", "d", "e"] {
            info.memo
                .push((k.into(), Payload::new("json/plain", b"1".to_vec())));
        }
        info.search_attributes.push((
            "Tenant".into(),
            Payload::new("json/plain", b"\"acme\"".to_vec()),
        ));
        let c = card(&info, 0, &[]);
        assert_eq!(
            c.wide,
            [
                ("memo", "a 1".to_string()),
                ("", "b 1".to_string()),
                ("", "c 1".to_string()),
                ("", "+2 more".to_string()),
                ("search", "Tenant \"acme\"".to_string()),
            ]
        );
    }

    #[test]
    fn a_running_workflow_counts_up_and_a_closed_one_says_how_long_it_took() {
        assert_eq!(elapsed(Some(0), None, 6_120_000).as_deref(), Some("1h 42m"));
        assert_eq!(
            elapsed(Some(0), Some(90_000), 10_000_000).as_deref(),
            Some("took 1m 30s")
        );
        assert_eq!(elapsed(None, None, 0), None);
    }

    fn listed_row() -> WorkflowRow {
        WorkflowRow {
            workflow_id: "order-7".into(),
            run_id: "r2".into(),
            first_run_id: "r1".into(),
            workflow_type: "OrderWorkflow".into(),
            task_queue: "orders".into(),
            status: WorkflowStatus::Completed,
            start_time: Some(0),
            close_time: Some(90_000),
            history_length: 11,
            history_size_bytes: 2048,
            search_attributes: vec![(
                "Tenant".into(),
                Payload::new("json/plain", b"\"acme\"".to_vec()),
            )],
            ..Default::default()
        }
    }

    #[test]
    fn a_preview_reads_the_list_row_and_claims_nothing_it_cannot_know() {
        let card = preview(&listed_row(), |ms| format!("t{ms}"));
        assert!(
            card.waiting.is_empty(),
            "the list says nothing of pending work"
        );
        assert_eq!(
            card.facts,
            vec![
                ("type", "OrderWorkflow".to_string()),
                ("queue", "orders".to_string()),
                ("started", "t0".to_string()),
                ("closed", "t90000".to_string()),
                ("history", "11 events · 2.0 KiB".to_string()),
                ("run", "r2".to_string()),
                ("first run", "r1".to_string()),
            ]
        );
        assert_eq!(card.wide, vec![("search", "Tenant \"acme\"".to_string())]);
        assert_eq!(card.empty, vec!["no parent", "no memo"]);
    }

    #[test]
    fn an_old_server_leaves_out_the_size_and_a_running_row_the_unrecorded_length() {
        let row = WorkflowRow {
            history_size_bytes: 0,
            first_run_id: "r2".into(),
            ..listed_row()
        };
        let card = preview(&row, |_| "t".into());
        assert!(card.facts.contains(&("history", "11 events".to_string())));
        assert!(!card.facts.iter().any(|(l, _)| *l == "first run"));

        let running = WorkflowRow {
            close_time: None,
            history_length: 0,
            ..listed_row()
        };
        let card = preview(&running, |_| "t".into());
        assert!(
            !card
                .facts
                .iter()
                .any(|(l, _)| *l == "history" || *l == "closed"),
            "{:?}",
            card.facts
        );
    }

    #[test]
    fn a_run_a_reset_made_names_its_origin_and_the_reason() {
        let info = WorkflowInfo {
            last_reset_time: Some(5_000),
            ..running()
        };
        let origin = ResetOrigin {
            event_id: 4,
            base_run_id: "r1".into(),
            reason: "bad deploy".into(),
        };
        assert_eq!(info.reset_mark(Some(&origin)), Some(ResetMark::Made));
        assert_eq!(
            info.reset_facts(Some(&origin), |ms| format!("t{ms}")),
            vec![
                ("reset from", "run r1 at event 4, t5000".to_string()),
                ("reason", "bad deploy".to_string()),
            ]
        );
        assert_eq!(
            info.reset_facts(None, |ms| format!("t{ms}")),
            vec![("reset", "t5000".to_string())],
            "before the history lands, the describe reply alone"
        );
    }

    #[test]
    fn a_run_that_was_reset_points_at_the_run_that_replaced_it() {
        let info = WorkflowInfo {
            reset_run_id: "r9".into(),
            ..running()
        };
        assert_eq!(info.reset_mark(None), Some(ResetMark::Replaced));
        assert_eq!(
            info.reset_facts(None, |_| String::new()),
            vec![("reset to", "run r9".to_string())]
        );
        assert_eq!(running().reset_mark(None), None);
        assert!(running().reset_facts(None, |_| String::new()).is_empty());
    }

    #[test]
    fn a_span_keeps_its_two_largest_units() {
        assert_eq!(span(0), "0s");
        assert_eq!(span(12_000), "12s");
        assert_eq!(span(90_000), "1m 30s");
        assert_eq!(span(3_600_000), "1h");
        assert_eq!(span(93_784_000), "1d 2h");
        assert_eq!(span(-5), "0s");
    }
}
