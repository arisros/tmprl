# Architecture

> **Read this first.** This document mixes built code with design that is not written yet,
> and every section says which it is. §§2 to 9 are implemented and tested, with two
> exceptions marked where they occur: macros and headless mode in §4, and
> the query-driven batch at the end of §9. Those are written down in advance so the shape is
> agreed before there is code sitting on top of it. [ROADMAP.md](ROADMAP.md) says when.
>
> | Marker | Meaning |
> |---|---|
> | **`BUILT`** | Exists in the repository and is tested |
> | **`PLANNED`** | Designed, not implemented |

This document explains how `tmprl` is meant to be put together and, more importantly, *why*.
If you are here to change something, read the [Design rules](#10-design-rules) first,
most of the structure exists to protect those four rules. To find where something lives,
the [code map](#where-things-live) lists every file.

---

## 1. The problem shape

A Temporal UI is not a CRUD app. Three properties drive the entire design:

**It is a viewer for an append-only log.** A workflow's history only ever grows. Histories
routinely reach tens of thousands of events, and pathological ones reach millions. Anything
that materialises a whole history into a list of rendered rows will fall over.

**Almost every read is a network call, and some of them block for a minute.** Temporal's
`GetWorkflowExecutionHistory` with `wait_new_event: true` is a *long poll*, it deliberately
does not return until a new event arrives. That is the mechanism behind follow mode, and it
means "fetch data" and "draw a frame" can never be the same thread of control.

**The interesting structure is implicit.** The wire format is a flat list of events. The
thing a human wants to see, "activity `ChargeCard` was scheduled, started, failed, retried
three times, then succeeded 40s later", is spread across seven events linked only by integer
back-references. Reconstructing that is the single hardest part of the port, and it is pure
logic that deserves to be tested without a server anywhere in sight.

---

## 2. The four crates · BUILT

```
┌──────────────────────────────────────────────────────────────────┐
│  tmprl-tui      ratatui. Input handling and drawing.             │
│                 Render is a pure function of &App.               │
├──────────────────────────────────────────────────────────────────┤
│  tmprl-ui       The vim window tree. Splits, tabs, focus.        │
│                 No ratatui types, just rectangles and a tree.   │
├──────────────────────────────────────────────────────────────────┤
│  tmprl-core     Domain logic. History normalisation, visibility  │
│                 queries, the command registry, the keymap.       │
│                 Pure and synchronous. No IO, no async.           │
├──────────────────────────────────────────────────────────────────┤
│  tmprl-client   All network IO. gRPC, TLS, profiles, codec.      │
│                 Knows nothing about the UI.                      │
└──────────────────────────────────────────────────────────────────┘
```

Dependencies point strictly downward. The split is not decoration, it is what makes the
project testable:

| Crate | Status | How it is tested | Tests |
|---|---|---|---|
| `tmprl-client` | built | Integration tests against `temporal server start-dev`, and the codec client against a real socket | 102 |
| `tmprl-core` | built | Plain unit tests. No server, no terminal, no async runtime. | 575 |
| `tmprl-tui` | built | Rendered into ratatui's `TestBackend` and asserted on | 644 |
| `tmprl-ui` | built | Plain unit tests over the layout tree | 47 |

That `tmprl-core` carries the most tests while needing the least to run them is the
arrangement working as intended.

Every pane on screen is a leaf of `tmprl-ui`'s tree. See §7.

The bulk of the difficult logic lives in `tmprl-core`, the layer that needs *nothing* to
test, no server, no terminal, no async runtime.

`tmprl-client` depends on `tmprl-core`. The domain types that carry logic, execution
status, a workflow row, the paged list, live in `tmprl-core`, and `tmprl-client` maps
protobuf into them. That way the ordering, deduplication and cursor-anchoring rules are
tested with no server in sight, and the generated types still stop at the client boundary.

### Why `tmprl-client` exists at all

`temporalio-client` moved its public surface between every pre-1.0 release. Rather than
scatter `temporalio_*` types through the UI, every RPC goes through a wrapper here. A version
bump then breaks one crate, loudly, in one place, instead of breaking forty call sites.

Two things we deliberately do *not* implement:

- **Profile loading.** `ClientOptions::load_from_config()` is Temporal's own loader. It reads
  `~/.config/temporalio/temporal.toml`, layers the `TEMPORAL_*` environment variables over it,
  and resolves TLS certificate files off disk. Writing our own would only drift from what the
  `temporal` CLI does, and "tmprl connects differently from the CLI" is a bug we would rather
  not be able to have.
- **Retries.** The client applies its own retry policy beneath the raw service traits.

One thing we *do* have to fix at this boundary: Temporal's `envconfig::ConfigError` boxes a
bare `dyn Error`, which is not `Sync`. That makes it unusable across `anyhow` and tokio task
boundaries. `ConnectError` flattens it to a string so that everything above this crate gets a
`Send + Sync` error.

### Where things live

Every file opens with a `//!` line saying what it is; this is those lines, gathered.

**`tmprl-core`**, pure logic, no IO:

| File | |
|---|---|
| `history.rs` | the event log folded into groups: an activity is one row, not three |
| `outline.rs` | the collapsible, virtualised view over those groups |
| `pending.rs` | what a run is doing *now*: the retry the history has no event for yet |
| `info.rs` | a workflow's own state from `DescribeWorkflowExecution`, laid out as the info card |
| `timeline.rs` | the time axis behind the timeline view, idle gaps folded |
| `diff.rs` | two histories side by side: which steps match, and how the matched ones differ |
| `fields.rs` | two payloads compared field by field, ids and times that differ in every run set apart |
| `workflow.rs` | the workflow list: rows, paging, ordering, counts |
| `query.rs`, `search.rs` | visibility query strings; `/` over what is on screen |
| `filter.rs`, `complete.rs` | the clauses a filter is built from, and completing the one being typed |
| `schedule.rs`, `timerange.rs` | schedules, and the time window a backfill runs over |
| `mutation.rs` | the actions that change a cluster, and their confirmations |
| `interaction.rs` | workflow queries: the handlers a workflow lists, and the fallback when it cannot |
| `payload.rs` | payloads: bytes plus the metadata saying how to read them |
| `command.rs` | **the command registry: every action tmprl can take, by id** |
| `key.rs`, `keymap.rs`, `mode.rs` | keys, the default bindings, modes |
| `picker.rs`, `fuzzy.rs`, `form.rs`, `jumplist.rs` | the pickers, their matching, multi-field input, `<C-o>` |
| `line.rs` | one editable line and its history: the prompts, `:` and the query bar |
| `config.rs`, `clock.rs`, `loadable.rs` | config parsing, wall-clock rendering, four-state remote data |
| `fault.rs` | a failed request: the call, the gRPC code, the server's message, and what to try |
| `theme.rs` | colour depth from the environment, `theme.toml`, hex to the nearest of 16 |
| `dashboard/` | the dashboard: `layout`, `source` (requests and the items made from them), `board`, `compose` (the adaptive layout), `histogram` (a chart's time axis), `pacer` (when to ask again), `parse` (`dashboard.toml`) |
| `taskqueue.rs` | a task queue's health: backlog, its age, who is polling |
| `worker.rs` | who runs a workflow: the SDK and its language, the last worker and its build, from the history |
| `source.rs` | `gf`: what a source resolver is told about an event, and how its answer is read |
| `links.rs` | `gl`: a link resolver's answer read as workflow ids and labels, with control characters dropped |
| `locate.rs` | `gf` with no resolver: the frames of a Go, Java, Node, Python or .NET stack trace, matched to repository files by the tail of their path |
| `lsp.rs` | `gf`'s language servers: which one a repository's top files call for, the JSON-RPC framing, and the `workspace/symbol` and `textDocument/references` requests and replies. The process itself is `tmprl-tui`'s `app/finder.rs` |
| `named.rs` | `gf` with no resolver and no trace: an activity or workflow's registered name, followed through the identifier that holds it and the registration to the function that defines it |
| `syntax.rs` | a line of pretty JSON cut into keys, strings, numbers, literals and punctuation for the payload pane |

**`tmprl-client`**, all network IO: `conn.rs` connects; `ops/` has one file per area of the
API (`workflow`, `history`, `schedule`, `namespace`, `mutate`, `codec`, `describe`,
`attributes`, `taskqueue`, `query`).
`ops/history.rs` is where protobuf events become `tmprl-core` events, `ops/describe.rs`
reads the mutable state they cannot carry, the workflow's own info and the activities still
being retried, and
`ops/attributes.rs` asks the cluster what can be filtered on at all.

**`tmprl-ui`**, the window tree: `tree.rs` (one tab's splits), `tabs.rs`, and `tracks.rs`
(a strip cut into fixed and weighted spans). Despite the name it
draws nothing; it is rectangles and focus, and `tmprl-tui` draws into them.

**`tmprl-tui`**, the application (the package is named `tmprl`, it is the binary):

| Path | |
|---|---|
| `main.rs`, `event.rs` | startup, and the event loop that feeds `App::handle` |
| `cli.rs` | the command line, parsed by a pure function into what `main` should do |
| `app/mod.rs` | **the state, `App::handle` (every message) and `App::run` (every command)** |
| `app/*.rs` | what the commands do, one file per concern; `app/mod.rs` lists them |
| `view.rs` | what one pane owns: its screen, cursor, loaded data |
| `ui/*.rs` | drawing, one file per screen or overlay; pure functions of `&App` |
| `app/tests/`, `ui/tests/` | behaviour and rendering tests, one file per concern, shared fixtures in `mod.rs` |
| `config.rs`, `keys.rs`, `clipboard.rs` | files on disk, key conversion, yank |
| `theme.rs` | the palette as styles, built once for the terminal's colour depth and held on `App` |

`scripts/check-docs.sh`, run by CI, fails when a file has no `//!` header or is missing from
this map. To follow one behaviour end to end: find its id in `command.rs`, its `Action` arm in
`App::run`, the method it calls in `app/`, and the `ui/` file that draws the result.

---

## 3. Control flow · BUILT

The application is Elm-shaped: a single reducer over a single state value, with all IO
pushed to the edges.

```
      ┌─ crossterm EventStream ──┐
      │                          │
      ├─ backend mpsc::Receiver ─┼──►  tokio::select!
      │                          │           │
      └─ tick interval ──────────┘           ▼
                                     App::handle(Msg)
                                       │             │
                          spawn(task) ─┘             └─► dirty? → render(&App)
                               │
                               └──────────────► backend tx ──┐
                                                             │
                                          (loops back in as a Msg)
```

### The rule that everything else follows from

> **`App::handle` is synchronous and never awaits.**

A keystroke is handled by mutating state and, if data is needed, *spawning* a task. The task
sends its result back as another message. Nothing in the input path can block on the network,
so no RPC (including a 60-second long poll) can freeze the UI.

Follow mode is where that stops being hypothetical. `GetWorkflowExecutionHistory` with
`wait_new_event: true` does not return until the workflow does something, so tailing is a task
that spends most of its life parked inside a single RPC, pushing batches of events back as
messages. The reducer never waits on it; it only starts it, and aborts it when following stops
or the screen is left. Aborting matters, a poll left running holds a request open and keeps
feeding a view that has moved on.

A profile switch replaces the connection under every task still out. Each task reports through
an `Outbox` that stamps its reply with the connection's epoch, and the reducer drops a reply
from an older one. A mutation's reply is the exception: it still happened on the old cluster,
so it is audited against the profile and address it was sent to.

The corollary is that **every piece of remote data is explicitly four-state**:

```rust
enum Loadable<T> {
    NotAsked,
    Loading,
    Loaded(T, Instant),   // with the time it was fetched, for staleness display
    Failed(Fault),        // the call, the gRPC code, the server's own message
}
```

Panes render all four. There is no code path where a view waits for data, because there is no
way to express waiting, only a way to express "not here yet", which draws a skeleton.

A failure crosses the task boundary as a `Fault`, not a string. The code is what lets the
interface tell "the server did not answer" from "the server said no", which want different
things from the reader, and it is why a namespace-scoped key is recognised by
`PermissionDenied` rather than by the wording of the refusal. Every note the status line shows
is also kept, with its `Fault` when it had one, and `:messages` lists them.

### Frame pacing

Rendering is dirty-flag driven: a frame is drawn only when a message actually changed
something. A 1 Hz tick keeps relative timestamps honest. This is not micro-optimisation: the
expected deployment is a TUI over SSH inside tmux, where every redraw is bytes on a wire.

This section used to promise *adaptive pacing*, faster while streaming, slower when idle,
"with follow mode in M2, where there will finally be something to animate". Follow mode is
built, and adaptive pacing turned out to be unnecessary. A batch of tailed events arrives as
an ordinary message, which marks the frame dirty and draws it; when nothing is happening no
message arrives and nothing is drawn. The dirty flag *is* the adaptive pacing. Adding a
second mechanism would have meant drawing on a timer rather than on a change, which is
strictly more bytes on the wire for the same picture.

---

## 4. The command registry · BUILT

Every user-visible action is registered exactly once:

```rust
Command {
    id:    "workflow.terminate",
    title: "Terminate this workflow",
    group: "Mutate",
    action: Action::TerminateWorkflow,
}
```

`App::run(id, count)` is the one place an `Action` is carried out, an exhaustive `match`. A
command takes a count and nothing else: there are no arguments yet, so anything a command
needs beyond the cursor it asks for in a prompt, a form, or the fields of its confirmation.

Four features resolve through that one table today:

1. **Key bindings**: `keys.toml` maps a chord to a command id
2. **The `:` command line and the command picker**: resolve a typed name to a command id
3. **The which-key popup**: enumerates commands reachable from the current prefix
4. **The `?` overlay**: lists every command with the keys bound to it

Two more are designed to and not written:

5. **Macro replay** · planned: a macro is a recorded list of command ids
6. **Headless mode** · planned: `tmprl --exec workflow.terminate --id=…` for scripting, which
   is also what forces commands to grow arguments

This is the highest-leverage decision in the codebase. The alternative, a `match` on
`KeyEvent` in the input handler, makes each of those features a separate, divergent
implementation, and makes remapping impossible. Here, adding a command gets you all of them
for free, and macros will be portable text rather than replayed keystrokes.

It also means the answer to "what can this program do?" is a list you can print, rather than
something you infer from reading the input handler.

---

## 5. The workflow list · BUILT

The first screen that is a real port rather than a list of names, and the one that fixed the
assumptions the rest of the read path will inherit.

### The server does not sort, so we do

`ListWorkflowExecutions` returns rows in no defined order, and standard visibility rejects an
`ORDER BY` clause outright, the dev server answers `operation is not supported: 'ORDER BY'
clause`. Both facts are pinned by integration tests, so a future server that changes its mind
tells us.

Ordering is therefore the client's job. `WorkflowList` sorts newest-first on every append and
deduplicates by `(namespace, run_id)`:

- **Sorting on append, not once.** Pages arrive unordered, so a later page routinely contains
  rows that belong above rows already on screen.
- **Deduplicating on the pair, not the run id.** Run ids are unique per namespace, not across
  a fan-out. Deduplicating on the run id alone would silently drop a row.
- **Deduplicating at all.** A page is a snapshot of a set that is changing underneath it, so
  the same execution legitimately arrives twice. A table that lists a workflow twice makes an
  operator doubt the whole screen.

### The cursor is an identity, not an index

The list is live. Rows appear above the cursor while you are reading it, so a cursor stored
as a row index quietly ends up on a different workflow. The cursor is stored as the
`(namespace, run_id)` of the row it is on and re-found after every load.

### Stale replies are dropped, not painted

Every fetch carries a generation, bumped whenever the query or the scope changes. A reply
whose generation no longer matches is discarded. Without this, editing a query while a slow
request is in flight repaints the table with results for a query the user has already
abandoned, a race that shows up exactly when the cluster is slow, which is when it is least
welcome.

### The raw query is the interface

The visibility query is always on screen and always the literal string sent to the server.
Saved views fill it and leave it editable; the filter picker `AND`s a clause onto it and
leaves it editable too. Nothing holds a structured filter that renders down to a query the user cannot see
or correct, that abstraction is the most irritating thing about the web UI's filter bar, and
it is being deliberately rejected rather than ported.

The only query rewriting anywhere is what the RPCs demand: `CountWorkflowExecutions` does not
accept `ORDER BY` and needs its own `GROUP BY`, so `tmprl_core::query::count_query` strips and
appends those clauses. It skips quoted strings, so a workflow id containing the words `order
by` is not mistaken for a clause.

### Counts are one call

The header tallies come from a single `CountWorkflowExecutions ... GROUP BY ExecutionStatus`
rather than a call per status. The group values come back as `json/plain` Keyword payloads
holding a quoted status name. Grouped counts are approximate by Temporal's own documentation,
so the total is taken from the response's `count` field rather than summed from the groups.

### Fan-out is N requests on one channel

A `Conn` clone shares a single HTTP/2 channel, so listing several namespaces is one connection
and N concurrent streams. Each namespace pages independently and exhausts at a different
point, so the continuation token is per namespace rather than one token for the merged list.

### The dashboard · BUILT

One screen of panels over a scope: status counts, recent failures, the workflow types failing
most, the task queues in use, schedules. The model is `tmprl-core/src/dashboard/`,
`app/dashboard.rs` issues its requests and `ui/dashboard.rs` draws it. The layout is the
one `dashboard.toml` parses into, or the builtin one when the file is absent, empty or wrong.

- **A panel does not fetch.** It reads from a `Source`, and panels asking for the same thing
  share one. "Recent failures" and "failing types" are one `ListWorkflowExecutions` and
  cannot disagree, and a layout's request count is bounded by its distinct sources.
- **A tally of a sample is counted again.** One page of a long list names the types and
  queues that are there but miscounts them, so the board adds a count for each name it
  shows, at most `MAX_TALLIES`, the way it adds a describe for each queue. Until a count
  arrives the number is drawn as a tally, `~26`.
- **A failure is asked why, once.** Each listed workflow that failed, was terminated or was
  cancelled gets a `Source::Close`: `GetWorkflowExecutionHistory` filtered to the closing
  event, one small page however long the history. A closed run's last event cannot change,
  so the source `settles` and the pacer never asks again until `R`. At most `MAX_REASONS`.
- **Retries are found by asking each workflow.** An activity's attempt is not a search
  attribute, so a retrying panel reads a `Source::Workflows` like a list and the board adds
  a `Source::Pending`, one `DescribeWorkflowExecution`, for each of the first `scan` rows.
  A workflow that leaves that page is `dormant`: the timer skips it, so a board open all
  day does not keep describing what it once listed.
- **A histogram is a count per column.** Temporal has no count by time, so each stretch
  is a `Source::Bucket`, added by the board once `Board::advance` has told it the time.
  Edges sit on multiples of the step, not on now, so a stretch that has passed is the same
  source at every refresh; measured by close time it `settles` a minute after it ends and
  is counted once. The panel's own source is the count of the whole window.
- **The cursor is one list, moved over as a grid.** Every panel's items in order, so search,
  selection and `gg` / `G` work as on any list, and across a refresh the cursor is anchored
  to the item's key. `h` `j` `k` `l` do not walk that list: `Board::step` takes a heading and
  answers from the layout, which rows hold which panels and how wide, so it needs no
  terminal size and lives in core.
- **Every item opens what it stands for.** A status, a type or a queue becomes a visibility
  query, a `since` or `older` window compiled to the literal instants it means, and that text lands in
  the query bar like any other.
- **Adaptive is the builtin layout, less what is known to be empty.** `compose` is a pure
  function from what the four probe requests found to a `Layout`, the same type the config
  file parses into. The probes are the builtin layout's own sources, so adapting costs no
  request. "Not known yet" and "failed" keep a panel; only a loaded, empty answer collapses
  it, and a panel that has shown items is kept until `R`.
- **Refresh rides the tick.** The one-second `Msg::Tick` asks each dashboard in the current
  tab which of its sources are due; there is no timer task to leak. `Pacer` in
  `tmprl-core` decides, from the time of each source's last answer: one interval later,
  never while a request is out, doubling up to five minutes while it fails, and not at all
  once the server has refused it. A timed round does not bump the generation, so an answer
  slower than the interval still lands. Each request is wrapped in a timeout, because no
  RPC has a deadline yet and a request that never answered would never be asked again.
- **Queue health is a source the data asks for.** No panel names the queues it will list;
  they are found on the rows of running workflows. So when such rows arrive the board adds a
  `Source::Queue` for each queue listed, up to eight, and the reducer sends the requests
  for whatever sources appeared. Health is copied onto the queue's item, and survives the
  list under it being refreshed.
- **`dashboard.toml` is strict.** A key that does not exist, or that belongs to another kind
  of panel, sets the file aside: a misspelt `query` would otherwise show every workflow under
  a "failures" title.
- **Rows and panels are tracks.** `tmprl-ui`'s `tracks` cuts an area into fixed and weighted
  spans with a minimum, and drops the ones that do not fit from the end. The renderer starts
  the cut far enough along that the cursor's panel is one of those drawn. A weighted row
  whose panels have all answered is a `Track::Fit`, capped at what its tallest panel shows,
  so a row of two lines gives its share to a row of thirty.
- **A reply names its pane.** `Msg::Dashboard` carries the `ViewId` it was issued for as well
  as the generation, and is applied to that pane whether or not it is focused. A dashboard is
  the screen that gets left in a split, and the other replies, which are applied to whichever
  pane is focused, would paint it into the wrong window.

---

## 6. Reconstructing history · BUILT

This is the part that makes the difference between a port and a wrapper.

### What the server sends

A flat, ordered list of `HistoryEvent`. An activity that failed once and then succeeded
produces:

```
 5  ActivityTaskScheduled       activity_id="charge", type="ChargeCard"
 6  ActivityTaskStarted         scheduled_event_id=5, attempt=2,
                                last_failure="card declined"
 7  ActivityTaskCompleted       scheduled_event_id=5, started_event_id=6
```

Three rows. One thing happened.

> **Corrected.** This section previously showed the retry as a *second*
> `ActivityTaskScheduled` at event 8, with the later events back-referencing it. That is not
> what Temporal does. Retries are transparent: one scheduling event covers every attempt, and
> `ActivityTaskStarted` carries `attempt` ("starting at 1, the number of times this task has
> been attempted") together with `last_failure` ("the most recent failure details, if this
> task has previously failed and then been retried"). Both quotes are from the protobuf
> definitions. Grouping code written against the old sketch would have looked for a second
> scheduling event that never arrives, and would have reported every retried activity as one
> attempt.
>
> Confirmed against a real worker, not just the protobuf comments. An activity that failed
> twice and then succeeded produces exactly the three events above, `ActivityTaskScheduled`
> once, at event 5, with `ActivityTaskStarted` carrying `attempt=3`.

### What we build from it

**Stage 1: normalise · BUILT.** Each proto event becomes a `NormalizedEvent { id, time,
name, category, group, role, outcome, subject, attempt, failure, fields }` through a single
`match` over the attributes `oneof`, in `tmprl-client`. Sixty arms, one per event type.

That match is **exhaustive on purpose**. Temporal adds event types over time (Nexus and
worker-versioning events are recent additions). With a `_ => {}` arm, a new event type renders
as a blank row and nobody notices for months. Exhaustive, it is a compile error the moment we
bump the protos, which is exactly when we want to hear about it.

The grouping key is not uniform across the protocol, so each arm names the back-reference it
follows rather than sharing a guess:

| Family | Key |
|---|---|
| activities, workflow tasks, Nexus operations | `scheduled_event_id` |
| child and external workflows | `initiated_event_id` |
| timers | `started_event_id`, the id of the `TimerStarted` event |
| updates | `accepted_event_id` |
| the workflow itself | no key; one group per execution |

`workflow_task_completed_event_id` is on most of these too and is *not* the key. It points at
the workflow task that issued the command, so following it would file every activity, timer
and child workflow under the task that scheduled it.

**Stage 2: group · BUILT.** Normalised events are folded into groups in one forward pass,
in `tmprl-core`, where the rules are tested with hand-built events and no server. The three
rows above become one group with two attempts, a final outcome of `Completed`, and a duration.

Groups are keyed by the id of the event that opened them, because that is what every
back-reference in the protocol actually points at. Two properties are worth stating:

- **Interleaving is normal.** Several activities run at once and their events arrive
  interleaved, so a group is assembled by key, never by adjacency.
- **An orphan opens its own group.** A page that starts mid-run back-references events it does
  not contain. Dropping those would render the page empty and look like a bug in tmprl, so an
  unmatched event opens a partial group instead.

Groups are the unit of everything downstream:

- **Compact view**: one row per group
- **Timeline view** · BUILT: each group's events as dots on one axis, the web UI's layout, with
  idle stretches folded (`tmprl-core::timeline`)
- **Outline**: a collapsible tree of groups, for jumping around a long history
- **Diff** · BUILT: two histories aligned by group, via LCS, then steps that swapped places
  within a few rows (`tmprl-core::diff`). Two middles too large for an LCS table pair each step
  with the nearest one like it instead

**Stage 3: virtualise · BUILT.** Only the visible slice is ever turned into rendered rows.
Scrolling a 100k-event history moves an index; it does not rebuild a list.

`Outline` keeps one cumulative-offset table over the visible groups, rebuilt when the *shape*
changes (a group folded, plumbing toggled) and never while scrolling. A row lookup is then a
binary search over that table, so asking for row 84,102 costs the same as asking for row 0.
`len()` is the last entry in that table rather than a count of anything.

Two consequences that are easy to get wrong, both pinned by tests:

- **Folding shut from inside a group** would strand the cursor past the end, so `toggle`
  returns the row the group's own line now occupies and the cursor moves there.
- **The summary must not count what the outline hides.** Workflow tasks are folded away by
  default; reporting one as "running" in the header sends the reader hunting for a row that is
  not on screen.

Still planned: the minimap strip down the right edge showing failure density across the whole
history. `]f` and `[f` already jump between failures, which serves the same need with a key
rather than a picture.

---

## 7. The window model · BUILT

`tmprl-ui` holds a layout tree, not a fixed master-detail arrangement:

```rust
struct Tabs { tabs: Vec<Tree>, current: usize }

enum Node {
    Leaf(ViewId),
    Split { axis: Axis, children: Vec<Node>, weights: Vec<u16> },
}
```

The crate has no dependencies at all, not even ratatui. A layout is a tree and some
arithmetic, and keeping the terminal out of it is what lets the rules be tested as plain
functions: where focus goes on `<C-w>l`, what a split's siblings inherit when one closes,
what happens at a terminal size too small to show everything.

Four decisions worth recording, each pinned by a test:

- **`Axis` is named for what you see**: `Columns` and `Rows`, not "horizontal" and "vertical".
  vim's `:split` is called horizontal and stacks windows *vertically*; that ambiguity is
  exactly how transposed layouts get written.
- **Sizes are weights, not cells.** A layout keeps its proportions when the terminal is
  resized, so an arrangement the reader set up is not scrambled by a window drag.
- **Focus moves geometrically.** The window to the right is the one that *looks* right, which
  is not always a sibling; candidates must share rows with the current window, so `<C-w>j` in
  a tall pane does not jump to something in another column that happens to sit lower.
- **Same-axis splits flatten.** Nested same-axis splits look identical on screen but make
  focus movement step through invisible levels. Flattening preserves the proportions rather
  than evening them up, `:vsplit` twice gives one half and two quarters in vim too, and
  `<C-w>=` is a separate decision.

Splits and tabs behave like vim's, with vim's bindings, so they feel right to anyone with vim
in their fingers.

**Diff is a screen, not two splits.** The first design compared two runs in a vertical split
with linked scrolling. Two panes would have had to agree on a cursor, folds, the timeline and
blank rows for the steps one side lacks, each with a card and a payload pane taking its width.
One pane with two columns has one cursor and rows that always line up; the price is that `gf`,
`!` and the payload yanks are one `Enter` away, in the history of either run.

### Wiring it in

The application used to hold one cursor and one history, which is what made a second pane
impossible rather than merely unwritten. Everything a window owns now lives in a `View`,
screen, cursor, query, scope, history, follow task, paging tokens, payload pane, and
everything belonging to the session stays on `App`: the mode, the keymap, the prompt, the
form, the note line, the codec cache. There is one keyboard and one status line however many panes are
open, and one decode cache is right because the same payload in two panes should cost one
round trip.

The focused pane's `View` is held directly on `App` and the others wait in a map; moving focus
swaps between the two. That is what lets the whole reducer keep saying `self.view` without a
lookup that could fail.

Three things can own the keyboard, and they are checked in this order: a confirmation, a
prompt, then a form. A confirmation outranks the rest because a pending change to a cluster
must not be reachable around; a form outranks the keymap because inside a field `j` is the
letter, not a cursor move.

```mermaid
flowchart LR
    K[key] --> C{confirm?}
    C -->|yes| CK[confirm_key]
    C -->|no| P{prompt?}
    P -->|yes| PK[prompt_key]
    P -->|no| F{form?}
    F -->|yes| FK[form_key]
    F -->|no| KM[keymap resolve]
```

Editing a form lives in `tmprl-core`, not the renderer: field movement, validation and which
field is missing are all decidable without knowing the terminal size, so they are unit-tested
without one.

Two consequences worth stating:

- **`generation` is per pane.** Two panes fetching at once must not invalidate each other's
  replies, which one shared counter would do.
- **`View` has a `Drop` that aborts its follow task.** Closing a window must not leave a long
  poll running against a pane that no longer exists.

A split forks the pane's *navigation* (screen, scope, query, which workflow) but none of its
loaded data. Splitting is almost always "show me this again so I can take one of them
somewhere else", and landing back at the namespace list would make the diff case two
navigations instead of one keystroke.

---

## 8. Payloads and the codec server · BUILT

Temporal payloads are opaque bytes plus metadata. When a cluster uses a codec server, they are
also encrypted, and decoding requires an HTTP round trip to a service the user runs.

### Rendering · BUILT

The encoding string in a payload's metadata decides everything, and deciding is pure, so it
lives in `tmprl-core` and is tested without a server:

| Encoding | Shown as |
|---|---|
| `json/plain`, `json/protobuf` | pretty-printed text |
| `text/plain` | text |
| `binary/null` | `null`, distinct from an empty string, which is a value |
| `binary/encrypted` | a `🔒` badge and a byte count |
| anything else | encoding name and byte count, **not** decoded |

That last row is the one worth defending. A payload from a custom converter can be arbitrary
bytes, and optimistically decoding those as UTF-8 is how a terminal fills with control
characters. The same applies when a payload *claims* `json/plain` but is not valid UTF-8: the
declaration is wrong, so it is not trusted enough to print. A value that is valid UTF-8 but
not valid JSON is shown raw rather than rejected, seeing the bytes beats being told they were
unparseable.

`K` opens the pane on the focused row. For a group it gathers the input from the event that
opened the group and the result from the event that closed it, because those are two different
events and showing only the row you happen to be on would hide one of them.

`!` filters that same set through an external command. What goes down the pipe is a JSON
object keyed by payload label rather than a single value, a row carries more than one, so
piping "the payload" would have to pick one arbitrarily. Keyed, `jq .result` picks it
explicitly. The command runs through a shell so that pipelines work, on a spawned task so that
a slow filter cannot freeze a keystroke, and its output arrives as an ordinary message.

### Decoding · BUILT

Decoding is:

- **lazy**: only payloads currently on screen are decoded, never a whole history
- **cached** by payload hash
- **non-blocking**: an encoded value renders immediately with a `🔒` badge and is replaced in
  place when the decode resolves, following the same `Loadable` pattern as everything else

The wire contract is Temporal's: `POST {endpoint}/decode`, proto3-JSON `Payloads` in the body,
`X-Namespace` header, optional `Authorization`. The endpoint comes from `config.toml`.

**proto3-JSON is the trap.** Every `bytes` field is base64, the payload data *and each
metadata value*. Sending `metadata.encoding` as the plain string `binary/encrypted` produces a
body that looks right to a reader and is wrong on the wire: a conforming server base64-decodes
it, gets nonsense, and refuses the payload. Unit tests assert the shape; a second set runs the
client against a real socket and asserts what the server actually receives, because a shape
assertion can agree with itself while the wire is still wrong.

A decoded payload is swapped into the history *in place* rather than kept in a cache the views
consult. That way the pane, `!` piping and yanking all read the plaintext without knowing a
codec exists, and it is why the swap runs again after each history page, a later page can
carry a value already decoded from an earlier one.

Verified against Temporal's own `converter.NewPayloadCodecHTTPHandler`, the reference
implementation of this contract, with a worker whose data converter genuinely encrypts. That
matters more than it sounds: testing a client against one's own reading of a spec proves only
that the reading is self-consistent. A history carrying four `binary/encrypted` payloads shows
the badge with no endpoint set, and their plaintext once one is. `!` piping then works on the
decoded values without knowing a codec was involved, which is the in-place swap doing its job.

Two failure modes are refused rather than guessed around:

- **A short response.** The server must return as many payloads as it was given, in order.
  Pairing two sent with one returned would show one value's plaintext under another's label.
- **No credential of our own.** `Authorization` is sent only when `config.toml` sets it. A
  codec server is a service the user runs, and forwarding a credential they did not configure
  would be a surprise.

---

## 9. Mutations · BUILT (single workflows, and a batch over selected rows)

`tmprl` can terminate a workflow, or every workflow in a selection of rows. The safety design
is deliberate:

- Every destructive action routes through **one** confirmation modal.
- That modal shows **the equivalent `temporal` CLI command**. This teaches the CLI, makes the
  action auditable at a glance, and gives the user a way to run it elsewhere if they would
  rather not trust the TUI.
- A destructive batch requires typing the number of rows it covers.
- Every mutation appends to `~/.local/state/tmprl/audit.jsonl`.

Built: **cancel, terminate, signal, delete, reset and update** on one workflow, and all but
reset over a `V` selection, one request per row. Signal and update send a name and no input
yet.

Two of those need more than an execution id, and that shapes where they live:

- **Reset** needs an event to go back to, and Temporal only accepts a *completed workflow
  task*: the point where the workflow's state is well defined. Those are exactly the rows the
  outline folds away as plumbing, so "reset to here" resolves backwards to the nearest valid
  point and the confirmation shows the id it landed on. The target moves, but never silently.
- **Update** waits for the workflow's answer rather than for acceptance, so the reported
  result is the outcome. An update that is accepted and then *rejected by the workflow* is
  reported as a failure, not as a success that quietly did nothing.

The rendered command has to be *right*, because someone will copy it and run it. The flags are
checked against `temporal workflow --help` rather than remembered, and values are shell-quoted:
a workflow id containing a space or a `;` must not turn into two commands. That quoting is
tested, not assumed.

Delete is the one action that asks for more than a keypress, it destroys the history itself,
not just the run, so it wants the word `delete` typed. Everything else is one confirmation, as
above. While a confirmation is up it owns every key, so nothing bound elsewhere can fire
underneath it.

Every request carries a fresh `request_id` and an `identity` of `tmprl@$USER`. The identity is
recorded on the resulting event; the request id makes a retried call idempotent rather than
doubled, and `ResetWorkflowExecution` **rejects a request without one**. A workflow terminated from here says so in its own history rather than appearing to
have stopped on its own.

The audit log is appended to, never rewritten, and **failures go in too**, the question it
answers is what was *attempted*. A failed write to it is surfaced rather than swallowed,
because that log is the record that an irreversible thing happened.

### Larger batches · PLANNED

Two things are designed and not built:

- **A batch over a query**, Temporal's server-side batch API. It will show a
  `CountWorkflowExecutions` dry run first, how many workflows the query matches, and require
  typing that count to proceed.
- **Staging through the quickfix list**: select workflows in the table, `<C-q>` to stage them,
  then run an operation over the staged set. Staging is a visible, editable list rather than
  an invisible selection, because "which 4,000 workflows am I about to terminate?" should be a
  question with an answer on screen.

---

## 10. Design rules

Four rules, in priority order. Most of the structure above exists to enforce them.

1. **Nothing blocks the input path.** `App::handle` is sync. If you need data, spawn and let the
   result arrive as a message. If you find yourself wanting `.await` in a reducer, the state
   machine is missing a state.
2. **Domain logic stays out of the render path.** If it can be computed without knowing the
   terminal size, it belongs in `tmprl-core` where it can be unit tested.
3. **New behaviour is a `Command`, not a key handler.** Anything else silently loses
   remappability, the palette, macros and headless mode.
4. **Exhaustive matches over protocol enums.** No `_ => {}` over Temporal event types. We want
   the compiler to tell us when Temporal adds something.

---

## 11. Things that will bite you · BUILT

Collected because each one cost real time to discover.

| | |
|---|---|
| **`protoc` is not a build requirement** | `temporalio-protos` compiles protos from source, with `protox` because the `vendored-protox` feature is on. Dropping the feature brings back a `protoc` failure inside a build script, which reads like a network error but isn't. |
| **Raw services hang off `Connection`, not `Client`** | `client.connection().workflow_service()`. There are same-named methods on `TemporalServiceClient` too, which makes the error message misleading. |
| **Protos are in `temporalio-common`** | `temporalio_common::protos::temporal::api::*::v1`, requiring a direct dependency on `temporalio-common`. Not `temporal-sdk-core-protos`, which is a different, older crate. |
| **`ConfigError` is not `Sync`** | It boxes a bare `dyn Error`. Flatten it at the crate boundary or it poisons every `anyhow` signature above it. |
| **`wait_new_event: true` blocks** | Correct in follow mode, a hang anywhere else. Any test touching history must pass `false`. |
| **Timestamps are `prost_wkt_types`** | Not `prost_types`. The generated protos use `prost_wkt_types::Timestamp` and nothing re-exports it, so reading a `start_time` needs a direct `prost-wkt-types` dependency. The compiler's "expected `prost_wkt_types::pbtime::Timestamp`" is the only clue. |
| **`ListWorkflowExecutions` is unordered** | And standard visibility rejects `ORDER BY`, `operation is not supported: 'ORDER BY' clause`. Sorting is the client's job; see §5. |
| **`GROUP BY` returns payloads** | An `AggregationGroup`'s `group_values` are `Payload`s, not strings: `json/plain`, type `Keyword`, data `"Running"` *with* the quotes. |
| **A count groups by status only** | `GROUP BY WorkflowType` is refused. Counting by type or task queue is one `CountWorkflowExecutions` per name, which is why the dashboard caps how many it asks for. |
| **Grouped counts are approximate** | Temporal documents this. Sum the groups and you understate the total, so read `response.count` for the total instead. |
| **`TEMPORAL_ADDRESS` overrides every profile** | Temporal's loader layers `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` over whichever profile is loaded, so with one exported, switching profile reaches the same cluster under another name. The switch says so in its note; `env = false` in that profile's `[profile.<name>]` turns the layering off. |
| **Debug info does not fit** | 228 crates, and `temporalio-protos` dominates. `[profile.dev] debug = false`; use `--profile dbg` when you actually need a debugger. |
| **The note is empty inside `apply`** | `App::handle` takes the note before applying a message and puts it back only if nothing set a new one, so code in a message arm that reads `self.note` to extend it finds `None`. Keep what to say somewhere of its own, as `View::follow_on_load` does for a reset. |
| **A reset fails a workflow task on purpose** | The new run's history has a `WorkflowTaskFailed` with cause `ResetWorkflow` at the reset point. Mapped as a failure it counts on the workflow bar and stops `]f`, so it is mapped `Canceled`, and it carries `baseRunId` for the `reset from` line. |
| **`--reapply-exclude` repeats, it does not split** | `--reapply-exclude Signal --reapply-exclude Update` is what the web UI's two ticked boxes send; `Signal,Update` is refused, and `All` adds every exclude type the server knows, more than the two boxes. |
| **`App::run` clamps the cursor after every action** | A row set before its history has loaded, as `<C-o>` sets it, met zero rows and became 0. `clamp_cursor` leaves a history's cursor alone until the history has rows; the first page clamps it. |
