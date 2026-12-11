# A failed history: it opens on the timeline with the info card and the payloads; ]f goes to
# the failure. Then <leader>G for the outline.
Source demo/tapes/settings.tape
Output demo/.run/tapes/history.gif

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

Enter
Sleep 2500ms
Type "]f"
Sleep 2500ms
Screenshot docs/img/timeline.png

Space
Type "G"
Sleep 2500ms
Screenshot docs/img/outline.png
Sleep 1s
