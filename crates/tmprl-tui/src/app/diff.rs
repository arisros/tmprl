//! Comparing two runs: picking the other one, reading both, and opening a step of either.

use super::find::workflow_item;
use super::*;
use tmprl_core::diff::{Diff, Side, short_run};
use tmprl_core::fields::Ids;
use tmprl_core::history::Group;

const COMPARED_CACHE: usize = 64;

impl App {
    pub(super) fn compare(&mut self) {
        let Some(mine) = self.target_workflow() else {
            self.note = Some(("put the cursor on a workflow to compare".into(), Note::Warn));
            return;
        };
        let completed_only = mine.status != tmprl_core::WorkflowStatus::Completed;
        let Some(query) = tmprl_core::query::runs_of(&mine.workflow_type, completed_only) else {
            self.note = Some((
                format!("cannot search for {} runs", mine.workflow_type),
                Note::Warn,
            ));
            return;
        };
        let Some(conn) = self.conn.clone() else {
            return;
        };
        self.note = Some((
            format!("looking for runs of {}…", mine.workflow_type),
            Note::Info,
        ));
        let tx = self.tx.clone();
        let same_id = tmprl_core::query::by_execution(&mine.workflow_id, None);
        tokio::spawn(async move {
            let scope = std::slice::from_ref(&mine.namespace);
            let runs = |query: Option<String>| {
                let conn = conn.clone();
                async move {
                    match query {
                        Some(q) => conn
                            .list_workflows_across(scope, &q, PICKER_SEARCH_LIMIT)
                            .await
                            .map(|(rows, _)| rows),
                        None => Ok(Vec::new()),
                    }
                }
            };
            let result =
                tokio::try_join!(runs(same_id), runs(Some(query))).map(|(mut rows, of_type)| {
                    rows.extend(of_type);
                    rows
                });
            let _ = tx.send(Msg::Comparable {
                from: (mine.namespace, mine.run_id),
                result,
            });
        });
    }

    pub(super) fn comparable_found(
        &mut self,
        from: (String, String),
        result: Result<Vec<WorkflowRow>, Fault>,
    ) {
        let Some(mine) = self.target_workflow() else {
            return;
        };
        if (&mine.namespace, &mine.run_id) != (&from.0, &from.1) {
            return;
        }
        match result {
            Ok(mut rows) => {
                let mut seen = HashSet::from([mine.run_id.clone()]);
                rows.retain(|w| seen.insert(w.run_id.clone()));
                if rows.is_empty() {
                    self.note = Some((
                        format!("no other run of {} to compare with", mine.workflow_type),
                        Note::Warn,
                    ));
                    return;
                }
                self.note = None;
                self.keep_note = false;
                self.comparable = rows;
                self.open_picker(picker::Kind::Compare);
            }
            Err(e) => self.fail_as(format!("compare: {e}"), e, Note::Error),
        }
    }

    pub(super) fn compare_items(&self) -> Vec<picker::Item> {
        self.comparable
            .iter()
            .map(|w| self.compare_item(w))
            .collect()
    }

    pub(super) fn compare_item(&self, w: &WorkflowRow) -> picker::Item {
        let same_id = self
            .target_workflow()
            .is_some_and(|mine| mine.workflow_id == w.workflow_id);
        picker::Item {
            label: if same_id {
                format!("{}  run {}", w.workflow_id, short_run(&w.run_id))
            } else {
                w.workflow_id.clone()
            },
            note: format!(
                "{}{}  {}",
                if same_id { "same id  " } else { "" },
                w.status.query_name(),
                self.clock.stamp(w.start_time),
            ),
            keywords: w.run_id.clone(),
            target: Target::Against(w.run_id.clone()),
            ..workflow_item(w)
        }
    }

    pub fn compared(&self, left: &Payload, right: &Payload, ids: Ids) -> Option<Arc<Compared>> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (Self::payload_key(left), Self::payload_key(right), ids).hash(&mut h);
        let key = h.finish();
        if let Some(hit) = self.compared.borrow().get(&key) {
            return Some(hit.clone());
        }
        let compared = Arc::new(tmprl_core::fields::compare(left, right, ids)?);
        let mut cache = self.compared.borrow_mut();
        if cache.len() >= COMPARED_CACHE {
            cache.clear();
        }
        cache.insert(key, compared.clone());
        Some(compared)
    }

    pub(super) fn decode_compared(&mut self) {
        let Some(diff) = self.view.diff.value() else {
            return;
        };
        let Some(row) = diff.rows().get(self.view.cursor) else {
            return;
        };
        let sides = [
            (&self.view.against, diff.left_payloads(row)),
            (&self.view.viewing, diff.right_payloads(row)),
        ];
        let mut wanted = std::collections::BTreeMap::<String, Vec<Payload>>::new();
        for (run, payloads) in sides {
            if let Some(run) = run {
                wanted
                    .entry(run.namespace.clone())
                    .or_default()
                    .extend(payloads.iter().map(|(_, p)| p.clone()));
            }
        }
        for (namespace, payloads) in wanted {
            self.decode_missing(namespace, payloads);
        }
    }

    pub(super) fn jump_change(&mut self, forward: bool) {
        if self.view.screen != Screen::Diff {
            self.note = Some((
                "differences are between two runs, <leader>d compares".into(),
                Note::Warn,
            ));
            return;
        }
        let Some(diff) = self.view.diff.value() else {
            return;
        };
        let found = if forward {
            diff.next_change(self.view.cursor)
        } else {
            diff.prev_change(self.view.cursor)
        };
        match found {
            Some(row) => self.set_cursor(row),
            None => {
                let way = if forward { "below" } else { "above" };
                self.note = Some((format!("no difference {way}"), Note::Warn));
            }
        }
    }

    pub(super) fn toggle_only_changes(&mut self) {
        if self.view.screen != Screen::Diff {
            self.note = Some((
                "this hides equal steps of a comparison, <leader>d starts one".into(),
                Note::Warn,
            ));
            return;
        }
        let Some(diff) = self.view.diff.value_mut() else {
            return;
        };
        let on = !self.view.diff_only_changes;
        if on && diff.first_change().is_none() {
            self.note = Some(("the two runs took the same steps".into(), Note::Info));
            return;
        }
        self.view.diff_only_changes = on;
        self.view.anchor = None;
        self.view.cursor = diff.show_only_changes(on, self.view.cursor);
        self.note = Some((
            if on {
                "only the steps that differ".into()
            } else {
                "every step".into()
            },
            Note::Info,
        ));
    }

    pub(super) fn compare_with(&mut self, run_id: &str) {
        let other = self.comparable.iter().find(|w| w.run_id == run_id).cloned();
        let (Some(mine), Some(other)) = (self.target_workflow(), other) else {
            self.note = Some(("that workflow has gone".into(), Note::Warn));
            return;
        };
        self.mark_jump();
        if self.view.screen == Screen::Workflows {
            self.view.workflow_cursor = self.view.cursor;
        }
        self.view.anchor = None;
        self.mode = Mode::Normal;
        self.view.screen = Screen::Diff;
        self.view.viewing = Some(mine);
        self.view.against = Some(other);
        self.view.cursor = 0;
        self.view.diff_on_left = false;
        self.view.diff_seek = true;
        self.view.detail_scroll = 0;
        self.view.detail_focus = false;
        self.load_diff();
    }

    pub(super) fn load_diff(&mut self) {
        let (Some(mine), Some(other)) = (self.view.viewing.clone(), self.view.against.clone())
        else {
            return;
        };
        self.view.stop_following();
        self.view.generation = self.view.generation.wrapping_add(1);
        self.view.diff = Loadable::Loading;
        self.view.diff_of = (other.run_id.clone(), mine.run_id.clone());
        self.view.diff_read = 0;
        let Some(conn) = self.conn.clone() else {
            return;
        };
        let (tx, view, generation) = (
            self.tx.clone(),
            self.tabs.current().focused(),
            self.view.generation,
        );
        self.view.diff_task = Some(tokio::spawn(async move {
            let side = |row: WorkflowRow| {
                let (conn, tx) = (conn.clone(), tx.clone());
                async move {
                    let (mut events, mut token) = (Vec::new(), Vec::new());
                    loop {
                        let page = conn
                            .get_history(
                                &row.namespace,
                                &row.workflow_id,
                                &row.run_id,
                                SCAN_PAGE_SIZE,
                                token,
                            )
                            .await?;
                        let added = merge_events(&mut events, page.events);
                        let _ = tx.send(Msg::DiffRead {
                            view,
                            generation,
                            events: added,
                        });
                        token = page.next_page_token;
                        if token.is_empty() {
                            return Ok::<_, Fault>(Side::new(&events));
                        }
                    }
                }
            };
            let result = match tokio::try_join!(side(other), side(mine)) {
                Ok((left, right)) => {
                    tokio::task::spawn_blocking(move || Box::new(Diff::new(left, right)))
                        .await
                        .map_err(|e| Fault::from(format!("comparing: {e}")))
                }
                Err(e) => Err(e),
            };
            let _ = tx.send(Msg::Diffed {
                view,
                generation,
                result,
            });
        }));
    }

    pub(super) fn diff_read(&mut self, view: ViewId, generation: u64, events: usize) {
        if let Some(v) = self.pane_mut(view).filter(|v| v.generation == generation) {
            v.diff_read += events;
        }
    }

    pub(super) fn diffed(
        &mut self,
        view: ViewId,
        generation: u64,
        result: Result<Box<Diff>, Fault>,
    ) {
        let Some(v) = self.pane_mut(view).filter(|v| v.generation == generation) else {
            return;
        };
        match result {
            Ok(mut diff) => {
                v.diff_only_changes &= diff.first_change().is_some();
                diff.show_only_changes(v.diff_only_changes, 0);
                let first = diff.first_change();
                let last = diff.rows().len().saturating_sub(1);
                let seek = std::mem::take(&mut v.diff_seek);
                if seek {
                    v.cursor = first.unwrap_or(0);
                }
                v.cursor = v.cursor.min(last);
                v.diff = Loadable::loaded(*diff);
                if seek && first.is_none() {
                    self.note = Some(("the two runs took the same steps".into(), Note::Info));
                }
                self.apply_decoded();
                self.maybe_decode();
            }
            Err(e) => {
                v.diff = Loadable::Failed(e.clone());
                self.fail(e, Note::Error);
            }
        }
    }

    pub(super) fn return_to_diff(&mut self) {
        let wanted = |row: &Option<WorkflowRow>| row.as_ref().map(|w| w.run_id.clone());
        let held = self.view.diff.value().is_some()
            && wanted(&self.view.against).as_deref() == Some(self.view.diff_of.0.as_str())
            && wanted(&self.view.viewing).as_deref() == Some(self.view.diff_of.1.as_str());
        if held {
            self.clamp_cursor();
        } else {
            self.load_diff();
        }
    }

    pub(super) fn stop_comparing(&mut self) -> bool {
        if self.view.screen != Screen::Diff || !self.view.diff.is_loading() {
            return false;
        }
        self.jump(true);
        self.note = Some(("stopped comparing".into(), Note::Info));
        true
    }

    pub(super) fn on_diff(&self) -> bool {
        self.view.screen == Screen::Diff && !self.overlay_open()
    }

    pub(super) fn diff_run(&self) -> Option<&WorkflowRow> {
        if self.view.diff_on_left {
            self.view.against.as_ref()
        } else {
            self.view.viewing.as_ref()
        }
    }

    pub(super) fn diff_step(&self) -> Option<&Group> {
        let diff = self.view.diff.value()?;
        let row = diff.rows().get(self.view.cursor)?;
        if self.view.diff_on_left {
            diff.left_step(row)
        } else {
            diff.right_step(row)
        }
    }

    pub(super) fn open_step(&mut self) {
        if self.view.diff.value().is_none() {
            return;
        }
        let event = self.diff_step().and_then(Group::first_event);
        let (Some(event), Some(run)) = (event, self.diff_run().cloned()) else {
            let (here, key) = if self.view.diff_on_left {
                ("left", "l")
            } else {
                ("right", "h")
            };
            self.note = Some((
                format!("the {here} run has no such step, {key} for the other"),
                Note::Warn,
            ));
            return;
        };
        self.open_row(run);
        self.view.seek_event = Some(event);
    }

    pub(super) fn seek_event(&mut self) {
        let Some(id) = self.view.seek_event else {
            return;
        };
        let found = self.view.history.value().and_then(|outline| {
            let group = outline
                .groups()
                .iter()
                .position(|g| g.first_event() == Some(id))?;
            outline.row_of_group(group)
        });
        if let Some(row) = found {
            self.set_cursor(row);
        } else if self.view.history_token.is_empty() {
            self.view.seek_event = None;
        } else {
            self.load_history_page(SCAN_PAGE_SIZE);
        }
    }
}
