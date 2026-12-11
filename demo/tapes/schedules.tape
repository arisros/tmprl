# gs: the schedules, then a backfill typed in its dialog. Nothing is sent.
Source demo/tapes/settings.tape
Output demo/.run/tapes/schedules.gif

Hide
Type "demo/run.sh tmprl"
Enter
Sleep 3s
Enter
Sleep 2500ms
Show

Type "gs"
Sleep 2500ms

Space
Type "mb"
Sleep 800ms
Type "-7d..now skip"
Sleep 1500ms
Screenshot docs/img/backfill.png
Escape
Sleep 500ms
