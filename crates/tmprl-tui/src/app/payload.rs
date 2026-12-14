//! Payloads: decoding through the codec server, the `!` pipe, and `$EDITOR`.

use super::*;

impl App {
    pub(super) fn payload_key(p: &Payload) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        p.encoding.hash(&mut h);
        p.data.hash(&mut h);
        h.finish()
    }

    pub fn decode_state(&self, p: &Payload) -> DecodeState {
        let key = Self::payload_key(p);
        if self.codec.is_none() {
            DecodeState::NoCodec
        } else if self.decoding.contains(&key) {
            DecodeState::InFlight
        } else if let Some(why) = self.decode_failed.get(&key) {
            DecodeState::Failed(why.clone())
        } else {
            DecodeState::Idle
        }
    }

    pub fn shown_text(&self, p: &Payload) -> Option<Arc<ShownText>> {
        let key = Self::payload_key(p);
        if let Some(hit) = self.shown.borrow().get(&key) {
            return Some(hit.clone());
        }
        let tmprl_core::payload::Rendered::Text(text) = p.render() else {
            return None;
        };
        let shown = Arc::new(cut_for_pane(&text));
        let mut cache = self.shown.borrow_mut();
        if cache.len() >= SHOWN_CACHE {
            cache.clear();
        }
        cache.insert(key, shown.clone());
        Some(shown)
    }

    pub(super) fn maybe_decode(&mut self) {
        if self.view.screen == Screen::Diff && self.view.show_detail && self.codec.is_some() {
            return self.decode_compared();
        }
        if self.view.screen != Screen::History || !(self.view.show_detail || self.view.show_info) {
            return;
        }
        if self.codec.is_none() {
            return;
        }

        let mut candidates: Vec<Payload> = Vec::new();
        if self.view.show_detail {
            candidates.extend(self.payloads_under_cursor().into_iter().map(|(_, p)| p));
        }
        if self.view.show_info
            && let Some(info) = self.view.info.value()
        {
            candidates.extend(info.payloads().cloned());
        }
        self.decode_missing(self.viewed_namespace(), candidates);
    }

    pub(super) fn decode_missing(&mut self, namespace: String, candidates: Vec<Payload>) {
        let wanted: Vec<Payload> = candidates
            .into_iter()
            .filter(|p| p.needs_codec() && !self.decoded.contains_key(&Self::payload_key(p)))
            .collect();
        self.spawn_decode(namespace, wanted);
    }

    fn viewed_namespace(&self) -> String {
        self.view
            .viewing
            .as_ref()
            .map(|w| w.namespace.clone())
            .unwrap_or_default()
    }

    fn spawn_decode(&mut self, namespace: String, wanted: Vec<Payload>) {
        let Some(codec) = self.codec.clone() else {
            return;
        };
        let wanted: Vec<Payload> = wanted
            .into_iter()
            .filter(|p| !self.decoding.contains(&Self::payload_key(p)))
            .collect();
        if wanted.is_empty() {
            return;
        }
        for p in &wanted {
            self.decoding.insert(Self::payload_key(p));
        }
        let keys: Vec<u64> = wanted.iter().map(Self::payload_key).collect();
        let tx = self.tx.clone();

        tokio::spawn(async move {
            let result = codec
                .decode(&namespace, &wanted)
                .await
                .map(|out| keys.into_iter().zip(out).collect::<Vec<_>>());
            let _ = tx.send(Msg::Decoded(result));
        });
    }

    pub(super) fn apply_decoded(&mut self) {
        if self.decoded.is_empty() {
            return;
        }
        apply_decoded_to(&self.decoded, &mut self.view);
        for view in self.parked.values_mut() {
            apply_decoded_to(&self.decoded, view);
        }
    }

    pub(super) fn decode_from_cache(&self, events: &mut [tmprl_core::history::NormalizedEvent]) {
        if self.decoded.is_empty() {
            return;
        }
        for event in events {
            swap_decoded(&self.decoded, &mut event.payloads);
        }
    }

    pub(super) fn payloads_under_cursor(&self) -> Vec<(String, tmprl_core::payload::Payload)> {
        if let Some(queried) = &self.view.queried {
            return queried.clone();
        }
        let Some(outline) = self.view.history.value() else {
            return Vec::new();
        };
        match outline.row_at(self.view.cursor) {
            Some(Row::Event { event, .. }) => outline
                .event(event)
                .map(|e| e.payloads.clone())
                .unwrap_or_default(),
            Some(Row::Group { group, .. }) => {
                let Some(g) = outline.group(group) else {
                    return Vec::new();
                };
                let mut out = Vec::new();
                for id in [g.events.first(), g.events.last()].into_iter().flatten() {
                    if let Some(e) = outline.events().iter().find(|e| e.id == *id) {
                        out.extend(e.payloads.iter().cloned());
                    }
                }
                out
            }
            None => Vec::new(),
        }
    }

    pub(super) fn open_pipe(&mut self) {
        if self.view.screen != Screen::History {
            self.note = Some(("piping applies to a workflow history".into(), Note::Warn));
            return;
        }
        let payloads = self.payloads_under_cursor();
        if payloads.is_empty() {
            self.note = Some(("nothing here to pipe".into(), Note::Warn));
            return;
        }
        if tmprl_core::payload::payloads_as_json(&payloads).0.is_none() {
            self.note = Some((
                "no readable payload here, encrypted or binary".into(),
                Note::Warn,
            ));
            return;
        }
        self.prompt = Some(Prompt {
            kind: PromptKind::Pipe,
            buf: "jq .".into(),
        });
        self.mode = Mode::Command;
    }

    pub(super) fn run_pipe(&mut self, command: String) {
        let (json, skipped) = tmprl_core::payload::payloads_as_json(&self.payloads_under_cursor());
        let Some(json) = json else {
            self.note = Some(("nothing readable to pipe".into(), Note::Warn));
            return;
        };
        if !skipped.is_empty() {
            self.note = Some((
                format!("piping without {} (not readable)", skipped.join(", ")),
                Note::Warn,
            ));
        }

        self.view.show_detail = true;
        self.view.detail_scroll = 0;
        self.view.piped = Some(Ok(format!("running `{command}`…")));

        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = pipe_through(&command, json.into_bytes()).await;
            let _ = tx.send(Msg::Piped(result));
        });
    }

    pub(super) fn open_editor(&mut self) {
        if self.view.screen != Screen::History {
            self.note = Some(("payloads live in a workflow history".into(), Note::Warn));
            return;
        }
        let (json, skipped) = tmprl_core::payload::payloads_as_json(&self.payloads_under_cursor());
        let Some(json) = json else {
            self.note = Some(("nothing readable here to open".into(), Note::Warn));
            return;
        };

        let dir = std::env::temp_dir().join(format!("tmprl-{}", uuid::Uuid::new_v4()));
        if let Err(e) = create_private_dir(&dir) {
            self.note = Some((
                format!("could not create {}: {e}", dir.display()),
                Note::Error,
            ));
            return;
        }
        let stem = self
            .view
            .viewing
            .as_ref()
            .map(|w| w.run_id.clone())
            .unwrap_or_else(|| "payload".into());
        let path = dir.join(format!("{stem}.json"));
        if let Err(e) = write_private_file(&path, json.as_bytes()) {
            let _ = std::fs::remove_dir_all(&dir);
            self.note = Some((
                format!("could not write {}: {e}", path.display()),
                Note::Error,
            ));
            return;
        }

        let mut what = "a read-only copy; edits are not saved back".to_string();
        if !skipped.is_empty() {
            what = format!("{what}; without {} (not readable)", skipped.join(", "));
        }
        self.editing = Some(EditRequest { path, dir, what });
    }

    pub(super) fn open_source(&mut self) {
        self.ask_resolver(false);
    }

    pub(super) fn open_linked(&mut self) {
        self.ask_resolver(true);
    }

    pub(super) fn resume_resolver(&mut self) {
        let link = self.source_wait.as_ref().is_some_and(|w| w.link);
        self.ask_resolver(link);
    }

    fn ask_resolver(&mut self, link: bool) {
        let since_ms = self.source_wait.take().map_or_else(now_ms, |w| w.since_ms);
        self.source_builtin = false;
        if self.view.screen != Screen::History {
            let what = if link {
                "linked workflows are found from a workflow history"
            } else {
                "the source of an event is found from a workflow history"
            };
            self.note = Some((what.into(), Note::Warn));
            return;
        }
        if link && self.links_command.is_none() {
            self.note = Some((
                "gl asks a program you name: set `[links] command` in config.toml".into(),
                Note::Warn,
            ));
            return;
        }
        let (Some(workflow), Some(outline)) =
            (self.view.viewing.as_ref(), self.view.history.value())
        else {
            return;
        };
        let (group, focused) = match outline.row_at(self.view.cursor) {
            Some(Row::Group { group, .. }) => (group, None),
            Some(Row::Event { group, event }) => (group, outline.event(event)),
            None => {
                let what = if link {
                    "nothing here to follow a link from"
                } else {
                    "nothing here to find the source of"
                };
                self.note = Some((what.into(), Note::Warn));
                return;
            }
        };
        let Some(group) = outline.group(group) else {
            return;
        };
        if !link {
            let pending =
                tmprl_core::pending::for_group(&self.view.pending, group, outline.events());
            self.source_traces = group
                .failure
                .iter()
                .chain(pending.and_then(|p| p.last_failure.as_ref()))
                .flat_map(tmprl_core::locate::traces)
                .collect();
        }
        let command = if link {
            self.links_command.as_deref()
        } else {
            self.source_command.as_deref()
        };
        let resolver = command.and_then(|command| {
            tmprl_core::source::argv(command, std::env::var("HOME").ok().as_deref())
        });
        let Some((program, args)) = resolver else {
            if link {
                return;
            }
            let subject = group.subject.clone();
            self.look_in_repo(subject, since_ms);
            return;
        };
        let events: Vec<&tmprl_core::history::NormalizedEvent> = outline
            .events()
            .iter()
            .filter(|e| group.events.contains(&e.id))
            .collect();
        let payloads: Vec<(String, tmprl_core::payload::Payload)> = events
            .iter()
            .flat_map(|e| e.payloads.iter().cloned())
            .collect();
        let subject = group.subject.clone();
        let owed = self.owed_decodes(&payloads);
        if !owed.is_empty() {
            self.spawn_decode(self.viewed_namespace(), owed);
            self.source_wait = Some(SourceWait {
                subject,
                asking: None,
                since_ms,
                request: None,
                link,
            });
            let what = if link {
                "decoding the payloads before asking what they link to…"
            } else {
                "decoding the payloads before asking where the code is…"
            };
            self.note = Some((what.into(), Note::Info));
            return;
        }
        let payloads = tmprl_core::payload::payloads_for_resolver(&payloads);
        let request = tmprl_core::source::request(
            &self.profile,
            workflow,
            group,
            &events,
            focused,
            payloads.as_deref(),
        )
        .to_string();

        let what = if link {
            format!("asking {program} which workflows `{subject}` links to…")
        } else {
            format!("asking {program} where `{subject}` comes from…")
        };
        self.note = Some((what, Note::Info));
        self.source_request += 1;
        let id = self.source_request;
        let name = std::path::Path::new(&program)
            .file_name()
            .map_or_else(|| program.clone(), |n| n.to_string_lossy().into_owned());
        self.source_wait = Some(SourceWait {
            subject,
            asking: Some(name),
            since_ms,
            request: Some(id),
            link,
        });
        let tx = self.tx.clone();
        let task = tokio::spawn(async move {
            let result =
                run_resolver(&program, &args, request.into_bytes(), RESOLVER_TIMEOUT).await;
            let _ = tx.send(Msg::SourceAnswer {
                request: id,
                result,
            });
        });
        self.source_task = Some(task.abort_handle());
    }

    pub(super) fn source_decoding(&self) -> bool {
        self.source_wait
            .as_ref()
            .is_some_and(|w| w.asking.is_none())
    }

    pub(super) fn stop_source(&mut self) {
        if let Some(task) = self.source_task.take() {
            task.abort();
        }
        if let Some(w) = self.source_wait.take() {
            self.note = Some((
                format!("stopped looking for where `{}` comes from", w.subject),
                Note::Info,
            ));
        }
    }

    fn owed_decodes(&self, payloads: &[(String, Payload)]) -> Vec<Payload> {
        if self.codec.is_none() {
            return Vec::new();
        }
        payloads
            .iter()
            .map(|(_, p)| p)
            .filter(|p| p.needs_codec())
            .filter(|p| {
                let key = Self::payload_key(p);
                !self.decode_failed.contains_key(&key) && !self.decoded.contains_key(&key)
            })
            .cloned()
            .collect()
    }

    pub(super) fn look_in_repo(&mut self, subject: String, since_ms: i64) {
        self.source_builtin = true;
        if !self.source_finder {
            self.note = Some((
                format!(
                    "`{subject}`: no `[source] command` to ask, and `[source] builtin = false`"
                ),
                Note::Warn,
            ));
            return;
        }
        let asking = if self.source_lsp {
            ", and asking its language server"
        } else {
            ""
        };
        self.note = Some((
            format!("looking for `{subject}` in the repository{asking}…"),
            Note::Info,
        ));
        self.source_request += 1;
        let id = self.source_request;
        self.source_wait = Some(SourceWait {
            subject: subject.clone(),
            asking: Some("the repository".into()),
            since_ms,
            request: Some(id),
            link: false,
        });
        let (tx, traces) = (self.tx.clone(), self.source_traces.clone());
        let search = RepoSearch {
            roots: self.source_roots.clone(),
            home: std::env::var("HOME").ok(),
            lsp: self.source_lsp,
            servers: self.source_servers.clone(),
        };
        let task = tokio::spawn(async move {
            let result =
                tokio::task::spawn_blocking(move || find_in_repo(&traces, &subject, &search))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
            let _ = tx.send(Msg::SourceAnswer {
                request: id,
                result,
            });
        });
        self.source_task = Some(task.abort_handle());
    }

    pub(super) fn source_reply(&mut self, result: Result<String, String>) {
        let wait = self.source_wait.take();
        self.source_task = None;
        if wait.as_ref().is_some_and(|w| w.link) {
            self.links_reply(result);
            return;
        }
        let out = match result {
            Ok(out) => out,
            Err(why) => {
                if !self.source_builtin
                    && self.source_finder
                    && let Some(wait) = wait
                {
                    self.look_in_repo(wait.subject, wait.since_ms);
                    self.note = Some((
                        format!("source: {why}; looking in the repository instead"),
                        Note::Warn,
                    ));
                    return;
                }
                self.note = Some((format!("source: {why}"), Note::Error));
                return;
            }
        };
        let at = match tmprl_core::source::locate(&out) {
            Ok(at) => at,
            Err(why) => {
                self.note = Some((format!("source: {why}"), Note::Error));
                return;
            }
        };
        self.source_hops = tmprl_core::source::hops(&out);
        if self.source_hops.is_empty() {
            self.open_location(at);
            return;
        }
        let answer = self
            .source_hops
            .iter()
            .position(|h| h.at.path == at.path && h.at.line == at.line);
        self.open_picker(picker::Kind::Source);
        if let (Some(p), Some(i)) = (self.picker.as_mut(), answer) {
            p.cursor = i;
        }
    }

    fn links_reply(&mut self, result: Result<String, String>) {
        let out = match result {
            Ok(out) => out,
            Err(why) => {
                self.note = Some((format!("links: {why}"), Note::Error));
                return;
            }
        };
        self.linked = tmprl_core::links::links(&out);
        match self.linked.as_slice() {
            [] => self.note = Some(("no linked workflow from here".into(), Note::Info)),
            [only] => {
                let id = only.workflow_id.clone();
                self.find_related(None, id, None);
            }
            _ => self.open_picker(picker::Kind::Links),
        }
    }

    pub(super) fn link_items(&self) -> Vec<picker::Item> {
        self.linked
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let (label, note) = if l.label.is_empty() {
                    (l.workflow_id.clone(), String::new())
                } else {
                    (l.label.clone(), l.workflow_id.clone())
                };
                let label = if i < 9 {
                    format!("{}  {label}", i + 1)
                } else {
                    label
                };
                picker::Item::new(label, Target::Linked(l.workflow_id.clone())).with_note(note)
            })
            .collect()
    }

    pub(super) fn hop_items(&self) -> Vec<picker::Item> {
        self.source_hops
            .iter()
            .enumerate()
            .map(|(i, hop)| {
                let path = hop
                    .at
                    .root
                    .as_ref()
                    .and_then(|root| hop.at.path.strip_prefix(root).ok())
                    .unwrap_or(&hop.at.path)
                    .display()
                    .to_string();
                let place = match hop.at.line {
                    Some(n) => format!("{path}:{n}"),
                    None => path,
                };
                let label = if hop.label.is_empty() {
                    place.clone()
                } else {
                    hop.label.clone()
                };
                let label = if i < 9 {
                    format!("{}  {label}", i + 1)
                } else {
                    label
                };
                picker::Item::new(label, Target::Hop(i))
                    .with_note(place)
                    .with_preview(hop.at.path.display().to_string())
            })
            .collect()
    }

    pub(super) fn open_location(&mut self, at: tmprl_core::source::Location) {
        if !at.path.is_file() {
            self.note = Some((
                format!("source: {} is not a file", at.path.display()),
                Note::Error,
            ));
            return;
        }
        self.opening = Some(SourceRequest {
            path: at.path,
            line: at.line,
            root: at.root.filter(|dir| dir.is_dir()),
        });
    }

    pub fn take_source_request(&mut self) -> Option<SourceRequest> {
        self.opening.take()
    }

    pub fn finish_source(&mut self, req: &SourceRequest, error: Option<String>) {
        self.dirty = true;
        self.note = Some(match error {
            Some(e) => (format!("editor: {e}"), Note::Error),
            None => (format!("closed {}", req.path.display()), Note::Info),
        });
    }

    pub fn take_edit_request(&mut self) -> Option<EditRequest> {
        self.editing.take()
    }

    pub fn finish_edit(&mut self, req: &EditRequest, error: Option<String>) {
        self.dirty = true;
        let _ = std::fs::remove_dir_all(&req.dir);
        self.note = Some(match error {
            Some(e) => (format!("editor: {e}"), Note::Error),
            None => (
                format!("closed {} — {}", req.path.display(), req.what),
                Note::Info,
            ),
        });
    }
}

const SHOWN_CACHE: usize = 64;
pub(crate) const PANE_MAX_LINES: usize = 5_000;
const PANE_MAX_LINE_CHARS: usize = 4_000;

pub(crate) fn cut_for_pane(text: &str) -> ShownText {
    let mut lines = Vec::new();
    let mut total = 0;
    for line in text.lines() {
        total += 1;
        if lines.len() >= PANE_MAX_LINES {
            continue;
        }
        lines.push(cut_line(line));
    }
    ShownText {
        hidden: total - lines.len(),
        lines,
    }
}

fn cut_line(line: &str) -> String {
    match line.char_indices().nth(PANE_MAX_LINE_CHARS) {
        None => line.to_string(),
        Some((at, _)) => {
            let rest = line[at..].chars().count();
            format!("{}… {rest} more characters", &line[..at])
        }
    }
}

fn apply_decoded_to(decoded: &HashMap<u64, Payload>, view: &mut View) {
    for queried in view.queried.iter_mut() {
        swap_decoded(decoded, queried);
    }
    if let Some(info) = view.info.value_mut() {
        for p in info.payloads_mut() {
            if let Some(plain) = decoded.get(&App::payload_key(p)) {
                *p = plain.clone();
            }
        }
    }
    if let Some(diff) = view.diff.value_mut() {
        for p in diff.payloads_mut().filter(|p| p.needs_codec()) {
            if let Some(plain) = decoded.get(&App::payload_key(p)) {
                *p = plain.clone();
            }
        }
    }
    let mut changed = false;
    for event in &mut view.history_events {
        changed |= swap_decoded(decoded, &mut event.payloads);
    }
    if !changed {
        return;
    }
    match view.history.value_mut() {
        Some(outline) => {
            for p in outline.payloads_mut() {
                if !p.needs_codec() {
                    continue;
                }
                if let Some(plain) = decoded.get(&App::payload_key(p)) {
                    *p = plain.clone();
                }
            }
        }
        None => {
            let events = view.history_events.clone();
            let groups = group_events(&events);
            view.history = Loadable::loaded(Outline::new(events, groups));
        }
    }
}

fn swap_decoded(decoded: &HashMap<u64, Payload>, payloads: &mut [(String, Payload)]) -> bool {
    let mut changed = false;
    for (_, p) in payloads {
        if !p.needs_codec() {
            continue;
        }
        if let Some(plain) = decoded.get(&App::payload_key(p)) {
            *p = plain.clone();
            changed = true;
        }
    }
    changed
}

pub(super) fn create_private_dir(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir(path)
    }
}

// create_new refuses to follow a planted symlink.
pub(super) fn write_private_file(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)
}
