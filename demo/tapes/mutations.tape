# The one dialog every mutation goes through: a reset with its reason and reapply boxes,
# then a terminate over a selection, which costs the count. Nothing is sent.
Source demo/tapes/settings.tape
Output demo/.run/tapes/mutations.gif

Hide
Type "demo/run.sh tmprl"
Enter
Sleep 3s
Enter
Sleep 2500ms
Type "i"
Type "WorkflowType = 'shipment-v3' AND ExecutionStatus = 'Running'"
Enter
Sleep 2500ms
Enter
Sleep 3s
Space
Type "G"
Sleep 1500ms
Type "G"
Sleep 1500ms
Show

Space
Sleep 400ms
Type "mr"
Sleep 1500ms
Type "the carrier reopened the lane"
Sleep 2s
Screenshot docs/img/reset.png
Sleep 1s
Escape
Sleep 800ms

Type "-"
Sleep 1500ms
Type "Vjj"
Sleep 600ms
Space
Type "mt"
Sleep 1500ms
Screenshot docs/img/terminate.png
Escape
Sleep 500ms
