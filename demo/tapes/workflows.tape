# The workflow list, narrowed by the query bar, with the row under the cursor previewed beside it.
Source demo/tapes/settings.tape
Output demo/.run/tapes/workflows.gif

Hide
Type "demo/run.sh tmprl"
Enter
Sleep 3s
Enter
Sleep 2500ms
Show

Type "i"
Sleep 400ms
Type "ExecutionStatus = 'Failed'"
Sleep 500ms
Enter
Sleep 2500ms
Type "jj"
Sleep 2s
Screenshot docs/img/workflows.png
Sleep 1s
