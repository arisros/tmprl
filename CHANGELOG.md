# Changelog

## 0.8.0 — 2026-12-28

- **Activities only**: `zo` on a history hides timers, children, markers and everything else that is not an activity, on the timeline and the outline, and keeps the workflow's own row. An `ACTIVITIES` badge shows while it is on, and `]f` / `[f` still reach a failure it hides. New command `history.activities`.
- **Compare two runs, step by step**: `<leader>d` on a workflow lists the completed runs of its type, and picking one puts both in two columns with the cursor on the first step that differs. `~` marks a step whose outcome, attempts, error or time is different, `+` one that only this side ran. `h` and `l` choose a side, `Enter` opens that step in its history and `<C-o>` comes back. New command `workflow.diff`.
- **Move through a comparison by its differences**: `]c` and `[c` go to the next and the previous one, with a stretch of steps only one run has counted once, and `zd` hides the steps that are the same. New commands `diff.next-change`, `diff.prev-change` and `diff.only-changes`.
- **Compare with an earlier run or any workflow**: `<leader>d` lists other runs of the same workflow id first, such as the one a reset replaced, and typing an id that is not listed looks it up on the server.
- **A comparison shows which fields differ**: below the two runs, the input and result of the step under the cursor are compared field by field, `- consignee.postcode = "46001"` over `+ consignee.postcode = "00000"`, decoded first when they are encrypted. Ids and times that differ in every run are listed apart, the workflow's own input and result are the first row, and `K` closes the pane.
- **The info card shows an activity's last heartbeat**: a running activity that sends heartbeats reads `heartbeat 5s ago`, so a long one that is working looks different from one that went silent. The age is as of the last read, and says how old that read is when you are not following with `F`.
- **The info card shows the timer a workflow sleeps on**: `timer 12 · fires in 3h 12m · set for 1d`, where it used to say nothing was pending, so a workflow waiting on purpose no longer looks stuck. With several open it names the next to fire and counts the rest. The server does not list timers, so they are read from the history, and the card says they are unknown until all of it is loaded.
- **The info card shows how an activity retries**: a retrying activity reads `backoff 2s ×2, max 1m` beside its attempt, so you can tell whether the next try is seconds or an hour away. A running one shows its heartbeat against the timeout, `heartbeat 5s ago (timeout 30s)`, or `no heartbeat yet`. Both come from the server's own reply, and an older server that does not send them shows neither.
- **Fix**: a timer shorter than a second read `startToFireTimeout 0s`, and a longer one lost its fraction. It now reads `0.5s` or `1.25s`.

## 0.7.0 — 2026-12-11

- **`gl` follows links Temporal does not record**: when a workflow starts another from an activity or through a queue, `gl` asks the program `[links] command` names which workflows the row points to, with the payloads decoded, and opens the one it prints or a picker over several. `<C-o>` comes back.
- **A history opens with everything on screen**: the timeline, the info card and the payload pane are shown from the start. `<leader>G`, `gi` and `K` still turn each one off, and it stays off for the next history.
- **The workflow list previews the row under the cursor**: from 110 columns a pane on the right shows its status, timing, history size, lineage, search attributes and memo, from the list reply alone, so moving the cursor costs no request. `gi` hides it.
- **The keys to start from are easy to spot**: `?`, `Space` and `:` sit on the statusline as key caps in the accent colour, and the `gi` hints name their key the same way.
- **Every mutation has one dialog, like reset's**: terminate's reason, the signal or update name, the backfill window and the word a delete costs are fields of the dialog instead of a prompt before it, with `Tab` between them, the buttons, the equivalent command and a red field saying what is missing. The new schedule form is drawn the same way.
- **Reset is one form, as in the web UI**: `<leader>mr` opens the reason, Exclude Signals and Exclude Updates (both ticked) and the Reset and Cancel buttons in one dialog, with the equivalent `temporal` command following every change. Signals and updates that came after the reset point are no longer reapplied unless you untick them.
- **A reset says where it went**: when it lands, tmprl opens the new run and follows it, and the note names the new run. The workflow bar marks **↺ RESET RUN** and **↺ WAS RESET**, the info card names the run on the other end, and the workflow task a reset fails no longer counts as a failure.
- **The workflow bar catches up when a followed workflow closes**: its status no longer reads Running after the run has finished.
- **Security fixes in the TLS stack and JSON parsing**: rustls, rustls-webpki, serde_json, tokio and url are updated past published advisories, including a TLS key exchange downgrade, acceptance of distrusted intermediate certificates, and a stack overflow on deeply nested JSON from the server.
- **Fix**: `<C-o>` back to a history after `gl`, `gc`, `gp` or any other jump landed on its first row instead of the row it left. It now comes back to that row.

## 0.6.0 — 2026-11-21

- **`gf` finds an activity by its name**: with no resolver and no stack trace, such as a Go
  error returned rather than panicked, `gf` looks up the activity or workflow's registered
  name, follows the constant that holds it and the registration to the function, and opens
  that, with every other place in the picker.
- **`gf` asks the language server**: the repository's own server (`gopls`,
  `typescript-language-server`, `pyright`, `jdtls`, `csharp-ls`), when it is installed,
  confirms where the function is defined and where the name is used.
- **`[source] roots`, `builtin`, `lsp` and `[source.servers]`**: `roots` lists the
  repositories `gf` searches with no resolver, the one tmprl runs in by default;
  `builtin = false` keeps `gf` to the resolver alone; `lsp = false` starts no language
  server; `[source.servers]` gives a language another server command.
- **`gf` works with no resolver on a failure**: with no `[source] command`, or when the
  resolver fails, `gf` follows the failure's stack trace (Go, Java, Node, Python, .NET),
  skips the SDK's and the runtime's frames, and opens the line that threw in the repository
  tmprl runs in, with every other frame of yours in the picker.
- **Fix**: a workflow that finished after the list loaded stayed `Running` on the list, even
  after opening it showed `Completed`. Opening a workflow now corrects its row, and the info
  card asks for pollers only when the workflow really runs.
- **A refused connect says so**: an expired or wrong API key or token now reads as the
  server's own message, such as `Jwt is expired (Unauthenticated)`, with a hint to renew the
  credentials, instead of a status dump and "Is a server reachable?".

## 0.5.0 — 2026-11-19

- **Payloads read like `jq -C`**: keys, strings, numbers and `true` / `false` / `null` each
  in their own colour, punctuation faint. In the history the category recedes so the
  activity's name stands out, and on the info card each thing the workflow waits on shows its
  state: `●` running, `○` not yet picked up, `↻` retrying, `‖` paused, with the name bold in
  that colour and its age and attempts dim. All from the existing theme slots, so
  `theme.toml` still sets them.
- **The info card says who runs the workflow**: the SDK's language, name and version, the
  last worker to complete a workflow task and its build id, and, while it runs, the workers
  polling its task queue, in red when none is. The language is drawn in its own colour, and
  carries its Nerd Font glyph on the card and in the workflow bar in Ghostty, WezTerm and
  kitty, which ship the symbols, and elsewhere with `[display] icons = true`; `false` turns
  it off.
- **A header that says where you are**: ` tmprl▌  PROD  RO  address › namespace › screen`,
  the brand ending in the logo's pink cursor. The profile is a filled pill in its `accent`, and a profile without one is coloured from
  its name: red for `prod`, yellow for `uat` / `sit` / `staging`, green for `dev`, `local`
  or a local address. Read-only is a grey pill of its own. The profile pill is the one thing
  a narrow terminal never drops.
- **The logo in the terminal**: drawn while tmprl connects, beside the error when it
  cannot, and on an empty namespace with the command that starts a first workflow. The help
  overlay is titled with the version.
- **A workflow bar on every history**: status, type, id, task queue (when it differs from
  the type), how long it has run, failures, open groups and the event count, on the line
  under the header, where the workflow id used to crowd the header.
- **Workflow info**, `gi` in a history: a short card under the workflow bar that starts with
  what the workflow is waiting on, naming the activity, its age, its attempt and its last
  failure, then the run, when it started, the timeouts that are set, its parent and root,
  its memo and its search attributes. What is absent is folded into one faint line. It
  stays open as you move through the history and from one history to the next, refreshes
  under `F`, and leaves the payload pane alone.
- **Query a workflow**, `<Space>cq` in a history: a picker over the queries the workflow
  lists, with their descriptions, and the answer in the payload pane, where `!`, the yanks
  and `$EDITOR` work on it. An older SDK that cannot list its queries still gives a picker
  from its own refusal, or a prompt for the name. `<Space>cs` shows where the workflow is
  blocked, its stack trace, as lines.
- **Encrypted payloads decode without a nudge.** Opening a history with the payload pane
  already open decodes what is under the cursor, a refresh or a followed page no longer
  turns a decoded payload back into ciphertext, and a pane in a split gets its decoded
  values even when the reply lands after the focus moved.
- **A multi-megabyte payload scrolls without hanging.** The pane formats a payload once
  rather than on every key press, and shows its first 5,000 lines with lines cut at 4,000
  characters; a note at the end says how much more there is, and `<Space>e`, `!` and the
  yanks still get all of it. Scrolling past 65,535 rows no longer jumps back to the top.
- **Follow survives a dropped connection.** `F` retries a long poll that failed for a
  network or server reason, waiting 1s, then 2s and up to 30s, and says so, instead of
  stopping for good. The retrying-activity check keeps polling through the same failures
  and warns once, not every few seconds.
- **Every schedule is listed**, from every namespace in scope, rather than the first 50 of
  the first one, on the schedules screen and in the dashboard's schedules panel. With
  more than one namespace the schedules screen shows which one each belongs to.
- **An unreachable cluster or codec server fails instead of hanging.** Connecting gives up
  after 10 seconds when nothing answers, and a codec server that stops responding is
  reported after 30 seconds instead of leaving the payload "decoding…" for good.
- **Ids where you need them.** An activity's group shows its activity id and task queue
  in the payload pane, a child's its workflow and run id, and `y` on such a group copies
  the id rather than the type. `<Space>yw` and `<Space>yR` copy the workflow id and run
  id, of the row on a list or of the history open.
- **Go to a child or the parent**: `gc` on a child workflow's row opens its history, `gp`
  opens the workflow that started this one, and `<C-o>` comes back. No second tmprl and
  no copying ids between them.
- **Every prompt edits like a shell line.** The `/` `:` `!` prompts and the query bar
  have a cursor that moves (`<Left>`, `<M-b>`, `<C-a>`, …), delete by word and to either
  end (`<C-w>`, `<C-u>`, `<C-k>`), and recall what was entered before with `<Up>`. `<Tab>`
  fills in the commands `:` offers, and `:q` quits.
- **A paste is text, not keys.** Pasted into a prompt it lands at the cursor on one line;
  pasted with nothing open it goes to the workflow finder, instead of each character
  running as a command.
- **Terminate and reset ask why.** The reason prompt opens pre-filled with the old
  default, so Enter changes nothing, and what you type is recorded in the workflow's
  history on every row of a batch.
- **`--log <FILE>`** appends every message tmprl shows, with the gRPC status behind an
  error, and the client library's warnings, to a file you can attach to a bug report.
  `RUST_LOG` widens it.
- **`[display] colors`** in `config.toml` forces `"truecolor"`, `"16"` or `"none"` where
  the environment does not say, such as over `ssh` without `COLORTERM`.
- **Long histories load in seconds, not a minute.** Grouping looked each event's group up
  one by one, so a 100k-event history took 52 seconds to arrive and stalled the screen as
  it did; it now takes about 1.5.
- **`gf` shows the path, not only the end of it**: a resolver can print the places an
  event passes through, one per line after its answer (`path:line<TAB>root<TAB>label`),
  and `gf` lists them in a picker with the cursor on the answer. `j` / `k` move, `1` to `9`
  or Enter open one in its own project. A resolver that prints only the answer opens it as
  before.
- **Fix**: `gf` on an encrypted history sent the resolver no payloads, so it could not see
  what the event was about. The group's payloads are now decoded first when a codec is
  configured.
- **`gf` says what it is waiting on**: a card with the logo shows whether the codec or the
  resolver is working, and for how long. `Esc` stops it and the resolver with it, and a
  resolver that gives no answer in a minute is given up on.
- **Connecting fills the screen**: the logo, twice its size where it fits, where tmprl
  connects and for how long, centred, in place of a small mark in the corner. It stays a
  second at least, and `Ctrl-C` quits while it waits.
- **Fix**: `gf` left out `binary/plain` payloads, such as a Go `[]byte` argument holding
  JSON. The resolver now gets them when they are text.

## 0.4.2 — 2026-10-16

- **Long lines wrap in the payload pane** instead of being cut off at its edge, so a long
  failure message, a JSON path in a validation error or a long payload value can be read
  in full. A failure message with line breaks of its own keeps them.

## 0.4.1 — 2026-10-15

- **The payload pane opens on the right** by default, beside the list. A terminal narrower
  than 100 columns still stacks it, and `[layout] payload = "bottom"` brings back the old
  place.
- **The payload pane can be resized**: `<leader>r{hjkl}` grows whichever of the list and
  the pane has the focus, 5% at a time, and with the mouse on, the pane's top rule can be
  dragged. `[layout] payload_size` sets where it starts, 20 to 80 percent, 50 by default.
- **Clicking a row selects it**, in every list, and a second click on the same row opens
  it, as `Enter` does.
- **Drag to copy in the payload pane**: with the mouse on, a drag below the pane's top rule
  highlights the payload's text, and letting go copies it, the way `y` does. Only the
  pane's text, never the list beside it, which a terminal's own selection cannot avoid.

## 0.4.0 — 2026-10-15

- **Switch connection profile without restarting**: `<Space>P` picks a profile from
  `temporal.toml`, and `-` on the namespace list now shows the profiles. The old connection
  stays until the new one answers, so a profile that cannot be reached leaves you where you
  were. A switch opens the new profile on its namespace list with one pane, and takes its
  `readonly`, `accent`, codec and API key from `config.toml`.
- **The cluster address in the header**, beside the profile name, when the terminal is wide
  enough to keep the namespace readable.
- **`]f` finds an activity that keeps failing**: an activity that has failed and is still
  being retried counts as a failure, though Temporal writes no event for it until the retries
  run out. A failed workflow task, such as a non-determinism error, is found too while
  workflow tasks are folded away; the jump shows them.
- **A "Retrying" panel on the default dashboard** once the namespace has running workflows:
  the workflows with an activity on its 3rd try or later, which every status still calls
  Running. It looks into the 10 running longest, so a busy namespace costs ten describes a
  refresh.

## 0.3.0 — 2026-10-14

- **The payload pane takes the focus**, `<C-w>j` from a history (`<C-w>l` when the pane is
  beside the list). While it has it, `j` `k`, counts, `<C-d>` `<C-u>`, `gg` and `G` scroll
  the payload instead of moving the row, so a long stack trace is a few keys and not one
  line per press. `<C-w>k` (`<C-w>h`) or `<Esc>` goes back to the list. `<C-e>` / `<C-y>`
  still scroll it from the list.
- **A full page**, `<C-f>` and `<C-b>`, also on `<PageDown>` and `<PageUp>`: moves a list,
  the help and messages overlays, or the focused payload pane by what it shows.
  `<C-d>` / `<C-u>` stay the half page.
- **The mouse, when asked for**: `[input] mouse = true` in `config.toml`. The wheel
  scrolls the list, the payload pane or an overlay, whichever it is over, and a click
  focuses a window or the payload pane. It is off by default, because with it on the
  terminal needs Shift (Option in iTerm2, Fn in Terminal.app) held to select text with a
  drag.
- **API key per profile in `config.toml`**: `api_key` as written, or `api_key_cmd`, which
  runs a program such as `pass show temporal/prod` and uses the first line it prints, so the
  key never has to sit in a plain text file. Either one wins over `temporal.toml`.
  `env = false` keeps the `TEMPORAL_*` variables from overriding that profile, so a shell
  set up for a local server cannot redirect `tmprl -p prod` to it.
- **Fix**: a profile chosen with `TEMPORAL_PROFILE` instead of `-p` now gets its own
  `config.toml` settings, `readonly` included, rather than those of `default`.

## 0.2.1 — 2026-10-06

- **Go to source**, `gf` in a history: opens `$EDITOR` on the code behind the event under
  the cursor. tmprl asks a program you name in `config.toml`, `[source] command`, which
  reads what is under the cursor as JSON on stdin and prints `path:line`. It can be written
  in anything, and decides for itself how a name maps to a file and which version of the
  code was running.
- **Fix**: coming back from the editor, after `gf` or `<Space>e`, could end tmprl with
  "The cursor position could not be read within a normal duration". It no longer asks the
  terminal for its cursor on the way back, and it drops what the editor left unread on the
  terminal, which could otherwise arrive as typed keys.

## 0.2.0 — 2026-10-04

- **Yank**: a yank over the limit is written to a file instead of being refused, and the
  status line says where: `510853 bytes is over the yank limit (65536), written to
  /tmp/tmprl-…/yank.json`. The file is readable by you only and stays until you remove it.
  `[yank] max_bytes` in `config.toml` raises the limit for a terminal that takes more.
- **Dashboard**, `gd`: one screen of panels over the namespaces in scope, with workflows by
  status, failures of the last day, the workflow types failing most, the task queues running
  workflows are on, and schedules. `Enter` on an item opens what it stands for, `]p` and `[p`
  step between panels, and a dashboard left in a split keeps receiving its own data.
- **The dashboard adapts** when there is no `dashboard.toml`: a panel with nothing in it
  gives up its room, a namespace with no failures shows what is running instead, and
  schedules appear as the paused ones and the ones about to run. `R` lets emptied panels go.
- **The dashboard refreshes itself**, every 30 seconds by default: `[refresh] dashboard` in
  `config.toml` takes a duration or `"off"`. A request that fails keeps the panel's last
  answer, marked `stale`, is retried less often while it keeps failing, and is reported once.
- **Task queue health** on the dashboard: each queue with running workflows shows its
  backlog, how long the oldest task has waited, and how many workers are polling. A backlog
  nothing is polling stands out as an error.
- **`dashboard.toml`** lays the dashboard out: rows of panels, each with a kind, a query, a
  time window and a share of the screen. A key it does not know sets the file aside with a
  message, and the built-in layout is used. `--config-path` lists the file.
- **Dashboard time windows**: `since` now works on a `counts` panel, so a status line can
  cover the last day instead of everything. `older = "3d"` is the other bound, for workflows
  that started more than three days ago and are still running. `by = "close"` measures both
  from when a workflow closed, so "failures, last 24h" includes one that started last week
  and failed ten minutes ago.
- **Dashboard tallies are counted**: on a namespace with more workflows than one page, the
  types and task queues panels used to show how many of the first 50 rows each name had.
  Each name is now counted on the server, so the number is the real one. A number still
  waiting for its count is drawn `~26`, and the panel says `names from 50` because a type the
  page missed is still missing.
- **Dashboard failures say why**: a failed, terminated or cancelled workflow in a dashboard
  list shows its reason beside the id, the root of the failure chain or the reason it was
  ended with, read once from the workflow's closing event. A type that every row shares is
  no longer repeated down the list. With a failure converter that encodes failures the
  reason is whatever the server holds, since it is not sent through the codec.
- **Dashboard rows fit what they show**: a row whose panels hold two lines no longer takes
  a third of the screen. It keeps what it needs and the rest goes to the rows with more to
  list. A row given a fixed height with `lines` is left as it is.
- **Dashboard histograms**: a `histogram` panel draws how many workflows started or closed
  in each stretch of its window as columns, so a spike in failures shows as one.
  `since = "24h"` with `bucket = "1h"` is a column an hour, and without `bucket` the step
  is chosen to fit. `Enter` on a column opens the workflows in that stretch. With no
  `dashboard.toml`, a namespace where something failed today gets a "Failures per hour"
  chart under the status line.
- **Dashboard navigation**: `h` `j` `k` `l` and the four arrows now move the way they
  point. `j` at the foot of a list goes to the panel under it, not to the one beside it,
  `h` and `l` cross between panels and step along a chart or the status line. `h`, `l`,
  `<Left>` and `<Right>` are new bindings, `motion.left` and `motion.right`.
- **Dashboard retries**: a `retrying` panel lists running workflows with an activity that
  keeps failing: which activity, how many tries (`7/∞`), the last failure and when the next
  try is due. `attempts` sets the threshold and `scan` how many workflows it looks into,
  50 at most, since each is a request of its own.
- **`--dashboard`** opens tmprl straight onto the dashboard, in the profile's namespace or
  the one `-n` names.

## 0.1.5 — 2026-10-03

- feat: list workflows whose activities keep being retried
- feat: move over the panels with h j k l
- feat: add a histogram panel and a failures-per-hour chart
- feat: count the names a sampled tally finds
- feat: window counts, look past an age, and measure from close time
- feat: fit a row to what its panels show
- feat: say why a listed workflow failed
- feat: show task queue backlog and pollers
- feat: refresh the dashboard on a timer
- feat: choose the panels from what the namespace shows
- feat: read dashboard.toml and add --dashboard
- feat: add the dashboard screen
- feat: add the core model and dashboard.toml parser
- feat: write an oversized yank to a file and add yank.max_bytes

## 0.1.4 — 2026-10-03

- **Colours**: `NO_COLOR` is honoured, a terminal that does not announce truecolor through
  `COLORTERM` gets its own sixteen named colours, which follow a light or dark terminal theme,
  and `theme.toml` repaints individual slots with `#rrggbb` or a colour name. A truecolor
  terminal that does not export `COLORTERM`, usual over SSH, now gets sixteen colours.
- **Errors**: a failed request says which call failed and why in words, `ListWorkflowExecutions
  failed (unavailable): transport error`, and an empty list whose load failed adds what to
  try. A key scoped to one namespace is now recognised by the server's `PermissionDenied`
  rather than by the wording of its refusal.
- **`:messages`**, also `<leader>xm`: every note the status line has shown this session, with
  the gRPC code and the call behind each failure. The note line still clears on the next key.
- **Command line**: `-n` opens a namespace's workflows, `-q` opens the list with a query
  applied, `-w` opens the history of a workflow id or run id, `--address` overrides the
  profile's server while keeping its TLS and API key, and `--readonly` refuses every mutation
  for the run. A long option also takes `--option=value`.
- An option that needs a value no longer takes a following argument that starts with `-`, so
  `tmprl -n --readonly` is an error rather than a namespace called `--readonly`.
- **Fixed**: `cargo install tmprl` no longer needs `protoc`. The protos are compiled by a
  vendored pure Rust compiler, so a Rust toolchain is the only build requirement.
- **Fixed**: the create-schedule form opened on a read-only profile and refused only after
  it was filled in. It now refuses before it opens.

## 0.1.3 — 2026-09-29

- fix: drop the protoc build requirement
- feat: keep the grpc code and add :messages
- feat: add theme.toml, NO_COLOR and a 16-colour palette
- feat: add namespace, query, workflow, address and readonly flags
- fix: refuse the create form on a read-only profile

## 0.1.2 — 2026-09-28

- **Updates** in a history are named by their handler instead of their
  `protocol_instance_id`, so the list no longer reads as a column of uuids and `/` finds an
  update by name. The id stays as an `updateId` field, to correlate with the caller.
- **Query completion**: the query bar completes the clause being typed and `<Tab>` takes it.
  It completes a whole clause such as `ExecutionStatus = 'Running'`, respects quoting so
  `'send and forget'` stays one clause, and offers nothing before you type or after a clause
  ends in a space.
- **Filter picker**: offers the search attributes registered on the cluster, custom ones
  included, and time windows (the last hour, 6 hours, 24 hours, 7 days), each compiled to
  the instant it means because the visibility grammar has no `now()`.
- **Scrollbars**: a list or pane that overflows shows a thumb, so you can see how much is
  below. A pane that fits is unchanged.
- **Search inside payloads**: `/` on a history matches the values in readable inputs and
  results, not only a row's name and fields. `/8812` finds the value wherever it sits;
  `/customer.id=8812` finds it only as a customer id. The statusline names the path that
  matched, and `K` highlights it and scrolls to it. `/` never calls the codec, so a miss
  says how many encrypted payloads it could not see.

## 0.1.1 — 2026-09-21

- `[layout] payload = "right"` in `config.toml` opens the `K` payload pane beside the
  history list instead of under it. Terminals narrower than 100 columns still stack it.
- **Timeline**: `<Space>G` draws a history the way Temporal's web UI does, each group's
  events as dots on one time axis, coloured by how it ended. Idle stretches fold to `≀`;
  `zg` unfolds them.
- **Clock times**: `<Space>T` swaps ages for clock readings in every list, in the zone set by
  `timezone` in `config.toml` (default: the machine's). Closed workflows gain a close time.
- **Failures**: `K` on a failure shows the whole chain, every `caused by` down to the root,
  its type, the SDK that raised it, whether it was retryable, and the stack traces.
- **Yank** inside tmux goes through `tmux load-buffer -w`, so it reaches the clipboard
  without extra tmux settings.
- **Find past the pane**: `<Space>ff` sends a prompt of six characters or more to the server
  as a `WorkflowId` or a `RunId`, 300ms after typing stops, so an id pasted from a log finds
  its workflow whether or not the pane has loaded it. Matches are tagged `found by id` and
  open from the picker. `/` on a history keeps reading pages until the pattern turns up;
  `<Esc>` stops it. On a workflow list `/` stays local, the query bar is the server-side
  filter.
- **Retries in progress**: a running workflow's activity now shows `×4/10` (`∞` when the
  policy never gives up), `retry in 12s` while it backs off, and the failure that caused the
  retry. `K` adds the state, the next attempt time and the worker that ran the last one.
  Temporal writes no event for a retry, so this comes from describe: read when the history
  opens, on `R`, and every 5s under `F`.

## 0.1.0

The first release.

- **Workflows**: list, query bar, saved views (`<Space>1`–`9`), grouped counts, and runs
  across several Temporal environments from `temporal.toml` profiles.
- **Histories**: foldable event groups, `]f` / `[f` between failures, workflow tasks on
  `zp`, and `F` to follow a running workflow.
- **Payloads**: `K` shows the payloads under the cursor, decoded through a codec server
  when needed; `!` pipes them through `jq`; yank over OSC 52.
- **Search**: `/`, `<Space>ff` pickers and a jumplist (`<C-o>` / `<C-i>`).
- **Mutations**: cancel, terminate, signal, delete, reset and update, one row or a `V`
  selection. Each shows the equivalent `temporal` command first and is written to an audit log;
  a `readonly` profile refuses them.
- **Schedules**: list, pause, trigger, delete, backfill and create.
- **Windows**: splits and tabs, a `?` help overlay and a `:` command line generated from the
  command registry, and keys rebindable in `keys.toml`.
