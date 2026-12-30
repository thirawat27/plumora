//! The architectures that Plumora is built for, and the names that other programs give them.

/// One kind of processor.
#[derive(Debug, PartialEq)]
pub struct Arch {
    /// In the names of Debian's packages, and as the last word of a command.
    pub debian: &'static str,
    /// For mkosi, which makes the folder in which labwc is built.
    pub mkosi: &'static str,
    /// For Rust, QEMU and the folders of libraries.
    pub name: &'static str,
}

static ARCHES: [Arch; 2] = [
    Arch { debian: "amd64", mkosi: "x86-64", name: "x86_64" },
    Arch { debian: "arm64", mkosi: "arm64", name: "aarch64" },
];

/// Takes the architecture from the end of a command. Without one it is that of this computer.
pub fn choose<'a>(words: &'a [&'a str]) -> Result<(&'static Arch, &'a [&'a str]), String> {
    if let Some((last, rest)) = words.split_last()
        && let Some(arch) = ARCHES.iter().find(|arch| arch.debian == *last)
    {
        return Ok((arch, rest));
    }
    of_computer(std::env::consts::ARCH).map(|arch| (arch, words))
}

fn of_computer(name: &str) -> Result<&'static Arch, String> {
    ARCHES.iter().find(|arch| arch.name == name).ok_or_else(|| {
        let known = ARCHES.each_ref().map(|arch| arch.debian).join(" or ");
        format!("this computer is {name}; name the architecture to build: {known}")
    })
}

impl Arch {
    /// Whether this computer runs its programs without emulation.
    pub fn is_native(&self) -> bool {
        self.name == std::env::consts::ARCH
    }

    /// The target of Rust for static programs.
    pub fn target(&self) -> String {
        format!("{}-unknown-linux-musl", self.name)
    }

    /// For programs that load the graphics driver, which a static program cannot do.
    pub fn desktop_target(&self) -> String {
        format!("{}-unknown-linux-gnu", self.name)
    }

    /// The variable with which cargo takes another linker for the desktop.
    pub fn linker_variable(&self) -> String {
        format!("CARGO_TARGET_{}_UNKNOWN_LINUX_GNU_LINKER", self.name.to_uppercase())
    }

    /// The target of zig, with the oldest glibc that a program meets: no distribution of docs/installing.md has an
    /// older one.
    pub fn glibc(&self) -> String {
        format!("{}-linux-gnu.2.39", self.name)
    }

    /// The folder for the packages and the caches. That of x86-64 has no name.
    pub fn cache(&self, home: &str) -> String {
        let folder = if self.debian == "amd64" { String::new() } else { format!("/{}", self.debian) };
        format!("{home}/.cache/plumora{folder}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_can_name_the_architecture() {
        let words = ["package", "arm64"];
        let (arch, rest) = choose(&words).unwrap();
        assert_eq!((arch.name, rest), ("aarch64", &["package"][..]));
        assert_eq!(choose(&["amd64"]).unwrap(), (&ARCHES[0], &[][..]));
        assert!(of_computer("riscv64").unwrap_err().contains("amd64 or arm64"));
    }

    #[test]
    fn other_programs_have_other_names() {
        let arch = choose(&["arm64"]).unwrap().0;
        assert_eq!(arch.target(), "aarch64-unknown-linux-musl");
        assert_eq!(arch.desktop_target(), "aarch64-unknown-linux-gnu");
        assert_eq!(arch.glibc(), "aarch64-linux-gnu.2.39");
        assert_eq!(arch.linker_variable(), "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER");
        assert_eq!(arch.cache("/root"), "/root/.cache/plumora/arm64");
    }
}
