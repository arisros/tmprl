//! Decoding, the `!` pipe and `$EDITOR`.

use super::*;

#[test]
fn the_editor_is_refused_away_from_a_history() {
    let mut app = app();
    four(&mut app);
    app.run("payload.edit", None);
    assert!(app.editing.is_none());
    let (msg, level) = app.note.clone().expect("should have said why");
    assert_eq!(level, Note::Warn);
    assert!(msg.contains("history"), "got: {msg}");
}

#[test]
fn the_editor_writes_the_payloads_and_leaves_a_request_behind() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    app.run("nav.open", None);

    use tmprl_core::history::{Category as C, GroupRef as G, Role as R};
    let mut started = hev(1, G::Workflow, R::Opens, C::Workflow).with_subject("Order");
    started.payloads.push((
        "input".into(),
        Payload::new("json/plain", br#"{"amount":100}"#.to_vec()),
    ));
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((vec![started], Vec::new())),
    });

    app.run("payload.edit", None);
    let request = app
        .take_edit_request()
        .expect("a request should be waiting");
    let written = std::fs::read_to_string(&request.path).expect("file should exist");
    assert!(written.contains("amount"), "got: {written}");
    assert!(
        request.what.contains("not saved back"),
        "the copy must say it is a copy: {}",
        request.what
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&request.path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o077,
            0,
            "decoded payloads must not be group/world readable"
        );
    }

    app.finish_edit(&request, None);
    assert!(
        !request.path.exists(),
        "the copy should have been cleaned up"
    );
}

#[test]
fn an_unreadable_payload_is_reported_on_the_request_not_as_a_note() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    app.run("nav.open", None);

    use tmprl_core::history::{Category as C, GroupRef as G, Role as R};
    let mut started = hev(1, G::Workflow, R::Opens, C::Workflow).with_subject("Order");
    started.payloads.push((
        "input".into(),
        Payload::new("json/plain", br#"{"amount":100}"#.to_vec()),
    ));
    started.payloads.push((
        "secret".into(),
        Payload::new("binary/encrypted", vec![1, 2, 3]),
    ));
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((vec![started], Vec::new())),
    });

    app.run("payload.edit", None);
    let request = app
        .take_edit_request()
        .expect("a request should be waiting");
    assert!(
        request.what.contains("secret"),
        "the skipped payload must reach the user: {}",
        request.what
    );
    app.finish_edit(&request, None);
}

#[test]
fn taking_the_edit_request_clears_it() {
    let mut app = app();
    app.editing = Some(EditRequest {
        path: std::path::PathBuf::from("/tmp/tmprl-nonexistent/x.json"),
        dir: std::path::PathBuf::from("/tmp/tmprl-nonexistent"),
        what: "test".into(),
    });
    assert!(app.take_edit_request().is_some());
    assert!(app.take_edit_request().is_none());
}

#[test]
fn the_pipe_prompt_gathers_a_group_s_input_and_result() {
    let mut app = viewing_payloads();
    app.run("motion.down", None);
    let payloads = app.payloads_under_cursor();
    let labels: Vec<&str> = payloads.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(
        labels,
        ["input", "result"],
        "a group's arguments and its result live on two different events"
    );
}

#[test]
fn the_pipe_prompt_opens_prefilled_with_jq() {
    let mut app = viewing_payloads();
    app.run("motion.down", None);
    app.run("payload.pipe", None);

    let p = app.prompt.clone().expect("a prompt should open");
    assert_eq!(p.kind, PromptKind::Pipe);
    assert_eq!(
        p.buf, "jq .",
        "an empty prompt means retyping jq every time"
    );
    assert_eq!(p.sigil(), "!");
}

#[test]
fn piping_is_refused_when_nothing_readable_is_under_the_cursor() {
    let mut app = viewing_payloads();
    app.run("motion.bottom", None);
    app.run("payload.pipe", None);

    assert!(app.prompt.is_none(), "there is nothing worth piping");
    let (msg, kind) = app.note.clone().unwrap();
    assert_eq!(kind, Note::Warn);
    assert!(
        msg.contains("encrypted"),
        "the reason should be given: {msg}"
    );
}

#[test]
fn piping_is_refused_away_from_a_history() {
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    app.run("payload.pipe", None);
    assert!(app.prompt.is_none());
    assert!(matches!(app.note, Some((_, Note::Warn))));
}

#[test]
fn a_filter_result_is_dropped_when_the_cursor_moves() {
    let mut app = viewing_payloads();
    app.run("motion.down", None);
    app.view.piped = Some(Ok("{}".into()));
    app.run("motion.down", None);
    assert!(app.view.piped.is_none());
}

#[test]
fn a_pipe_result_message_opens_the_pane_and_lands() {
    let mut app = viewing_payloads();
    app.handle(Msg::Piped(Ok("42\n".into())));
    assert_eq!(app.view.piped, Some(Ok("42\n".into())));
    assert_eq!(app.view.detail_scroll, 0);
}

#[test]
fn both_prompts_edit_the_same_way() {
    use tmprl_core::Key;
    for open in ["app.command-line", "payload.pipe"] {
        let mut app = viewing_payloads();
        app.run("motion.down", None);
        app.run(open, None);
        let start = app.prompt.clone().unwrap().buf.len();

        app.handle(Msg::Key(Chord::ch('x')));
        assert_eq!(app.prompt.clone().unwrap().buf.len(), start + 1, "{open}");
        app.handle(Msg::Key(Chord::plain(Key::Backspace)));
        assert_eq!(app.prompt.clone().unwrap().buf.len(), start, "{open}");
        app.handle(Msg::Key(Chord::plain(Key::Esc)));
        assert!(app.prompt.is_none(), "{open}: Esc should close");
        assert_eq!(app.mode, Mode::Normal, "{open}");
    }
}

#[test]
fn backspace_on_an_empty_prompt_closes_it() {
    use tmprl_core::Key;
    let mut app = viewing_payloads();
    app.run("app.command-line", None);
    app.handle(Msg::Key(Chord::plain(Key::Backspace)));
    assert!(app.prompt.is_none(), "as it does in vim");
}

#[tokio::test]
async fn a_filter_receives_the_payloads_on_stdin() {
    let out = pipe_through("cat", br#"{"a":1}"#.to_vec()).await.unwrap();
    assert_eq!(out, r#"{"a":1}"#);
}

#[tokio::test]
async fn a_failing_filter_reports_the_command_s_own_stderr() {
    let err = pipe_through("echo 'boom' >&2; exit 3", Vec::new())
        .await
        .unwrap_err();
    assert!(err.contains("boom"), "got {err:?}");
}

#[tokio::test]
async fn a_filter_that_exits_silently_still_reports_failure() {
    let err = pipe_through("exit 1", Vec::new()).await.unwrap_err();
    assert!(err.contains("exited"), "got {err:?}");
}

#[tokio::test]
async fn a_filter_that_ignores_its_input_does_not_error() {
    let out = pipe_through("echo done", vec![b'x'; 1_000_000])
        .await
        .unwrap();
    assert_eq!(out.trim(), "done");
}

#[test]
fn a_decoded_payload_replaces_the_encrypted_one_everywhere() {
    let mut app = viewing_payloads();
    app.run("motion.bottom", None);

    let encrypted = app
        .payloads_under_cursor()
        .into_iter()
        .next()
        .map(|(_, p)| p)
        .expect("an encrypted payload");
    assert!(encrypted.needs_codec());
    let key = App::payload_key(&encrypted);

    app.handle(Msg::Decoded(Ok(vec![(
        key,
        Payload::new("json/plain", br#"{"secret":true}"#.to_vec()),
    )])));

    let (_, now) = app
        .payloads_under_cursor()
        .into_iter()
        .next()
        .expect("still a payload");
    assert!(!now.needs_codec(), "it should be plaintext now");
    assert_eq!(
        now.render(),
        tmprl_core::payload::Rendered::Text("{\n  \"secret\": true\n}".into())
    );
    assert!(now.pipeable().is_some());
}

#[test]
fn a_decode_failure_is_reported_and_can_be_retried() {
    let mut app = viewing_payloads();
    app.decoding.insert(42);
    app.handle(Msg::Decoded(Err("codec server returned 502".into())));

    let (msg, kind) = app.note.clone().unwrap();
    assert_eq!(kind, Note::Error);
    assert!(msg.contains("502"), "the server's own words: {msg}");
    assert!(app.decoding.is_empty(), "a retry must be possible");
}

#[test]
fn a_failed_decode_is_remembered_rather_than_flashed() {
    let mut app = viewing_payloads();
    let p = Payload::new("binary/aes_comp", vec![1, 2, 3]);
    app.codec = Some(Arc::new(Codec::new("http://127.0.0.1:1", None)));
    app.decoding.insert(App::payload_key(&p));
    app.handle(Msg::Decoded(Err("connection refused".into())));

    match app.decode_state(&p) {
        DecodeState::Failed(why) => assert!(why.contains("connection refused"), "{why}"),
        other => panic!("expected a recorded failure, got {other:?}"),
    }
    app.run("app.refresh", None);
    assert_eq!(app.decode_state(&p), DecodeState::Idle);
}

#[test]
fn the_same_ciphertext_is_only_decoded_once() {
    let a = Payload::new("binary/encrypted", vec![1, 2, 3]);
    let b = Payload::new("binary/encrypted", vec![1, 2, 3]);
    let c = Payload::new("binary/encrypted", vec![9, 9, 9]);
    assert_eq!(App::payload_key(&a), App::payload_key(&b));
    assert_ne!(App::payload_key(&a), App::payload_key(&c));
}

#[test]
fn a_payload_key_distinguishes_encodings_with_identical_bytes() {
    let a = Payload::new("binary/encrypted", vec![1, 2, 3]);
    let b = Payload::new("binary/plain", vec![1, 2, 3]);
    assert_ne!(App::payload_key(&a), App::payload_key(&b));
}

#[test]
fn nothing_is_decoded_without_a_configured_codec() {
    let mut app = viewing_payloads();
    app.run("motion.bottom", None);
    app.run("history.detail", None);
    assert!(app.decoding.is_empty(), "there is nowhere to send it");
}

#[test]
fn going_to_the_source_needs_a_history_and_a_resolver_or_the_builtin_finder() {
    let mut app = app();
    four(&mut app);
    app.run("history.source", None);
    assert!(app.note.clone().unwrap().0.contains("history"));

    let mut app = viewing_history();
    app.apply_config(None, None, Some("[source]\nbuiltin = false"));
    app.run("history.source", None);
    let (msg, level) = app.note.clone().unwrap();
    assert_eq!(level, Note::Warn);
    assert!(msg.contains("builtin = false"), "{msg}");
    assert!(app.source_wait.is_none() && app.opening.is_none());
}

#[test]
fn gl_needs_a_history_and_a_links_command() {
    let mut app = app();
    four(&mut app);
    app.run("history.linked", None);
    assert!(app.note.clone().unwrap().0.contains("history"));

    let mut app = viewing_history();
    app.source_command = Some("true".into());
    app.run("history.linked", None);
    let (msg, level) = app.note.clone().unwrap();
    assert_eq!(level, Note::Warn);
    assert!(msg.contains("[links] command"), "{msg}");
    assert!(
        app.source_wait.is_none(),
        "the source resolver is never asked"
    );
}

#[tokio::test]
async fn gl_decodes_first_then_asks_the_links_command() {
    let mut app = viewing_payloads();
    app.apply_config(None, None, Some("[links]\ncommand = \"true\""));
    app.codec = Some(Arc::new(Codec::new("http://127.0.0.1:1", None)));
    app.run("motion.bottom", None);
    let (_, encrypted) = app.payloads_under_cursor().into_iter().next().unwrap();
    let key = App::payload_key(&encrypted);

    app.run("history.linked", None);
    let wait = app
        .source_wait
        .clone()
        .expect("a wait while the codec works");
    assert!(wait.link);
    assert_eq!(wait.asking, None);
    assert!(app.note.clone().unwrap().0.contains("link"));

    app.handle(Msg::Decoded(Ok(vec![(
        key,
        Payload::new("json/plain", br#"{"id":"tm-1"}"#.to_vec()),
    )])));
    let asking = app.source_wait.clone().expect("now on the resolver");
    assert!(asking.link, "the wait stays a link wait across the decode");
    assert_eq!(asking.asking.as_deref(), Some("true"));
    assert!(
        app.note
            .clone()
            .unwrap()
            .0
            .starts_with("asking true which workflows")
    );
}

fn linking(app: &mut App) {
    app.source_wait = Some(SourceWait {
        subject: "create_task_master".into(),
        asking: Some("links".into()),
        since_ms: 0,
        request: Some(1),
        link: true,
    });
}

#[test]
fn several_links_open_a_picker_numbered_like_gf() {
    let mut app = viewing_history();
    linking(&mut app);
    app.source_reply(Ok("tm-1\ttask master\ndoc-9\n".into()));
    assert_eq!(app.picker.as_ref().unwrap().kind, picker::Kind::Links);
    assert_eq!(picker_labels(&app), vec!["1  task master", "2  doc-9"]);

    app.handle(Msg::Key(Chord::plain(Key::Char('2'))));
    assert!(app.picker.is_none());
}

#[test]
fn a_link_answer_never_falls_back_to_the_repository() {
    let mut app = viewing_history();
    linking(&mut app);
    app.source_reply(Ok("\n".into()));
    assert_eq!(
        app.note.clone().unwrap(),
        ("no linked workflow from here".into(), Note::Info)
    );

    linking(&mut app);
    app.source_reply(Err("exited with 1".into()));
    let (msg, level) = app.note.clone().unwrap();
    assert_eq!((msg.as_str(), level), ("links: exited with 1", Note::Error));
    assert!(app.source_wait.is_none() && app.picker.is_none());
}

fn viewing_a_failure_with_a_trace() -> App {
    use tmprl_core::history::{Category as C, Failure, GroupRef as G, Outcome, Role as R};
    let mut failed = hev(8, G::Opened(7), R::Closes, C::Activity).with_outcome(Outcome::Failed);
    let mut cause = Failure::new("card declined");
    cause.stack_trace =
        Some("  File \"/build/crates/tmprl-core/src/locate.rs\", line 10, in charge".into());
    let mut failure = Failure::new("activity failed");
    failure.cause = Some(Box::new(cause));
    failed.failure = Some(failure);
    let events = vec![
        hev(1, G::Workflow, R::Opens, C::Workflow).with_subject("Order"),
        hev(7, G::Opened(7), R::Opens, C::Activity).with_subject("Ship"),
        failed,
    ];
    let mut app = app();
    loaded(&mut app, vec![wf("default", "r1", 100)], vec![]);
    app.run("nav.open", None);
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((events, Vec::new())),
    });
    let outline = app.view.history.value().unwrap();
    app.view.cursor = (0..outline.len())
        .find(|&i| match outline.row_at(i) {
            Some(tmprl_core::outline::Row::Group { group, .. }) => {
                outline.group(group).is_some_and(|g| g.subject == "Ship")
            }
            _ => false,
        })
        .expect("the failed activity is listed");
    app
}

#[tokio::test]
async fn gf_with_no_resolver_follows_the_failures_stack_trace() {
    let mut app = viewing_a_failure_with_a_trace();
    app.run("history.source", None);
    let wait = app.source_wait.clone().expect("it searches");
    assert_eq!(wait.asking.as_deref(), Some("the repository"));
    assert!(
        app.note
            .clone()
            .unwrap()
            .0
            .contains("looking for `Ship` in the repository")
    );
}

#[tokio::test]
async fn a_resolver_that_fails_hands_over_to_the_stack_trace_once() {
    let mut app = viewing_a_failure_with_a_trace();
    app.source_command = Some("tmprl-no-such-resolver".into());
    app.run("history.source", None);
    assert_eq!(
        app.source_wait.as_ref().unwrap().asking.as_deref(),
        Some("tmprl-no-such-resolver")
    );

    app.source_reply(Err("it could not say".into()));
    assert_eq!(
        app.source_wait.as_ref().unwrap().asking.as_deref(),
        Some("the repository")
    );
    let (msg, level) = app.note.clone().unwrap();
    assert_eq!(level, Note::Warn);
    assert!(msg.contains("it could not say"), "{msg}");

    app.source_reply(Err("no stack trace frame and no `Ship`".into()));
    assert!(app.source_wait.is_none(), "it does not go round again");
    assert_eq!(app.note.clone().unwrap().1, Note::Error);
}

#[test]
fn the_repository_is_searched_for_a_frame_by_the_tail_of_its_path() {
    let trace = "  File \"/build/crates/tmprl-core/src/locate.rs\", line 10, in charge".to_string();
    let out = super::super::find_in_repo(&[trace], "Ship", &RepoSearch::default()).unwrap();
    let first = out.lines().next().unwrap();
    assert!(
        first.ends_with("crates/tmprl-core/src/locate.rs:10"),
        "{out}"
    );
}

#[test]
fn with_no_trace_the_roots_are_searched_for_the_name() {
    let dir = std::env::temp_dir().join(format!("tmprl-named-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("acts")).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    std::fs::write(
        dir.join("acts/charge.go"),
        "package acts\n\nfunc ChargeCard(ctx context.Context) error {\n\treturn nil\n}\n",
    )
    .unwrap();
    let search = |roots: Vec<String>, home: Option<String>| RepoSearch {
        roots,
        home,
        ..RepoSearch::default()
    };
    let at = search(vec![dir.display().to_string()], None);
    let out = super::super::find_in_repo(&[], "charge_card", &at).unwrap();
    assert_eq!(
        out.lines().next().unwrap(),
        format!("{}:3", dir.join("acts/charge.go").display())
    );

    let missing = format!("tmprl_{}", uuid::Uuid::new_v4().simple());
    let err = super::super::find_in_repo(&[], &missing, &at).unwrap_err();
    assert!(err.contains("[source] roots"), "{err}");

    let home = search(vec!["~/acts".into()], Some(dir.display().to_string()));
    let out = super::super::find_in_repo(&[], "ChargeCard", &home);
    assert!(out.is_ok(), "~ is the home directory");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[ignore = "needs gopls on PATH; run with --ignored"]
fn gopls_confirms_the_demos_activity_and_finds_its_uses() {
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let search = RepoSearch {
        roots: vec![demo.display().to_string()],
        lsp: true,
        ..RepoSearch::default()
    };
    let out = super::super::find_in_repo(&[], "book_carrier", &search).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].ends_with("shipment/activities.go:155"), "{out}");
    assert!(
        lines[2].ends_with("defines `BookCarrier`, says gopls"),
        "{out}"
    );
    assert!(lines.iter().any(|l| l.contains("workflow.go")), "{out}");
}

#[test]
fn a_resolvers_hops_open_a_picker_on_the_answer() {
    let mut app = viewing_history();
    let dir = std::env::temp_dir().join(format!("tmprl-hops-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let (from, here) = (dir.join("send.go"), dir.join("run.go"));
    std::fs::write(&from, "package x\n").unwrap();
    std::fs::write(&here, "package x\n").unwrap();
    let (d, f, h) = (dir.display(), from.display(), here.display());

    app.source_reply(Ok(format!(
        "{h}:9\n{d}\n{f}:3\t{d}\tSDK  sends it\nrelative.go:1\t{d}\tdropped\n{h}:9\t{d}\tLTW  runs it\n"
    )));
    assert_eq!(picker_labels(&app), ["1  SDK  sends it", "2  LTW  runs it"]);
    assert_eq!(app.picker.as_ref().unwrap().cursor, 1, "on the answer");
    assert!(app.opening.is_none(), "nothing opens before a pick");

    app.handle(Msg::Key(Chord::plain(Key::Char('k'))));
    assert_eq!(
        app.picker.as_ref().unwrap().cursor,
        0,
        "k moves, it does not filter"
    );
    app.handle(Msg::Key(Chord::plain(Key::Char('j'))));
    assert_eq!(app.picker.as_ref().unwrap().cursor, 1);
    app.handle(Msg::Key(Chord::plain(Key::Char('x'))));
    assert_eq!(picker_labels(&app).len(), 2, "other letters do not filter");
    app.handle(Msg::Key(Chord::plain(Key::Char('9'))));
    assert!(app.picker.is_some(), "a number past the list does nothing");

    app.handle(Msg::Key(Chord::plain(Key::Char('1'))));
    assert!(app.picker.is_none());
    assert_eq!(
        app.take_source_request(),
        Some(SourceRequest {
            path: from,
            line: Some(3),
            root: Some(dir.clone()),
        })
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn going_to_the_source_decodes_the_payloads_first() {
    let mut app = viewing_payloads();
    app.codec = Some(Arc::new(Codec::new("http://127.0.0.1:1", None)));
    app.source_command = Some("true".into());
    app.run("motion.bottom", None);
    let (_, encrypted) = app.payloads_under_cursor().into_iter().next().unwrap();
    let key = App::payload_key(&encrypted);

    app.run("history.source", None);
    let wait = app
        .source_wait
        .clone()
        .expect("a wait while the codec works");
    assert_eq!(wait.asking, None, "the resolver waits for the plaintext");
    assert!(app.decoding.contains(&key));
    assert!(app.note.clone().unwrap().0.contains("decoding"));

    app.handle(Msg::Decoded(Ok(vec![(
        key,
        Payload::new("json/plain", br#"{"type":"SURVEY"}"#.to_vec()),
    )])));
    let asking = app
        .source_wait
        .clone()
        .expect("still waiting, on the resolver");
    assert_eq!(asking.asking.as_deref(), Some("true"));
    assert_eq!(
        asking.since_ms, wait.since_ms,
        "one wait, from the keypress"
    );
    assert!(app.note.clone().unwrap().0.starts_with("asking true"));

    let mut app = viewing_payloads();
    app.codec = Some(Arc::new(Codec::new("http://127.0.0.1:1", None)));
    app.source_command = Some("true".into());
    app.run("motion.bottom", None);
    app.run("history.source", None);
    app.handle(Msg::Decoded(Err("connection refused".into())));
    assert!(
        app.source_wait.as_ref().is_some_and(|w| w.asking.is_some()),
        "a failed decode still asks, without the payload"
    );
    assert!(app.note.clone().unwrap().0.starts_with("asking true"));
}

#[tokio::test]
async fn esc_stops_waiting_and_a_late_answer_is_dropped() {
    let mut app = viewing_history();
    app.source_command = Some("true".into());
    app.run("history.source", None);
    assert!(app.source_wait.is_some());

    app.handle(Msg::Key(Chord::plain(Key::Char('j'))));
    assert!(app.source_wait.is_some(), "other keys wait too");
    app.handle(Msg::Key(Chord::plain(Key::Esc)));
    assert!(app.source_wait.is_none());
    assert!(app.note.clone().unwrap().0.starts_with("stopped looking"));

    app.handle(Msg::SourceAnswer {
        request: 1,
        result: Err("too late".into()),
    });
    assert!(
        app.note.clone().unwrap().0.starts_with("stopped looking"),
        "the stopped request's answer is not shown"
    );
}

#[test]
fn a_resolvers_answer_becomes_a_file_to_open_at_its_line() {
    let mut app = viewing_history();
    let file = std::env::temp_dir().join(format!("tmprl-source-{}.go", uuid::Uuid::new_v4()));
    std::fs::write(&file, "package x\n").unwrap();

    let root = std::env::temp_dir();
    app.source_reply(Ok(format!("{}:16\n{}\n", file.display(), root.display())));
    assert_eq!(
        app.take_source_request(),
        Some(SourceRequest {
            path: file.clone(),
            line: Some(16),
            root: Some(root),
        })
    );
    app.source_reply(Ok(format!("{}:16\n/no/such/project\n", file.display())));
    assert_eq!(
        app.take_source_request().unwrap().root,
        None,
        "a root that is not there is left out"
    );
    assert!(app.opening.is_none(), "taken once");
    std::fs::remove_file(&file).unwrap();

    app.source_reply(Ok(format!("{}:16\n", file.display())));
    assert!(app.opening.is_none());
    assert!(app.note.clone().unwrap().0.contains("is not a file"));

    app.source_reply(Err("no deploy found before that time".into()));
    let (msg, level) = app.note.clone().unwrap();
    assert_eq!(level, Note::Error);
    assert_eq!(msg, "source: no deploy found before that time");

    app.source_reply(Ok("internal/a.go:3".into()));
    assert!(app.note.clone().unwrap().0.contains("not an absolute path"));
}

#[tokio::test]
async fn the_resolver_is_told_what_is_under_the_cursor_on_stdin() {
    let dir = std::env::temp_dir().join(format!("tmprl-resolver-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let said = dir.join("said.json");
    let script = dir.join("resolver.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ncat > '{}'\necho '{}:7'\n",
            said.display(),
            script.display()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    let out = super::super::run_resolver(
        script.to_str().unwrap(),
        &[],
        br#"{"version":1,"name":"ChargeCard"}"#.to_vec(),
        RESOLVER_TIMEOUT,
    )
    .await
    .unwrap();
    assert_eq!(out.trim(), format!("{}:7", script.display()));
    assert_eq!(
        std::fs::read_to_string(&said).unwrap(),
        r#"{"version":1,"name":"ChargeCard"}"#
    );

    let missing =
        super::super::run_resolver("/no/such/resolver", &[], Vec::new(), RESOLVER_TIMEOUT).await;
    assert!(missing.unwrap_err().contains("could not run"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn a_resolver_that_hangs_is_given_up_on() {
    let args = ["-c".to_string(), "sleep 30".to_string()];
    let started = std::time::Instant::now();
    let out = super::super::run_resolver(
        "/bin/sh",
        &args,
        Vec::new(),
        std::time::Duration::from_millis(200),
    )
    .await;
    assert_eq!(out.unwrap_err(), "`/bin/sh` gave no answer in 0s");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

fn the_secret_event() -> tmprl_core::history::NormalizedEvent {
    use tmprl_core::history::{Category as C, GroupRef as G, Role as R};
    let mut secret = hev(7, G::Opened(7), R::Opens, C::Activity).with_subject("Secret");
    secret.payloads.push((
        "input".into(),
        Payload::new("binary/encrypted", vec![0u8; 16]),
    ));
    secret
}

fn the_secret_key() -> u64 {
    App::payload_key(&Payload::new("binary/encrypted", vec![0u8; 16]))
}

fn history_arrives(app: &mut App, events: Vec<tmprl_core::history::NormalizedEvent>) {
    app.view.history_events.clear();
    app.handle(Msg::History {
        generation: app.view.generation,
        result: Ok((events, Vec::new())),
    });
}

#[tokio::test]
async fn a_history_arriving_under_an_open_pane_asks_for_its_ciphertext() {
    let mut app = viewing_payloads();
    app.codec = Some(Arc::new(Codec::new("http://127.0.0.1:1", None)));
    app.run("motion.bottom", None);
    app.view.show_detail = true;
    app.decoding.clear();

    history_arrives(&mut app, vec![the_secret_event()]);

    assert!(app.decoding.contains(&the_secret_key()));
}

#[test]
fn a_refresh_keeps_what_was_already_decoded() {
    let mut app = viewing_payloads();
    app.run("motion.bottom", None);
    app.handle(Msg::Decoded(Ok(vec![(
        the_secret_key(),
        Payload::new("json/plain", br#"{"secret":true}"#.to_vec()),
    )])));

    history_arrives(&mut app, vec![the_secret_event()]);

    app.run("motion.bottom", None);
    let (_, p) = app.payloads_under_cursor().into_iter().next().unwrap();
    assert!(!p.needs_codec(), "it went back to ciphertext");
}

#[test]
fn a_decode_reply_reaches_a_pane_that_lost_the_focus() {
    let mut app = viewing_payloads();
    app.run("motion.bottom", None);
    app.run("window.split-right", None);

    app.handle(Msg::Decoded(Ok(vec![(
        the_secret_key(),
        Payload::new("json/plain", br#"{"secret":true}"#.to_vec()),
    )])));

    let parked = app
        .parked
        .values()
        .find(|v| v.history_events.iter().any(|e| e.id == 7))
        .expect("the pane with the history");
    let secret = parked.history_events.iter().find(|e| e.id == 7).unwrap();
    assert!(!secret.payloads[0].1.needs_codec());
}
