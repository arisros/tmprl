# gl: a shipment's open_invoice started an invoice workflow from an activity, a link Temporal
# does not record; demo/find-links.sh names it, both ways.
Source demo/tapes/settings.tape
Output demo/.run/tapes/links.gif

Hide
Type "demo/run.sh tmprl"
Enter
Sleep 3s
Enter
Sleep 2500ms
Type "i"
Type "WorkflowType = 'shipment-v3' AND ExecutionStatus = 'Completed'"
Enter
Sleep 2500ms
Enter
Sleep 2500ms
Show

Space
Type "G"
Sleep 800ms
Type "/open_invoice"
Enter
Sleep 2s
Screenshot docs/img/links-from.png

Type "gl"
Sleep 3s
Screenshot docs/img/links.png
Sleep 1s
