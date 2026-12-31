//! The window for a program that has none.

/// The usual terminals, each with the words after which it takes a program.
const KNOWN: [(&str, &[&str]); 17] = [
    ("foot", &[]),
    ("footclient", &[]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("ghostty", &["-e"]),
    ("wezterm", &["start", "--"]),
    ("konsole", &["-e"]),
    ("ptyxis", &["--"]),
    ("kgx", &["--"]),
    ("gnome-terminal", &["--"]),
    ("xfce4-terminal", &["-x"]),
    ("mate-terminal", &["-x"]),
    ("qterminal", &["-e"]),
    ("terminator", &["-x"]),
    ("tilix", &["-e"]),
    ("x-terminal-emulator", &["-e"]),
    ("xterm", &["-e"]),
];

/// The words that open a terminal, to put before those of the program. `wanted` is what the person has in TERMINAL.
pub fn before(wanted: Option<&str>, is_there: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    // It knows what the person has chosen.
    const CHOOSER: &str = "xdg-terminal-exec";
    if is_there(CHOOSER) {
        return Some(vec![CHOOSER.to_string()]);
    }
    let name = wanted.filter(|it| !it.is_empty() && is_there(it));
    let name = name.or_else(|| KNOWN.iter().map(|it| it.0).find(|it| is_there(it)))?;
    let short = name.rsplit('/').next().unwrap_or(name);
    let way = KNOWN.iter().find(|it| it.0 == short).map_or(&["-e"][..], |it| it.1);
    Some([name].iter().chain(way).map(ToString::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::before;

    #[test]
    fn the_terminal_that_is_there_is_taken() {
        let with =
            |wanted: Option<&str>, there: &[&str]| before(wanted, |it| there.contains(&it)).map(|it| it.join(" "));
        assert_eq!(with(Some("foot"), &["foot", "xdg-terminal-exec"]).as_deref(), Some("xdg-terminal-exec"));
        assert_eq!(with(Some("/opt/kitty"), &["foot", "/opt/kitty"]).as_deref(), Some("/opt/kitty"));
        assert_eq!(with(Some("mine"), &["foot", "mine"]).as_deref(), Some("mine -e"));
        assert_eq!(with(Some("gone"), &["xterm", "gnome-terminal"]).as_deref(), Some("gnome-terminal --"));
        assert_eq!(with(None, &["wezterm"]).as_deref(), Some("wezterm start --"));
        assert_eq!(with(Some(""), &[]), None);
    }
}
