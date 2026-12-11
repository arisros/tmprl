# Splits: the failed workflows on the left, one of their histories on the right.
Source demo/tapes/settings.tape
Output demo/.run/tapes/windows.gif

Hide
Type "demo/run.sh tmprl"
Enter
Sleep 3s
Enter
Sleep 2500ms
Type "i"
Type "ExecutionStatus = 'Failed'"
Enter
Sleep 2500ms
Show

Space
Type "sv"
Sleep 1500ms
Enter
Sleep 2500ms
Type "]f"
Sleep 1500ms
Screenshot docs/img/windows.png
Sleep 1s
