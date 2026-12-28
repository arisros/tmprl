//! The history screen: folds, follow mode, the payload pane's scroll, `]f` / `[f`.

use super::*;

impl App {
    pub(super) fn group_under_cursor(&self) -> Option<usize> {
        match self.view.history.value()?.row_at(self.view.cursor)? {
            Row::Group { group, .. } | Row::Event { group, .. } => Some(group),
        }
    }

    pub(super) fn toggle_fold(&mut self) {
        let Some(group) = self.group_under_cursor() else {
            return;
        };
        if let Some(outline) = self.view.history.value_mut()
            && let Some(row) = outline.toggle(group)
        {
            self.view.cursor = row;
        }
        self.clamp_cursor();
    }

    pub(super) fn with_outline(&mut self, f: impl FnOnce(&mut Outline)) {
        let was = self.group_under_cursor();
        let Some(outline) = self.view.history.value_mut() else {
            return;
        };
        f(outline);
        self.view.cursor = was
            .map(|g| outline.row_at_or_above(g))
            .unwrap_or(self.view.cursor);
        self.clamp_cursor();
    }

    pub(super) fn toggle_activities_only(&mut self) {
        let Some(outline) = self
            .view
            .history
            .value()
            .filter(|_| self.view.screen == Screen::History)
        else {
            self.note = Some((
                "activities only applies to a workflow history".into(),
                Note::Warn,
            ));
            return;
        };
        let only = !outline.activities_only();
        let any = outline
            .groups()
            .iter()
            .any(|g| g.category == tmprl_core::history::Category::Activity);
        self.with_outline(|o| o.set_activities_only(only));
        self.note = Some(match (only, any) {
            (true, true) => ("activities only, zo shows the rest".into(), Note::Info),
            (true, false) => ("no activities loaded, zo shows the rest".into(), Note::Warn),
            (false, _) => ("every step shown".into(), Note::Info),
        });
    }

    pub(super) fn detail_focused(&self) -> bool {
        self.view.detail_focus && self.view.has_detail()
    }

    pub(super) fn scroll_detail(&mut self, delta: isize) {
        let next = (self.view.detail_scroll as isize + delta)
            .clamp(0, self.view.detail_max_scroll as isize);
        self.view.detail_scroll = next as usize;
    }

    pub(super) fn toggle_follow(&mut self) {
        if self.view.screen != Screen::History {
            self.note = Some(("follow applies to a workflow history".into(), Note::Warn));
            return;
        }
        if self.view.following {
            self.stop_following();
            self.note = Some(("follow stopped".into(), Note::Info));
            return;
        }
        if self.view.history_token.is_empty() && self.workflow_is_closed() {
            self.note = Some((
                "this workflow has closed, nothing to follow".into(),
                Note::Warn,
            ));
            return;
        }
        self.start_following();
    }

    pub(super) fn workflow_is_closed(&self) -> bool {
        self.view
            .history
            .value()
            .map(|o| tmprl_core::outline::summarize(o.groups()))
            .is_some_and(|s| s.outcome != tmprl_core::history::Outcome::Pending)
    }

    pub(super) fn start_following(&mut self) {
        let Some(row) = self.view.viewing.clone() else {
            return;
        };
        self.view.following = true;
        self.note = Some(("following, F to stop".into(), Note::Info));

        let Some(conn) = self.conn.clone() else {
            return;
        };
        self.start_pending_poll();
        let (tx, generation) = (self.tx.clone(), self.view.generation);
        let mut token = self.view.history_resume.clone();

        self.view.follow_task = Some(tokio::spawn(async move {
            let mut attempt = 0;
            loop {
                let result = conn
                    .follow_history(&row.namespace, &row.workflow_id, &row.run_id, token.clone())
                    .await;
                match result {
                    Ok(page) => {
                        attempt = 0;
                        let done = page.next_page_token.is_empty();
                        token = page.next_page_token.clone();
                        if tx
                            .send(Msg::History {
                                generation,
                                result: Ok((page.events, page.next_page_token)),
                            })
                            .is_err()
                        {
                            return;
                        }
                        if done {
                            return;
                        }
                    }
                    Err(e) if e.is_transient() => {
                        attempt += 1;
                        let wait = tmprl_core::fault::retry_after(attempt);
                        if tx
                            .send(Msg::FollowRetrying {
                                generation,
                                error: e,
                                wait,
                            })
                            .is_err()
                        {
                            return;
                        }
                        tokio::time::sleep(wait).await;
                    }
                    Err(e) => {
                        let _ = tx.send(Msg::History {
                            generation,
                            result: Err(e),
                        });
                        return;
                    }
                }
            }
        }));
    }

    pub(super) fn stop_following(&mut self) {
        self.view.stop_following();
    }

    pub(super) fn jump_failure(&mut self, forward: bool) {
        let (pending, cursor) = (&self.view.pending, self.view.cursor);
        let Some(outline) = self.view.history.value_mut() else {
            return;
        };
        let events = outline.events();
        let retrying = |g: &tmprl_core::history::Group| {
            tmprl_core::pending::for_group(pending, g, events)
                .is_some_and(tmprl_core::pending::PendingActivity::is_retrying)
        };
        let found = if forward {
            outline.next_failing(cursor, retrying)
        } else {
            outline.prev_failing(cursor, retrying)
        };
        match found {
            Some(group) => {
                if !outline.is_shown(group) {
                    outline.reveal(group);
                    self.note = Some((
                        if outline.show_plumbing() {
                            "a workflow task failed; workflow tasks shown, zp hides them".into()
                        } else {
                            "the failure is not an activity; every step shown, zo hides them".into()
                        },
                        Note::Warn,
                    ));
                }
                if let Some(row) = outline.row_of_group(group) {
                    self.view.cursor = row;
                }
            }
            None => {
                self.note = Some((
                    if forward {
                        "no failure below".into()
                    } else {
                        "no failure above".into()
                    },
                    Note::Warn,
                ));
            }
        }
    }
}
