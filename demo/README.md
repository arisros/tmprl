# The sample cluster

A made-up freight forwarder, running on a local Temporal dev server. It gives a namespace
the shape a real one has, so tmprl can be shown and tested without anyone's production:

- an invoice per shipment, `invoice-v3`, started from an activity rather than as a child,
  for `gl` to follow
- two workflow types per version, `shipment-v3` and `task_shipment-v3`, and a `v2` of each
  still live beside them
- about 25 activity types in a booking, with a framework's publish and store steps between
  them, a side effect, timers, an update and a signal
- a second workflow that waits on a person, started as a child and answered by an update
- activities that fail for good, that time out, that succeed on the fourth try, and that
  retry for ever
- payloads the cluster cannot read without the sample's codec server

Every name, address, phone number and company in the data is invented.

## Run it

Needs Go and the `temporal` CLI.

```sh
demo/run.sh up          # dev server on 127.0.0.1:7244, codec server, workers
demo/run.sh seed 300    # 300 shipments, the same ones every time
demo/run.sh tmprl       # tmprl against it, with the config in demo/config
demo/run.sh down        # stop it all; the data is in memory and goes with it
```

`seed` takes the seeder's flags after the count: `-seed 7` for a different mix, `-prefix b`
to seed a second batch without colliding with the first, `-rate 100` to go faster.

## What a seeded cluster holds

| Fate | Share | What it looks like |
|---|---|---|
| books and completes | 55% | a full history, six stages |
| waits on an inspector who never answers | 20% | running, parked on a child workflow |
| customs gateway times out three times | 8% | `file_customs_declaration ×4`, then completes |
| carrier has no capacity | 6% | `book_carrier` retrying for ever: the `retrying` panel |
| postcode does not exist | 6% | failed, `ValidationError`, not retried |
| lane rating is too slow | 5% | failed on an activity timeout |

A few are terminated or cancelled by hand afterwards, as someone on call would.

Two fates are only seeded by name, as in `demo/run.sh seed 1 -prefix slow -scenario slow_clearance`:

- `slow_clearance`: `get_clearance_status` runs for 20 minutes and sends heartbeats
- `customs_hold`: the shipment sleeps on a 24 hour timer before customs

## Going to the source

`demo/config/config.toml` points `gf` at `demo/find-source.sh`, a resolver of a few dozen
lines of grep: it reads the name under the cursor from the JSON tmprl sends and prints where
the sample defines it, then the hops on the way there. Press `gf` on `book_carrier` and the
`source` picker lists where the workflow asks for it, where the worker registers it and
`func BookCarrier`, with the cursor on the last.

## Following a link

Each shipment's `open_invoice` activity starts an `invoice-v3` workflow, `INV-<shipment>`,
from the activity rather than as a child, so Temporal records no link between them. The
activity's result names the invoice and the invoice's input names the shipment.
`demo/config/config.toml` points `gl` at `demo/find-links.sh`, which reads both with one `jq`
line: `gl` on `open_invoice` opens the invoice, and `gl` on the invoice's first row opens the
shipment.

## Recording the README's pictures

```sh
cargo build --release   # the tapes run target/release/tmprl, not the one on PATH
demo/run.sh up
for w in 1 2 3 4 5 6; do demo/run.sh seed $((40 + w * 25)) -seed $w -prefix "s$w"; sleep 50; done
demo/run.sh record      # every tape in demo/tapes, each writing its docs/img/*.png
vhs demo/demo.tape      # docs/img/demo.gif
```

`demo/run.sh record links mutations` records only those. The waves a minute apart are what
give the per-minute charts a shape; `seed` also creates three schedules that fire at night.

Every tape sources `demo/tapes/settings.tape`, which sets the look: Ghostty's default
palette on black in BlexMono Nerd Font (IBM Plex Mono with the Nerd Font symbols, so the
icons draw), and `EDITOR=nvim` with the recorder's own config, so `gf` lands in an editor
with its colours and language server. Install that font, or change `FontFamily` there.
