//! What the script in the machine asks for, one line each.

#[derive(Debug, PartialEq)]
pub enum Asked {
    /// A picture of the screen, with this name.
    Shot(String),
    /// Keys that are pressed together, as QEMU calls them.
    Key(Vec<String>),
    /// The pointer, in thousandths of the screen.
    Move(u32, u32),
    /// A button of the mouse goes down or up.
    Button(String, bool),
    Passed,
    Failed(String),
}

pub fn read(line: &str) -> Result<Asked, String> {
    let (word, rest) = line.trim_end().split_once(' ').unwrap_or((line.trim_end(), ""));
    let plain = |name: &str| !name.is_empty() && name.chars().all(|sign| sign.is_ascii_alphanumeric() || sign == '-');
    match word {
        "shot" if plain(rest) => Ok(Asked::Shot(rest.to_string())),
        "key" if plain(rest) => Ok(Asked::Key(rest.split('-').map(str::to_string).collect())),
        "move" => {
            let numbers: Vec<u32> = rest.split(' ').filter_map(|word| word.parse().ok()).collect();
            match numbers[..] {
                [across, down] if across <= 1000 && down <= 1000 => Ok(Asked::Move(across, down)),
                _ => Err(format!("this is no place on the screen: {rest}")),
            }
        }
        "down" | "up" if matches!(rest, "left" | "right" | "middle") => {
            Ok(Asked::Button(rest.to_string(), word == "down"))
        }
        "passed" if rest.is_empty() => Ok(Asked::Passed),
        "failed" => Ok(Asked::Failed(rest.to_string())),
        _ => Err(format!("nobody knows how to do this: {}", line.trim_end())),
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, read};

    #[test]
    fn it_reads_what_the_script_says() {
        assert_eq!(read("shot first-one\n"), Ok(Asked::Shot("first-one".to_string())));
        assert_eq!(read("key ctrl-alt-f2"), Ok(Asked::Key(["ctrl", "alt", "f2"].map(String::from).to_vec())));
        assert_eq!(read("move 500 0"), Ok(Asked::Move(500, 0)));
        assert_eq!(read("down left"), Ok(Asked::Button("left".to_string(), true)));
        assert_eq!(read("failed it is dark"), Ok(Asked::Failed("it is dark".to_string())));
    }

    #[test]
    fn it_refuses_the_rest() {
        for wrong in ["", "shot ../out", "shot", "move 1", "move 1001 0", "up all", "passed almost", "sing"] {
            assert!(read(wrong).is_err(), "{wrong:?}");
        }
    }
}
