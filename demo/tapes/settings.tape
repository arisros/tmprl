# Shared by every tape: the look of the terminal the README's pictures come from.
# Ghostty's default palette on black, in IBM Plex Mono patched with the Nerd Font symbols
# (BlexMono Nerd Font), so tmprl's icons draw. `gf` opens the recorder's own nvim, with its
# colours and language server, not `nvim --clean`.

Set Shell "bash"
Set FontFamily "BlexMono Nerd Font"
Set FontSize 15
Set Width 1720
Set Height 980
Set Padding 12
Set TypingSpeed 70ms
Set Theme { "name": "ghostty", "black": "#1d1f21", "red": "#cc6666", "green": "#b5bd68", "yellow": "#f0c674", "blue": "#81a2be", "magenta": "#b294bb", "cyan": "#8abeb7", "white": "#c5c8c6", "brightBlack": "#666666", "brightRed": "#d54e53", "brightGreen": "#b9ca4a", "brightYellow": "#e7c547", "brightBlue": "#7aa6da", "brightMagenta": "#c397d8", "brightCyan": "#70c0b1", "brightWhite": "#eaeaea", "background": "#000000", "foreground": "#ffffff", "selection": "#3e4451", "cursor": "#ffffff" }

Env EDITOR "nvim"
Env COLORTERM "truecolor"
# The sample's go.mod asks for a newer Go than some machines default to; gopls needs it.
Env GOTOOLCHAIN "auto"
Env PS1 "$ "
Env TMPRL "target/release/tmprl"
