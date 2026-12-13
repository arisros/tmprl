//! Comparing two runs: picking the other one, reading both, and opening a step of either.

use super::*;
use tmprl_core::diff::{Diff, Side};
use tmprl_core::history::Group;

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
        tokio::spawn(async move {
            let result = conn
                .list_workflows_across(
                    std::slice::from_ref(&mine.namespace),
                    &query,
                    PICKER_SEARCH_LIMIT,
                )
                .await
                .map(|(rows, _)| rows);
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
                rows.retain(|w| w.run_id != mine.run_id);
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
            Ok(diff) => {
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
