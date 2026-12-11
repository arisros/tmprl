# gf: the places a failed activity passes through, then the code in the editor, where gd
# follows a call to its definition through the language server.
Source demo/tapes/settings.tape
Output demo/.run/tapes/source.gif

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
Enter
Sleep 2500ms
Type "]f"
Sleep 1s
Show

Type "gf"
Sleep 3500ms
Screenshot docs/img/source.png

Enter
Sleep 6s
Type "/work("
Enter
Sleep 800ms
Type "gd"
Sleep 3s
Screenshot docs/img/editor.png

Hide
Type ":qa!"
Enter
Sleep 1s
