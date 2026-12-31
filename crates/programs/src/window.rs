//! Whose window it is.

use crate::program::Program;

/// The program of a window with this app id. The surest sign counts first, and of two that are as sure the one that
/// the menu shows.
pub fn of_window<'a>(programs: &'a [Program], app_id: &str) -> Option<&'a Program> {
    let name = app_id.trim();
    let name = name.strip_suffix(".desktop").unwrap_or(name);
    if name.is_empty() {
        return None;
    }
    // Windows of X11 are often called as people call the program.
    let small = name.to_lowercase();
    let dashed = small.replace(' ', "-");
    let short = small.rsplit('.').next().unwrap_or(&small);
    let is_long = name.contains('.');
    let signs: [&dyn Fn(&Program) -> bool; 7] = [
        &|it| it.id == name,
        &|it| it.id.eq_ignore_ascii_case(name),
        &|it| it.window == name,
        &|it| it.window.eq_ignore_ascii_case(name),
        &|it| it.id.eq_ignore_ascii_case(&dashed),
        // Two long names must be the same: `org.a.Files` is not `org.b.Files`.
        &|it| !short.is_empty() && it.short == short && !(is_long && it.id.contains('.')),
        // As `code` of Visual Studio Code. Several programs can start with the same command.
        &|it| it.command == small,
    ];
    signs.iter().find_map(|sign| {
        let fitting = || programs.iter().filter(|it| sign(it));
        fitting().find(|it| it.is_shown).or_else(|| fitting().next())
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::{Folders, installed};

    fn programs(name: &str, files: &[(&str, &str)]) -> Vec<Program> {
        let data = std::env::temp_dir().join(format!("plumora-window-{}-{name}", std::process::id()));
        // A snap is known by its folder.
        let folders = ["share", "snapd/desktop"].map(|it| data.join(it));
        for (id, lines) in files {
            let folder = folders[usize::from(id.contains('_'))].join("applications");
            fs::create_dir_all(&folder).unwrap();
            let text = format!("[Desktop Entry]\nType=Application\nName=A\n{lines}\n");
            fs::write(folder.join(format!("{id}.desktop")), text).unwrap();
        }
        let programs = installed(&Folders::new(folders.to_vec(), None), &[]);
        fs::remove_dir_all(data).unwrap();
        assert_eq!(programs.len(), files.len());
        programs
    }

    #[test]
    fn windows_find_their_program() {
        let programs = programs(
            "names",
            &[
                ("org.gnome.Nautilus", "Exec=nautilus"),
                ("org.xfce.mousepad", "Exec=mousepad"),
                ("org.other.Files", "Exec=/usr/bin/env A=b other-files"),
                ("firefox_firefox", "Exec=/snap/bin/firefox"),
                ("com.visualstudio.code", "Exec=/usr/share/code/code %F\nStartupWMClass=VS-Code"),
                (
                    "com.visualstudio.code-url-handler",
                    "Exec=/usr/share/code/code\nNoDisplay=true\nStartupWMClass=VS-Code",
                ),
                ("chrome-abc-Default", "Exec=chrome --app=x\nStartupWMClass=crx_abc"),
                ("libreoffice-writer", "Exec=libreoffice --writer"),
                ("some-game", "Exec=steam steam://rungameid/1"),
                ("hidden", "Exec=hidden\nNoDisplay=true"),
                ("foot", "Exec=foot"),
            ],
        );
        let of = |app_id: &str| of_window(&programs, app_id).map(|it| it.id.as_str());
        for (app_id, id) in [
            ("org.gnome.Nautilus", "org.gnome.Nautilus"),
            ("org.gnome.nautilus.desktop", "org.gnome.Nautilus"),
            ("nautilus", "org.gnome.Nautilus"),
            ("Mousepad", "org.xfce.mousepad"),
            ("other-files", "org.other.Files"),
            ("firefox", "firefox_firefox"),
            ("org.mozilla.firefox", "firefox_firefox"),
            ("vs-code", "com.visualstudio.code"),
            ("code", "com.visualstudio.code"),
            ("crx_abc", "chrome-abc-Default"),
            ("LibreOffice Writer", "libreoffice-writer"),
            ("libreoffice", "libreoffice-writer"),
            ("hidden", "hidden"),
            ("org.codeberg.dnkl.foot", "foot"),
        ] {
            assert_eq!(of(app_id), Some(id), "{app_id}");
        }
        for app_id in ["", " ", ".desktop", ".", "org.", "org.gnome.Files", "steam", "Default", "../foot", "ไฟล์"]
        {
            assert_eq!(of(app_id), None, "{app_id}");
        }
        assert_eq!(of_window(&[], "foot"), None);
        assert!(Path::new(&programs[0].file).is_absolute());
    }
}
