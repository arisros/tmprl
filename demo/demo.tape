# Records the README's demo against the sample cluster. From the repository root:
#
#   cargo build --release && demo/run.sh up && demo/run.sh seed 300
#   vhs demo/demo.tape            # or demo/run.sh record for every picture in docs/img
#
# Nothing in it is anyone's data: the cluster is local and every value is invented.

Source demo/tapes/settings.tape
Output docs/img/demo.gif
Set PlaybackSpeed 1.0

Type "demo/run.sh tmprl"
Sleep 600ms
Enter
Sleep 2s

# The namespace, then its workflows, narrowed to the ones that failed, each previewed.
Enter
Sleep 2500ms
Type "i"
Sleep 400ms
Type "ExecutionStatus = 'Failed'"
Sleep 500ms
Enter
Sleep 2000ms
Type "jj"
Sleep 1500ms

# One of them opens on the timeline, with the info card and the payloads: jump to what
# failed and read why, decoded.
Enter
Sleep 2500ms
Type "]f"
Sleep 3500ms

# Go to the code behind it: the places it passes through, then the one picked, in the editor.
Type "gf"
Sleep 3500ms
Enter
Sleep 4s
Type ":qa!"
Enter
Sleep 1500ms

# A shipment started its invoice from an activity, a link Temporal does not record: gl
# follows it, and <C-o> comes back.
Type "-"
Sleep 1200ms
Type "i"
Sleep 300ms
Ctrl+U
Type "WorkflowType = 'shipment-v3' AND ExecutionStatus = 'Completed'"
Enter
Sleep 2000ms
Enter
Sleep 2500ms
Space
Type "G"
Sleep 800ms
Type "/open_invoice"
Enter
Sleep 1500ms
Type "gl"
Sleep 3000ms
Ctrl+O
Sleep 2000ms

# Every mutation goes through one dialog with the equivalent temporal command; Esc sends nothing.
Space
Type "mt"
Sleep 3000ms
Escape
Sleep 800ms

# Up a level, and to the dashboard: counts, charts, tallies, failures, and what keeps
# being retried.
Type "-"
Sleep 1200ms
Type "gd"
Sleep 4500ms
Type "j"
Sleep 900ms
Type "l"
Sleep 900ms
Type "G"
Sleep 2500ms

# Open one that is retrying: the activity that keeps failing, the attempt it is on, the last
# failure, when the next try is due.
Enter
Sleep 2500ms
Type "G"
Sleep 4s

# The help, generated from the command registry.
Type "?"
Sleep 1500ms
Escape
Sleep 500ms
