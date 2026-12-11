# The info card (gi hides it) on a workflow whose activity keeps being retried: what it waits
# on, the attempt and the last failure, who runs it and who polls its queue.
Source demo/tapes/settings.tape
Output demo/.run/tapes/info.gif

Hide
Type "demo/run.sh tmprl"
Enter
Sleep 3s
Enter
Sleep 2500ms
Type "gd"
Sleep 4500ms
Type "j"
Sleep 600ms
Type "l"
Sleep 600ms
Type "G"
Sleep 1500ms
Enter
Sleep 3s
Show

Space
Type "G"
Sleep 1s
Type "G"
Sleep 2500ms
Screenshot docs/img/info.png
Sleep 1s
