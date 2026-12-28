<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/logo-lockup-dark.svg">
    <img alt="tmprl" src="https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/logo-lockup-light.svg" width="250">
  </picture>
</h1>

<p align="center"><b>A Temporal TUI that takes you from a history event to the code behind it.</b><br>
A keyboard-driven terminal client for <a href="https://temporal.io">Temporal</a>.</p>

<p align="center">
  <a href="https://crates.io/crates/tmprl"><img alt="crates.io" src="https://img.shields.io/crates/v/tmprl"></a>
  <a href="https://crates.io/crates/tmprl"><img alt="Downloads" src="https://img.shields.io/crates/d/tmprl"></a>
  <a href="https://github.com/arisros/tmprl/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/arisros/tmprl"></a>
  <a href="https://github.com/arisros/tmprl"><img alt="GitHub" src="https://img.shields.io/badge/github-arisros%2Ftmprl-blue?logo=github"></a>
  <a href="https://docs.rs/tmprl-core"><img alt="docs.rs" src="https://img.shields.io/docsrs/tmprl-core?label=docs"></a>
  <a href="https://github.com/arisros/tmprl/blob/main/LICENSE"><img alt="License: MIT" src="https://img.shields.io/crates/l/tmprl"></a>
  <a href="https://github.com/arisros/tmprl/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/arisros/tmprl/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/arisros/tmprl/actions/workflows/audit.yml"><img alt="Audit" src="https://github.com/arisros/tmprl/actions/workflows/audit.yml/badge.svg"></a>
  <a href="https://deps.rs/repo/github/arisros/tmprl"><img alt="Dependencies" src="https://deps.rs/repo/github/arisros/tmprl/status.svg"></a>
  <a href="https://codecov.io/gh/arisros/tmprl"><img alt="Coverage" src="https://codecov.io/gh/arisros/tmprl/graph/badge.svg"></a>
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/rust-1.95%2B-orange">
  <a href="https://github.com/sponsors/arisros"><img alt="Sponsor" src="https://img.shields.io/badge/sponsor-%E2%99%A5-ea4aaa?logo=githubsponsors"></a>
</p>

![A recorded tmprl session: a query, a failed history with its payload, the info card, gf through the places the event passed to the code, the timeline, the dashboard, and a workflow that keeps retrying](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/demo.gif)

## Quickstart

```sh
brew install arisros/tap/tmprl
# or, on Linux and macOS
curl -LsSf https://github.com/arisros/tmprl/releases/latest/download/tmprl-installer.sh | sh

temporal server start-dev &
tmprl
```

Both install a prebuilt binary. Building from crates.io needs Rust 1.95 or newer and nothing
else:

```sh
rustup update stable         # only if `rustc --version` is older than 1.95
cargo install tmprl          # add --force if the script above installed tmprl before
```

The script and `cargo install` both write `~/.cargo/bin/tmprl`, and cargo will not overwrite a
binary it did not install.

```sh
tmprl --profile prod                        # a profile from temporal.toml
tmprl --address localhost:7233 -n orders    # another server, straight to a namespace
tmprl -q "ExecutionStatus = 'Failed'"       # the workflow list, query applied
tmprl -w order-42                           # a workflow's history, by workflow or run id
tmprl -p prod --readonly                    # no mutations this run, shown as prod [ro]
tmprl --log ~/tmprl.log                     # every message, with the gRPC status, for a bug report
tmprl --config-path                         # every file tmprl reads, and whether it exists
```

## A tour

**Workflows.** A query bar that takes any visibility query, counts by status, and the row
under the cursor previewed beside the list from the list reply alone, so moving costs no
request. `gi` hides the preview.

![The failed workflows of a namespace, with the one under the cursor previewed on the right](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/workflows.png)

**Histories.** A history opens on the timeline, the way the web UI draws it, with the info
card above and the payloads of the row under the cursor beside it, decoded. `]f` jumps to the
next failure; `<Space>G` trades the timeline for the outline, one row per activity, timer or
child with its attempts and outcome.

![A failed history on the timeline, at the activity that timed out, with its failure and input](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/timeline.png)

![The same history as an outline](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/outline.png)

**Following a link.** `gc` and `gp` follow a child and its parent. When one workflow starts
another from an activity or through a queue, Temporal records no link, only an id in a
payload: `gl` asks a program you name which workflows the row points to, and opens it.
`<C-o>` comes back. Here a shipment's `open_invoice` started its invoice, and
[`demo/find-links.sh`](demo/find-links.sh), one `jq` line, follows it both ways.

![A shipment at its open_invoice activity, whose result names the invoice workflow](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/links-from.png)

![gl opened the invoice, whose input names the shipment it came from](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/links.png)

**The code behind it.** `gf` lists the places an event passes through and opens the one you
pick in `$EDITOR`, at the line, in the project's root, so the editor's own language server
and `gd` work from there.

![nvim opened by gf on the sample's activities, after gd followed a call to its definition](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/editor.png)

**The dashboard.** `gd`: counts, failures and completions per minute, the types failing most,
task queues and their pollers, recent failures, and the activities being retried with their
attempt and when the next try is due. `Enter` on a row opens it.

![The dashboard of the sample cluster](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/dashboard.png)

**Schedules.** `gs` lists them; pause, trigger, delete, backfill and create go through the
same dialog as every other mutation.

![A backfill of a schedule over the last seven days, typed in its dialog](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/backfill.png)

**Windows.** Splits and tabs, each with its own screen, so the failed list can stay on the
left while their histories open on the right.

![The failed workflows on the left and one of their histories on the right](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/windows.png)

## Keys

![The ? help overlay](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/help.png)

| | | | |
|---|---|---|---|
| `Enter` `-` | open / back | `/` `n` `N` | search |
| `i` `Enter` | edit / apply the query | `<Space>ff` | find a workflow |
| `V` | select rows | `<C-o>` `<C-i>` | jumplist |
| `za` `zR` `zM` | fold / expand / collapse | `zp` `zo` | show workflow tasks / activities only |
| `<Space>G` | timeline or outline; a history opens on the timeline | `zg` | fold idle time |
| `]f` `[f` | next / previous failure | `F` | follow, like `tail -f` |
| `K` | hide or show the payloads and the full failure | `!` | pipe them through `jq` |
| `<C-w>j` | into the payload pane, `j` `k` `<C-d>` `<C-f>` `gg` `G` scroll it | `<Esc>` | back to the list |
| `y` `Y` | yank value or id / row | `<Space>y{a,i,r}` | yank payloads |
| `<Space>yw` | yank the workflow id | `<Space>yR` | yank the run id |
| `<Space>m…` | cancel, terminate, signal, delete, reset, update | `gs` `gw` `gd` | schedules / workflows / dashboard |
| `<Space>cq` | query the workflow, from the handlers it lists | `<Space>cs` | its stack trace |
| `gc` | open the child under the cursor | `gp` | open the parent |
| `gl` | open the workflows this row links to, through your `[links] command` | `<C-o>` | come back |
| `gi` | hide or show the workflow's info: the preview beside the list, the card on a history (what it waits on, timeouts, the SDK and the worker, pollers, lineage, memo, search attributes) | `gf` | go to the code behind the event, through your resolver |
| `<Space>d` | compare this run with another of its type, step by step | `h` `l` | which run `Enter` opens |
| `]c` `[c` | next / previous difference | `zd` | only the steps that differ |
| `<Space>s…` `<C-w>hjkl` | splits | `<Space>t…` | tabs |
| `<Space>N` | switch namespace | `<Space>P` | switch profile, or `-` from the namespaces |
| `<Space>T` | times as a clock or an age | `R` | reload from the server |
| `?` `:` | help / command line | `<Space>q` | quit |

Yank is OSC 52, so it reaches your clipboard through SSH; inside tmux it goes through
`tmux load-buffer -w`, which needs no tmux settings of your own. `?` and `:` are generated
from the command registry, so they cannot go stale. `keys.toml` rebinds anything.

## Payloads

Encrypted payloads decode in place, lazily, cached by ciphertext.

```mermaid
sequenceDiagram
    participant U as You
    participant T as tmprl
    participant C as Codec server
    U->>T: K
    T->>T: which payloads need a codec?
    T->>C: POST /decode, X-Namespace
    C-->>T: plaintext
    T-->>U: readable JSON
```

Any encoding tmprl cannot read itself is offered to the codec, not only Temporal's sample
`binary/encrypted`. A codec that refuses says why, on the badge. JSON is coloured the way
`jq -C` colours it, from the theme's own slots.

## What a workflow waits on

A history opens with a card under the workflow bar (`gi` hides it): each pending activity with its state (`●` running,
`○` not picked up, `↻` retrying), the SDK and its language, the last worker and its build,
who polls the task queue or that nobody does, then timing, lineage, memo and search
attributes.

![The info card of a workflow whose activity keeps panicking: the retry it waits on, its attempt and last failure, the SDK, the worker and the poller, and the activity's payload decoded](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/info.png)

## Going to the source

`gf` on a history row opens your editor on the code behind that event. tmprl knows nothing
about your code, so it asks a *resolver*: any program, named in `config.toml`, that reads the
event as JSON on stdin and prints `path:line`. It may also print the places the event passed
through on its way, one per line, and `gf` then lists them in a picker:

```
/src/orders/workflow.go:76	/src	the workflow asks for ChargeCard
/src/orders/register.go:27	/src	the worker registers ChargeCard
/src/orders/activities.go:145	/src	ChargeCard runs
```

![gf on a failed activity: the workflow that asks for it, the worker that registers it, and the function that runs it](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/source.png)

[`demo/find-source.sh`](demo/find-source.sh) is one in a few dozen lines of grep, for a Go
worker. [docs/INTERFACE.md](docs/INTERFACE.md#going-to-the-source) has the whole contract.

With no resolver, `gf` still finds the code itself: it follows the failure's stack trace, and
without one looks the activity or workflow up by its registered name, in the repository tmprl
runs in or the `[source] roots` you list, checked with the repository's language server when
one is installed.

## Mutations

Every mutation, from cancel to reset, opens one dialog that shows the equivalent `temporal`
command before it runs and is appended to `~/.local/state/tmprl/audit.jsonl` with the profile
and cluster address. What it still needs is a field of the dialog: the reason, the signal or
update name, the backfill window, and the word a loss costs. An empty or wrong field turns red
and says why, and nothing is sent. A `readonly` profile refuses before the dialog opens.

![The reset dialog: the reset point, the reason, the Exclude Signals and Exclude Updates boxes, the equivalent command and the buttons](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/reset.png)

`V` a range first and the action applies to every selected row, one request each; a batch
that ends or changes workflows costs their count, typed.

![Terminating three selected workflows: the reason, the count to type, and the command for the first](https://raw.githubusercontent.com/arisros/tmprl/main/docs/img/terminate.png)

## Config

Connections come from the same file the `temporal` CLI uses. `tmprl --config-path` prints it.

```toml
# temporal.toml
[profile.prod]
address   = "my-ns.a1b2c.tmprl.cloud:7233"
namespace = "my-ns.a1b2c"
api_key   = "…"
```

```toml
# ~/.config/tmprl/config.toml
[layout]
payload = "bottom"        # K opens under the list; "right" is the default
payload_size = 40         # the pane's share in percent; <leader>r{hjkl} or a drag resizes it

[refresh]
dashboard = "1m"          # the dashboard asks again this often; "off" leaves it to R

[yank]
max_bytes = 1048576       # default 65536; a longer yank is written to a file, not refused

[input]
mouse = true              # the wheel scrolls, a click selects, a second click opens; off by default

[source]
command = "~/bin/find-source"   # the resolver gf asks where an event's code is
roots   = ["~/src/orders"]      # with no resolver, where gf looks; the repository tmprl runs in by default
lsp     = true                  # gf also asks the repository's language server (gopls, jdtls, …) when it is installed

[links]
command = "~/bin/find-links"    # asked by gl which workflows a row points to

[display]
colors = "truecolor"      # or "16" or "none"; "auto", the default, reads NO_COLOR and COLORTERM
icons  = true             # Nerd Font glyphs, such as the SDK's language; "auto", the default, is on in Ghostty, WezTerm and kitty

[profile.sit]
accent  = "green"
api_key = "…"             # over temporal.toml; or api_key_cmd below, not both

[profile.prod]
accent      = "red"       # colours the profile name, bold too
readonly    = true        # refuses every mutation, shown as prod [ro]; --readonly does it for one run
api_key_cmd = "pass show temporal/prod"   # the API key, kept out of temporal.toml
env         = false       # TEMPORAL_ADDRESS and friends do not override this profile

[profile.prod.codec]
endpoint = "https://codec.internal"
```

```toml
# ~/.config/tmprl/dashboard.toml, shown by gd or tmprl --dashboard
[[row]]
[[row.panel]]
kind  = "workflows"
title = "Stuck checkouts"
query = "WorkflowType = 'Checkout' AND ExecutionStatus = 'Running'"
older = "1h"               # started more than an hour ago

[[row.panel]]
kind = "schedules"
show = "paused"
```

```toml
# ~/.config/tmprl/views.toml — <Space>1 … <Space>9
[[view]]
key   = "1"
name  = "Running now"
query = "ExecutionStatus = 'Running'"
```

```toml
# ~/.config/tmprl/theme.toml, only the slots you name change
accent = "#6b99e8"        # #rrggbb, or a terminal colour name
err    = "bright-red"
sel    = "#2c3340"        # background of the cursor row
```

Slots: `fg`, `dim`, `faint`, `accent`, `ok`, `warn`, `err`, `sel` and `mode_normal`,
`mode_insert`, `mode_visual`, `mode_command`. `NO_COLOR` turns colour off; without
`COLORTERM=truecolor` tmprl uses the terminal's own 16 colours, so it follows a light theme.
[docs/INTERFACE.md](docs/INTERFACE.md#theming) has the rest.

## Layout

```mermaid
flowchart LR
    tui["tmprl-tui<br/>render, input"] --> ui["tmprl-ui<br/>splits, tabs"]
    tui --> core["tmprl-core<br/>keymap, histories,<br/>payloads, search"]
    tui --> client["tmprl-client<br/>gRPC, TLS, codec"]
    client --> server[("Temporal")]
    client --> codec[("Codec server")]
```

| Crate | Tests | |
|---|---|---|
| `tmprl-client` | 102 | all network IO |
| `tmprl-core` | 579 | no terminal, no server |
| `tmprl-tui` | 648 | ratatui |
| `tmprl-ui` | 47 | window tree |

```sh
cargo test                       # integration tests skip with no server
TMPRL_REQUIRE_SERVER=1 cargo test  # what CI runs
```

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · [docs/INTERFACE.md](docs/INTERFACE.md) · [docs/ROADMAP.md](docs/ROADMAP.md) · [docs/RELEASING.md](docs/RELEASING.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [CHANGELOG.md](CHANGELOG.md)

## Roadmap

- [x] workflows, visibility queries, saved views, multi-namespace
- [x] histories, follow mode, retries in progress, the timeline, `jq`, codec server
- [x] search that reaches the server, pickers, jumplist, splits and tabs
- [x] mutations, schedules, batch over a selection of rows
- [x] a dashboard: counts, recent failures, failing types, activities retrying, task queues in use, schedules
- [x] line editing and paste in every prompt, child and parent navigation, queries and the call stack
- [x] a header that says where you are, a workflow bar, and an info card: timeouts, lineage, pending work, memo, search attributes
- [x] `gf` to the code behind an event and the places it passed through, who runs a workflow on the info card, payloads coloured like `jq -C`, a splash while connecting
- [x] a history that opens on the timeline with its card and payloads, a preview beside the workflow list, `gl` across links Temporal does not record, and one dialog for every mutation, reset's reapply choices included
- [x] two runs compared step by step, with the payloads of a step compared field by field

| Next | |
|---|---|
| 0.6 | help that knows the screen, saving the query bar as a view, run chains, signal and update payloads, a task queue view, build ids on pollers, batch over a query |
| 0.7 | export, a history opened from a file, headless `--exec` with JSON output |
| 0.8 | quickfix, marks, macros |

[docs/ROADMAP.md](docs/ROADMAP.md) has each item, and what is not planned and why. Nexus
operations already appear inside a history, and the palette is set in `theme.toml`.

## Sponsors

`tmprl` is built and maintained in spare time. If it saves you a trip to the web UI,
[sponsoring it on GitHub](https://github.com/sponsors/arisros) keeps the Temporal SDK bumps
and releases coming.

## Prior art

[`galaxy-io/tempo`](https://github.com/galaxy-io/tempo) is another Temporal TUI, and came
first. `tmprl` differs in aiming at full web-UI parity with a modal editor model rather than
a menu.

MIT. See [LICENSE](LICENSE).
