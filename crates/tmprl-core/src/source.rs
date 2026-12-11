//! From a history event to the source that produced it: what a resolver is told, and what

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::clock::rfc3339_utc;
use crate::history::{Category, Group, NormalizedEvent};
use crate::workflow::WorkflowRow;

pub const CONTRACT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub line: Option<u32>,
    pub root: Option<PathBuf>,
}

fn category(category: Category) -> &'static str {
    match category {
        Category::Workflow => "workflow",
        Category::WorkflowTask => "workflow_task",
        Category::Activity => "activity",
        Category::Timer => "timer",
        Category::ChildWorkflow => "child_workflow",
        Category::ExternalWorkflow => "external_workflow",
        Category::Update => "update",
        Category::Nexus => "nexus",
        Category::Marker => "marker",
        Category::SearchAttributes => "search_attributes",
    }
}

fn event(event: &NormalizedEvent) -> Value {
    let fields: Map<String, Value> = event
        .fields
        .iter()
        .map(|(name, value)| (name.to_string(), Value::String(value.clone())))
        .collect();
    json!({
        "id": event.id,
        "name": event.name,
        "time": event.time.map(rfc3339_utc),
        "subject": event.subject,
        "attempt": event.attempt,
        "fields": fields,
    })
}

pub fn request(
    profile: &str,
    workflow: &WorkflowRow,
    group: &Group,
    events: &[&NormalizedEvent],
    focused: Option<&NormalizedEvent>,
    payloads: Option<&str>,
) -> Value {
    json!({
        "version": CONTRACT,
        "profile": profile,
        "namespace": workflow.namespace,
        "workflow": {
            "id": workflow.workflow_id,
            "run_id": workflow.run_id,
            "type": workflow.workflow_type,
            "task_queue": workflow.task_queue,
            "status": workflow.status.query_name(),
        },
        "kind": category(group.category),
        "name": group.subject,
        "outcome": group.outcome.label(),
        "attempts": group.attempts,
        "started_at": group.started_at.map(rfc3339_utc),
        "ended_at": group.ended_at.map(rfc3339_utc),
        "event": focused.map(event),
        "events": events.iter().map(|e| event(e)).collect::<Vec<_>>(),
        "payloads": payloads
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hop {
    pub at: Location,
    pub label: String,
}

pub fn locate(output: &str) -> Result<Location, String> {
    let mut lines = output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.contains('\t'));
    let line = lines.next().ok_or("the resolver printed nothing")?;
    let root = lines
        .next()
        .filter(|dir| dir.starts_with('/'))
        .map(PathBuf::from);
    let (path, line) = place(line)?;
    Ok(Location { path, line, root })
}

pub fn hops(output: &str) -> Vec<Hop> {
    output
        .lines()
        .filter_map(|l| {
            let mut fields = l.split('\t').map(str::trim);
            let (Some(at), Some(root)) = (fields.next(), fields.next()) else {
                return None;
            };
            let (path, line) = place(at).ok()?;
            let root = Some(root)
                .filter(|dir| dir.starts_with('/'))
                .map(PathBuf::from);
            let label = fields
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .filter(|c| !c.is_control())
                .collect();
            Some(Hop {
                at: Location { path, line, root },
                label,
            })
        })
        .collect()
}

fn place(text: &str) -> Result<(PathBuf, Option<u32>), String> {
    let mut path = text;
    let mut numbers: Vec<u32> = Vec::new();
    while numbers.len() < 2
        && let Some((head, tail)) = path.rsplit_once(':')
        && let Ok(n) = tail.parse::<u32>()
    {
        numbers.push(n);
        path = head;
    }
    let at = numbers.last().copied().filter(|n| *n > 0);

    if !path.starts_with('/') {
        return Err(format!(
            "the resolver gave `{path}`, which is not an absolute path"
        ));
    }
    Ok((PathBuf::from(path), at))
}

pub fn argv(command: &str, home: Option<&str>) -> Option<(String, Vec<String>)> {
    let expand = |word: &str| match (word.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => format!("{}/{rest}", home.trim_end_matches('/')),
        _ => word.to_string(),
    };
    let mut words = command.split_whitespace().map(expand);
    let program = words.next()?;
    Some((program, words.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{GroupRef, Outcome, Role};
    use crate::workflow::WorkflowStatus;

    fn workflow() -> WorkflowRow {
        WorkflowRow {
            namespace: "orders".into(),
            workflow_id: "order-7".into(),
            run_id: "run-7".into(),
            workflow_type: "Checkout".into(),
            task_queue: "checkout-v3".into(),
            status: WorkflowStatus::Failed,
            start_time: Some(1_000),
            close_time: None,
            history_length: 9,
            ..Default::default()
        }
    }

    #[test]
    fn a_resolver_is_told_the_workflow_the_thing_and_every_event_of_it() {
        let mut started = NormalizedEvent::new(
            6,
            "ActivityTaskStarted",
            Category::Activity,
            GroupRef::Opened(5),
            Role::Continues,
        )
        .with_time(Some(1_700_000_000_000))
        .with_subject("ChargeCard");
        started.attempt = Some(3);
        started.fields = vec![("identity", "worker@2026.01.02@ab".into())];
        let group = Group {
            key: GroupRef::Opened(5),
            category: Category::Activity,
            subject: "ChargeCard".into(),
            events: vec![5, 6],
            started_at: Some(1_700_000_000_000),
            ended_at: None,
            outcome: Outcome::Failed,
            attempts: 3,
            failure: None,
        };

        let told = request(
            "prod",
            &workflow(),
            &group,
            &[&started],
            Some(&started),
            Some(r#"{"input": {"amount": 4}}"#),
        );
        assert_eq!(told["version"], 1);
        assert_eq!(told["profile"], "prod");
        assert_eq!(told["namespace"], "orders");
        assert_eq!(told["workflow"]["type"], "Checkout");
        assert_eq!(told["workflow"]["task_queue"], "checkout-v3");
        assert_eq!(told["kind"], "activity");
        assert_eq!(told["name"], "ChargeCard");
        assert_eq!(told["outcome"], "Failed");
        assert_eq!(told["event"]["id"], 6);
        assert_eq!(
            told["events"][0]["fields"]["identity"],
            "worker@2026.01.02@ab"
        );
        assert_eq!(told["events"][0]["time"], "2023-11-14T22:13:20Z");
        assert_eq!(told["payloads"]["input"]["amount"], 4);
    }

    #[test]
    fn an_answer_is_a_path_with_or_without_a_line() {
        let at = |text: &str| locate(text).map(|l| (l.path.display().to_string(), l.line));
        assert_eq!(at("/src/a.go"), Ok(("/src/a.go".into(), None)));
        assert_eq!(at("/src/a.go:16"), Ok(("/src/a.go".into(), Some(16))));
        assert_eq!(at("/src/a.go:16:3"), Ok(("/src/a.go".into(), Some(16))));
        assert_eq!(
            locate("/repo/src/a.go:16\n/repo\n").unwrap().root,
            Some(PathBuf::from("/repo")),
            "the second line is where to run the editor"
        );
        assert_eq!(locate("/repo/src/a.go:16").unwrap().root, None);
        assert_eq!(
            at("\n  /src/a.go:16  \nmore, ignored"),
            Ok(("/src/a.go".into(), Some(16)))
        );
        assert_eq!(
            at("/odd:name/a.go:9"),
            Ok(("/odd:name/a.go".into(), Some(9))),
            "a colon in the path is the path's"
        );
        assert_eq!(at("/src/a.go:0"), Ok(("/src/a.go".into(), None)));
    }

    #[test]
    fn hops_follow_the_answer_one_per_tabbed_line() {
        let out = "/ltw/state.go:303\n/ltw\n\
                   /sdk/system.go:552\t/sdk\tSDK  sends task-create\n\
                   /ltw/state.go:303\t/ltw\tLTW\tcreates ENVIRONMENT_CHECK\n\
                   /lts/server.go:72\t\tLTS  CreateTaskHandler\x1b[2J\n\
                   relative.go:4\t/x\tdropped\n\
                   /no-root.go:1\n";
        let at = locate(out).unwrap();
        assert_eq!(at.path, PathBuf::from("/ltw/state.go"));
        assert_eq!(at.root, Some(PathBuf::from("/ltw")));

        let hops = hops(out);
        let seen: Vec<(String, Option<u32>, Option<PathBuf>, &str)> = hops
            .iter()
            .map(|h| {
                (
                    h.at.path.display().to_string(),
                    h.at.line,
                    h.at.root.clone(),
                    h.label.as_str(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                (
                    "/sdk/system.go".into(),
                    Some(552),
                    Some("/sdk".into()),
                    "SDK  sends task-create"
                ),
                (
                    "/ltw/state.go".into(),
                    Some(303),
                    Some("/ltw".into()),
                    "LTW creates ENVIRONMENT_CHECK"
                ),
                (
                    "/lts/server.go".into(),
                    Some(72),
                    None,
                    "LTS  CreateTaskHandler[2J"
                ),
            ],
            "a relative hop is dropped and a label cannot carry control sequences"
        );
    }

    #[test]
    fn a_hop_on_the_second_line_is_not_taken_for_the_root() {
        let at = locate("/a.go:1\n/b.go:2\t/b\tB\n").unwrap();
        assert_eq!(at.root, None);
        assert!(hops("/a.go:1\n/repo\n").is_empty(), "no tab, no hop");
    }

    #[test]
    fn an_answer_that_names_no_place_is_refused() {
        assert!(locate("").is_err());
        assert!(locate("  \n \n").is_err());
        let relative = locate("internal/a.go:4").unwrap_err();
        assert!(relative.contains("not an absolute path"), "{relative}");
    }

    #[test]
    fn a_command_is_split_like_an_editor_and_never_through_a_shell() {
        assert_eq!(
            argv("~/bin/find-source --fast", Some("/home/me")),
            Some((
                "/home/me/bin/find-source".to_string(),
                vec!["--fast".to_string()]
            ))
        );
        assert_eq!(
            argv("resolver $(rm -rf x); y", None),
            Some((
                "resolver".to_string(),
                vec!["$(rm".into(), "-rf".into(), "x);".into(), "y".into()]
            )),
            "words, not a script"
        );
        assert_eq!(argv("   ", None), None);
    }
}
