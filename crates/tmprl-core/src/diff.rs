//! Two histories side by side, step by step.

use crate::history::{Category, Group, GroupRef, NormalizedEvent, Outcome, group_events};
use crate::info::interval;
use crate::payload::Payload;

const MAX_TABLE: usize = 16_000_000;
const LOOKAHEAD: usize = 64;
const SWAPPED_WITHIN: usize = 10;
const SLOWER_BY_MS: i64 = 1_000;
const RUN_TAIL: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Same,
    Changed,
    OnlyLeft,
    OnlyRight,
    Whole,
}

impl Verdict {
    fn is_change(self) -> bool {
        match self {
            Verdict::Same | Verdict::Whole => false,
            Verdict::Changed | Verdict::OnlyLeft | Verdict::OnlyRight => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub same: usize,
    pub changed: usize,
    pub only_left: usize,
    pub only_right: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    groups: Vec<Group>,
    payloads: Vec<Payloads>,
    steps: usize,
}

type Payloads = Vec<(String, Payload)>;

impl Side {
    pub fn new(events: &[NormalizedEvent]) -> Self {
        let (whole, mut groups): (Vec<Group>, Vec<Group>) = group_events(events)
            .into_iter()
            .filter(|g| !g.category.is_plumbing())
            .partition(|g| g.key == GroupRef::Workflow);
        let steps = groups.len();
        groups.extend(whole);
        let payloads = groups
            .iter()
            .map(|g| {
                g.payload_ends()
                    .into_iter()
                    .filter_map(|id| events.binary_search_by_key(&id, |e| e.id).ok())
                    .flat_map(|at| events[at].payloads.iter().cloned())
                    .collect()
            })
            .collect();
        Self {
            groups,
            payloads,
            steps,
        }
    }

    fn steps(&self) -> &[Group] {
        &self.groups[..self.steps]
    }

    fn whole(&self) -> Option<usize> {
        (self.groups.len() > self.steps).then_some(self.steps)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub left: Side,
    pub right: Side,
    all: Vec<Row>,
    rows: Vec<Row>,
}

impl Diff {
    pub fn new(left: Side, right: Side) -> Self {
        let mut all = align(left.steps(), right.steps());
        if let (Some(l), Some(r)) = (left.whole(), right.whole()) {
            all.insert(
                0,
                Row {
                    left: Some(l),
                    right: Some(r),
                    verdict: Verdict::Whole,
                },
            );
        }
        Self {
            left,
            right,
            rows: all.clone(),
            all,
        }
    }

    pub fn only_changes(&self) -> bool {
        self.rows.len() < self.all.len()
    }

    pub fn show_only_changes(&mut self, on: bool, cursor: usize) -> usize {
        let at = self.rows.get(cursor).copied();
        self.rows = self
            .all
            .iter()
            .filter(|r| !on || r.verdict != Verdict::Same)
            .copied()
            .collect();
        let Some(from) = at.and_then(|row| self.all.iter().position(|r| *r == row)) else {
            return 0;
        };
        self.all[from..]
            .iter()
            .find_map(|row| self.rows.iter().position(|r| r == row))
            .unwrap_or(self.rows.len().saturating_sub(1))
    }

    fn starts_a_change(&self, at: usize) -> bool {
        match self.rows[at].verdict {
            Verdict::Same | Verdict::Whole => false,
            Verdict::Changed => true,
            one_sided => at == 0 || self.rows[at - 1].verdict != one_sided,
        }
    }

    pub fn next_change(&self, from: usize) -> Option<usize> {
        (from + 1..self.rows.len()).find(|&i| self.starts_a_change(i))
    }

    pub fn prev_change(&self, from: usize) -> Option<usize> {
        (0..from.min(self.rows.len()))
            .rev()
            .find(|&i| self.starts_a_change(i))
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn left_step(&self, row: &Row) -> Option<&Group> {
        row.left.and_then(|i| self.left.groups.get(i))
    }

    pub fn right_step(&self, row: &Row) -> Option<&Group> {
        row.right.and_then(|i| self.right.groups.get(i))
    }

    pub fn left_payloads(&self, row: &Row) -> &[(String, Payload)] {
        row.left.map_or(&[], |i| &self.left.payloads[i])
    }

    pub fn right_payloads(&self, row: &Row) -> &[(String, Payload)] {
        row.right.map_or(&[], |i| &self.right.payloads[i])
    }

    pub fn payloads_mut(&mut self) -> impl Iterator<Item = &mut Payload> {
        self.left
            .payloads
            .iter_mut()
            .chain(&mut self.right.payloads)
            .flatten()
            .map(|(_, p)| p)
    }

    pub fn first_change(&self) -> Option<usize> {
        self.rows.iter().position(|r| r.verdict.is_change())
    }

    pub fn counts(&self) -> Counts {
        let mut c = Counts::default();
        for row in &self.all {
            match row.verdict {
                Verdict::Same => c.same += 1,
                Verdict::Changed => c.changed += 1,
                Verdict::OnlyLeft => c.only_left += 1,
                Verdict::OnlyRight => c.only_right += 1,
                Verdict::Whole => {}
            }
        }
        c
    }

    pub fn reasons(&self, row: &Row) -> Vec<String> {
        match (self.left_step(row), self.right_step(row)) {
            (Some(l), Some(r)) => reasons(l, r),
            (Some(_), None) => vec!["only on the left".into()],
            (None, Some(_)) => vec!["only on the right".into()],
            (None, None) => Vec::new(),
        }
    }
}

pub fn short_run(run_id: &str) -> String {
    let skip = run_id.chars().count().saturating_sub(RUN_TAIL);
    let tail: String = run_id.chars().skip(skip).collect();
    if skip == 0 {
        tail
    } else {
        format!("…{tail}")
    }
}

fn reasons(l: &Group, r: &Group) -> Vec<String> {
    let mut out = Vec::new();
    if l.outcome != r.outcome {
        out.push(format!("{} → {}", word(l.outcome), word(r.outcome)));
    }
    if l.attempts != r.attempts {
        out.push(format!("attempts {} → {}", l.attempts, r.attempts));
    }
    if failure_kind(l) != failure_kind(r) && l.outcome == r.outcome {
        out.push(format!(
            "error {} → {}",
            failure_kind(l).unwrap_or("none"),
            failure_kind(r).unwrap_or("none")
        ));
    }
    if let (Some(a), Some(b)) = (l.duration_ms(), r.duration_ms())
        && (a - b).abs() > SLOWER_BY_MS
        && a.max(b) >= a.min(b).saturating_mul(2)
    {
        out.push(format!("took {} → {}", interval(a), interval(b)));
    }
    out
}

fn word(o: Outcome) -> &'static str {
    match o {
        Outcome::Pending => "not finished",
        _ => o.label(),
    }
}

fn failure_kind(g: &Group) -> Option<&str> {
    g.failure
        .as_ref()
        .map(|f| f.root().kind.as_deref().unwrap_or("unnamed"))
}

fn alike(l: &Group, r: &Group) -> bool {
    l.category == r.category && (l.category == Category::Timer || l.subject == r.subject)
}

fn align(left: &[Group], right: &[Group]) -> Vec<Row> {
    let head = left
        .iter()
        .zip(right)
        .take_while(|(l, r)| alike(l, r))
        .count();
    let (l, r) = (&left[head..], &right[head..]);
    let tail = l
        .iter()
        .rev()
        .zip(r.iter().rev())
        .take_while(|(l, r)| alike(l, r))
        .count();
    let (l, r) = (&l[..l.len() - tail], &r[..r.len() - tail]);

    let middle = if l.len().saturating_mul(r.len()) <= MAX_TABLE {
        longest_common(l, r)
    } else {
        nearest_match(l, r)
    };

    let mut pairs: Vec<(Option<usize>, Option<usize>)> =
        (0..head).map(|i| (Some(i), Some(i))).collect();
    pairs.extend(
        pair_swapped(middle, l, r)
            .into_iter()
            .map(|(a, b)| (a.map(|i| i + head), b.map(|i| i + head))),
    );
    let (from_l, from_r) = (left.len() - tail, right.len() - tail);
    pairs.extend((0..tail).map(|i| (Some(from_l + i), Some(from_r + i))));

    pairs
        .into_iter()
        .map(|(a, b)| Row {
            left: a,
            right: b,
            verdict: match (a, b) {
                (Some(a), Some(b)) if reasons(&left[a], &right[b]).is_empty() => Verdict::Same,
                (Some(_), Some(_)) => Verdict::Changed,
                (Some(_), None) => Verdict::OnlyLeft,
                _ => Verdict::OnlyRight,
            },
        })
        .collect()
}

type Pairs = Vec<(Option<usize>, Option<usize>)>;

fn longest_common(l: &[Group], r: &[Group]) -> Pairs {
    let width = r.len() + 1;
    let mut table = vec![0u32; (l.len() + 1) * width];
    for i in (0..l.len()).rev() {
        for j in (0..r.len()).rev() {
            table[i * width + j] = if alike(&l[i], &r[j]) {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::with_capacity(l.len().max(r.len()));
    while i < l.len() && j < r.len() {
        if alike(&l[i], &r[j]) {
            out.push((Some(i), Some(j)));
            i += 1;
            j += 1;
        } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
            out.push((Some(i), None));
            i += 1;
        } else {
            out.push((None, Some(j)));
            j += 1;
        }
    }
    out.extend((i..l.len()).map(|i| (Some(i), None)));
    out.extend((j..r.len()).map(|j| (None, Some(j))));
    out
}

fn nearest_match(l: &[Group], r: &[Group]) -> Pairs {
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::with_capacity(l.len().max(r.len()));
    while i < l.len() && j < r.len() {
        let found = (0..=LOOKAHEAD)
            .flat_map(|d| (0..=d).map(move |a| (a, d - a)))
            .find(|&(a, b)| i + a < l.len() && j + b < r.len() && alike(&l[i + a], &r[j + b]));
        let (a, b) = found.unwrap_or((1, 1));
        out.extend((i..i + a).map(|i| (Some(i), None)));
        out.extend((j..j + b).map(|j| (None, Some(j))));
        i += a;
        j += b;
        if found.is_some() {
            out.push((Some(i), Some(j)));
            i += 1;
            j += 1;
        }
    }
    out.extend((i..l.len()).map(|i| (Some(i), None)));
    out.extend((j..r.len()).map(|j| (None, Some(j))));
    out
}

fn pair_swapped(mut pairs: Pairs, l: &[Group], r: &[Group]) -> Pairs {
    for at in 0..pairs.len() {
        let near = at + 1..(at + 1 + SWAPPED_WITHIN).min(pairs.len());
        match pairs[at] {
            (Some(a), None) => {
                let twin = near
                    .into_iter()
                    .find(|&n| matches!(pairs[n], (None, Some(b)) if alike(&l[a], &r[b])));
                if let Some(n) = twin {
                    pairs[at].1 = pairs[n].1.take();
                }
            }
            (None, Some(b)) => {
                let twin = near
                    .into_iter()
                    .find(|&n| matches!(pairs[n], (Some(a), None) if alike(&l[a], &r[b])));
                if let Some(n) = twin {
                    pairs[at].0 = pairs[n].0.take();
                }
            }
            _ => {}
        }
    }
    pairs.retain(|p| *p != (None, None));
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Failure, Role};

    fn step(id: i64, name: &str, outcome: Outcome, took: i64) -> Vec<NormalizedEvent> {
        let at = GroupRef::Opened(id);
        let mut open = NormalizedEvent::new(id, "E", Category::Activity, at, Role::Opens)
            .with_subject(name)
            .with_time(Some(id * 1_000));
        open.attempt = Some(1);
        let close = NormalizedEvent::new(id + 1, "E", Category::Activity, at, Role::Closes)
            .with_time(Some(id * 1_000 + took))
            .with_outcome(outcome);
        vec![open, close]
    }

    fn run(names: &[&str]) -> Side {
        let mut events = Vec::new();
        for (n, name) in names.iter().enumerate() {
            events.extend(step(10 + n as i64 * 2, name, Outcome::Completed, 100));
        }
        Side::new(&events)
    }

    fn shown(d: &Diff) -> Vec<String> {
        d.rows()
            .iter()
            .map(|row| {
                let name = d.left_step(row).or(d.right_step(row)).unwrap();
                let sign = match row.verdict {
                    Verdict::Same => "=",
                    Verdict::Changed => "~",
                    Verdict::OnlyLeft => "<",
                    Verdict::OnlyRight => ">",
                    Verdict::Whole => "*",
                };
                format!("{sign}{}", name.subject)
            })
            .collect()
    }

    #[test]
    fn the_same_run_twice_has_no_difference() {
        let d = Diff::new(run(&["a", "b"]), run(&["a", "b"]));
        assert_eq!(shown(&d), ["=a", "=b"]);
        assert_eq!(d.first_change(), None);
    }

    #[test]
    fn the_workflow_itself_comes_first_and_is_not_a_difference() {
        let whole = |input: &str| {
            let mut open =
                NormalizedEvent::new(1, "E", Category::Workflow, GroupRef::Workflow, Role::Opens)
                    .with_subject("Order");
            open.payloads.push((
                "input".into(),
                Payload::new("json/plain", input.as_bytes().to_vec()),
            ));
            let mut events = vec![open];
            events.extend(step(10, "a", Outcome::Completed, 100));
            Side::new(&events)
        };
        let mut d = Diff::new(whole("1"), whole("2"));
        assert_eq!(shown(&d), ["*Order", "=a"]);
        assert_eq!(d.first_change(), None);
        assert_eq!(d.next_change(0), None);
        assert_eq!(d.counts().same, 1);
        let row = d.rows()[0];
        assert_eq!(d.left_payloads(&row)[0].1.data, b"1");
        assert_eq!(d.right_payloads(&row)[0].1.data, b"2");
        assert!(d.left_payloads(&d.rows()[1]).is_empty());
        d.show_only_changes(true, 0);
        assert_eq!(shown(&d), ["*Order"], "its input is still worth a look");
    }

    #[test]
    fn a_missing_step_does_not_shift_the_ones_after_it() {
        let d = Diff::new(
            run(&["start", "a", "start", "b", "start", "c"]),
            run(&["start", "a", "start", "c"]),
        );
        assert_eq!(d.counts().same, 4);
        assert_eq!(d.counts().only_left, 2);
        assert_eq!(d.counts().changed, 0);
        assert_eq!(shown(&d).last().unwrap(), "=c");
    }

    #[test]
    fn a_run_that_stopped_early_lists_the_rest_on_one_side() {
        let d = Diff::new(run(&["a", "b", "c"]), run(&["a"]));
        assert_eq!(shown(&d), ["=a", "<b", "<c"]);
        assert_eq!(d.first_change(), Some(1));
        assert_eq!(d.reasons(&d.rows()[1]), ["only on the left"]);
    }

    #[test]
    fn a_stretch_on_one_side_is_one_stop() {
        let d = Diff::new(
            run(&["a", "b", "c", "d", "e"]),
            run(&["a", "d", "x", "y", "e"]),
        );
        assert_eq!(shown(&d), ["=a", "<b", "<c", "=d", ">x", ">y", "=e"]);
        assert_eq!(d.next_change(0), Some(1));
        assert_eq!(d.next_change(1), Some(4), "not c, the same stretch");
        assert_eq!(d.next_change(4), None);
        assert_eq!(d.prev_change(6), Some(4));
        assert_eq!(d.prev_change(5), Some(4), "back to where it starts");
        assert_eq!(d.prev_change(1), None);
    }

    #[test]
    fn equal_steps_can_be_hidden_and_the_cursor_stays_near() {
        let mut d = Diff::new(run(&["a", "b", "c", "d"]), run(&["a", "c", "d"]));
        assert_eq!(d.show_only_changes(true, 0), 0, "the change after a");
        assert_eq!(shown(&d), ["<b"]);
        assert!(d.only_changes());
        assert_eq!(d.counts().same, 3, "still counted");
        assert_eq!(d.show_only_changes(false, 0), 1, "b, where it was");
        assert_eq!(d.rows().len(), 4);
        assert_eq!(d.show_only_changes(true, 3), 0, "nothing after d");
    }

    #[test]
    fn parallel_steps_in_another_order_are_the_same_steps() {
        let d = Diff::new(
            run(&["a", "x", "y", "z", "b"]),
            run(&["a", "z", "x", "y", "b"]),
        );
        assert_eq!(d.counts().same, 5, "{:?}", shown(&d));
        assert_eq!(d.rows().len(), 5);
    }

    #[test]
    fn a_step_that_ended_differently_says_how() {
        let ok = Side::new(&step(10, "pay", Outcome::Completed, 100));
        let mut events = step(10, "pay", Outcome::Failed, 9_000);
        events[1].attempt = Some(3);
        events[1].failure = Some(Failure {
            message: "order 42 declined".into(),
            kind: Some("Declined".into()),
            ..Failure::default()
        });
        let d = Diff::new(ok, Side::new(&events));
        assert_eq!(d.rows()[0].verdict, Verdict::Changed);
        assert_eq!(
            d.reasons(&d.rows()[0]),
            ["Completed → Failed", "attempts 1 → 3", "took 100ms → 9s"]
        );
    }

    #[test]
    fn only_the_kind_of_an_error_is_compared() {
        let failed = |message: &str, kind: &str| {
            let mut events = step(10, "pay", Outcome::Failed, 100);
            events[1].failure = Some(Failure {
                message: message.into(),
                kind: Some(kind.into()),
                ..Failure::default()
            });
            Side::new(&events)
        };
        let d = Diff::new(failed("order 1", "Declined"), failed("order 2", "Declined"));
        assert_eq!(d.rows()[0].verdict, Verdict::Same);
        let d = Diff::new(failed("order 1", "Declined"), failed("order 1", "Timeout"));
        assert_eq!(d.reasons(&d.rows()[0]), ["error Declined → Timeout"]);
    }

    #[test]
    fn a_small_difference_in_time_is_not_a_difference() {
        let took = |ms| Side::new(&step(10, "a", Outcome::Completed, ms));
        let verdict = |a, b| Diff::new(took(a), took(b)).rows()[0].verdict;
        assert_eq!(verdict(100, 900), Verdict::Same, "under a second apart");
        assert_eq!(verdict(10_000, 15_000), Verdict::Same, "not twice as long");
        assert_eq!(verdict(1_000, 4_000), Verdict::Changed);
        assert_eq!(verdict(4_000, 1_000), Verdict::Changed, "either way round");
    }

    #[test]
    fn timers_pair_up_whatever_their_ids() {
        let timer = |id: i64, name: &str| {
            let mut events = step(id, name, Outcome::Completed, 100);
            for e in &mut events {
                e.category = Category::Timer;
            }
            Side::new(&events)
        };
        let d = Diff::new(timer(10, "135"), timer(30, "141"));
        assert_eq!(d.rows().len(), 1);
        assert_eq!(d.rows()[0].verdict, Verdict::Same);
    }

    #[test]
    fn a_run_id_is_shortened_to_the_end_that_differs() {
        let (a, b) = (
            "01a27277-1ec7-7e92-b1dd-6594fd7cb22d",
            "01a27277-1d9f-7831-8de2-9509895e23ce",
        );
        assert_eq!(short_run(a), "…7cb22d");
        assert_eq!(short_run(b), "…5e23ce");
        assert_eq!(short_run("r1"), "r1");
    }

    #[test]
    fn workflow_tasks_are_left_out() {
        let mut events = step(10, "a", Outcome::Completed, 100);
        for e in &mut events {
            e.category = Category::WorkflowTask;
        }
        assert!(Diff::new(Side::new(&events), run(&[])).rows().is_empty());
    }

    #[test]
    fn the_fallback_for_long_histories_pairs_what_is_near() {
        let (l, r) = (run(&["a", "b", "c", "d"]), run(&["a", "x", "c", "d"]));
        let pairs = nearest_match(l.steps(), r.steps());
        assert_eq!(
            pairs,
            [
                (Some(0), Some(0)),
                (Some(1), None),
                (None, Some(1)),
                (Some(2), Some(2)),
                (Some(3), Some(3)),
            ]
        );
        let far = nearest_match(run(&["a", "b"]).steps(), run(&["x"]).steps());
        assert_eq!(far, [(Some(0), None), (None, Some(0)), (Some(1), None)]);
    }
}
