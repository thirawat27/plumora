//! The graphics cards, as far as the kernel tells of them in files. Some makers tell only their own library, and those are
//! missing here.

use std::fs;
use std::path::Path;

use crate::small::{names, number, text};

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// As the kernel calls it, such as `card0`.
    pub name: String,
    /// Who has made it.
    pub maker: Option<&'static str>,
    /// Between 0 and 1.
    pub busy: Option<f32>,
    /// Of its own, in bytes: what is used, and what there is.
    pub memory: Option<(u64, u64)>,
    /// How fast it goes, and how fast it can, in megahertz.
    pub clock: Option<(u32, Option<u32>)>,
}

pub fn cards(system: &Path) -> Vec<Card> {
    let folder = system.join("class/drm");
    // `card0-HDMI-A-1` is where a screen is connected.
    let is_card = |name: &String| {
        name.strip_prefix("card").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|sign| sign.is_ascii_digit()))
    };
    names(&folder).into_iter().filter(is_card).filter_map(|name| card(&folder.join(&name), name)).collect()
}

fn card(folder: &Path, name: String) -> Option<Card> {
    let device = folder.join("device");
    let maker = match text(&device.join("vendor")).as_deref() {
        Some("0x1002") => Some("AMD"),
        Some("0x8086") => Some("Intel"),
        Some("0x10de") => Some("NVIDIA"),
        _ => None,
    };
    let busy = number(&device.join("gpu_busy_percent")).filter(|busy| *busy <= 100).map(|busy| busy as f32 / 100.0);
    let all = number(&device.join("mem_info_vram_total")).filter(|all| *all > 0);
    let memory = all.and_then(|all| Some((number(&device.join("mem_info_vram_used"))?.min(all), all)));
    // Two drivers of Intel, and the older of them with two generations of files. AMD has a list with a star in it.
    let ways = [
        ("gt/gt0/rps_act_freq_mhz", "gt/gt0/rps_max_freq_mhz"),
        ("gt_act_freq_mhz", "gt_max_freq_mhz"),
        ("device/tile0/gt0/freq0/act_freq", "device/tile0/gt0/freq0/max_freq"),
    ];
    let clock = ways.into_iter().find_map(|(now, most)| {
        let most = number(&folder.join(most)).filter(|most| *most > 0).map(|most| most as u32);
        // It tells 0 while it sleeps.
        Some((number(&folder.join(now))? as u32, most))
    });
    let clock = clock.or_else(|| steps(&fs::read_to_string(device.join("pp_dpm_sclk")).ok()?));
    let is_known = busy.is_some() || memory.is_some() || clock.is_some();
    is_known.then_some(Card { name, maker, busy, memory, clock })
}

/// `0: 500Mhz`, `1: 800Mhz *`, `2: 2100Mhz`: the star is at the one of now.
fn steps(text: &str) -> Option<(u32, Option<u32>)> {
    let of = |line: &str| {
        let value = line.split_once(':')?.1.split_whitespace().next()?;
        value.to_lowercase().strip_suffix("mhz")?.parse::<u32>().ok()
    };
    let now = text.lines().find(|line| line.trim_end().ends_with('*')).and_then(of)?;
    Some((now, text.lines().filter_map(of).max()))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{Card, cards, steps};
    use crate::small::copy;

    #[test]
    fn cards_tell_what_they_want() {
        let folder = copy(
            "cards",
            &[
                ("class/drm/card0/device/vendor", "0x8086\n"),
                ("class/drm/card0/gt_act_freq_mhz", "0\n"),
                ("class/drm/card0/gt_max_freq_mhz", "1150\n"),
                ("class/drm/card0-HDMI-A-1/status", "connected\n"),
                ("class/drm/card1/device/vendor", "0x1002\n"),
                ("class/drm/card1/device/gpu_busy_percent", "42\n"),
                ("class/drm/card1/device/mem_info_vram_total", "8573157376\n"),
                ("class/drm/card1/device/mem_info_vram_used", "1073741824\n"),
                ("class/drm/card1/device/pp_dpm_sclk", "0: 500Mhz \n1: 800Mhz *\n2: 2100Mhz \n"),
                // This one tells nothing but its maker.
                ("class/drm/card2/device/vendor", "0x10de\n"),
                ("class/drm/card3/device/vendor", "0x8086\n"),
                ("class/drm/card3/device/tile0/gt0/freq0/act_freq", "1300\n"),
                ("class/drm/renderD128/device/vendor", "0x1002\n"),
            ],
        );
        let all = cards(&folder);
        fs::remove_dir_all(folder).unwrap();
        let card = |name: &str, maker, busy, memory, clock| Card { name: name.into(), maker, busy, memory, clock };
        let wanted = [
            card("card0", Some("Intel"), None, None, Some((0, Some(1150)))),
            card("card1", Some("AMD"), Some(0.42), Some((1 << 30, 8_573_157_376)), Some((800, Some(2100)))),
            card("card3", Some("Intel"), None, None, Some((1300, None))),
        ];
        assert_eq!(all, wanted);
        assert!(cards(Path::new("/nowhere")).is_empty());
    }

    #[test]
    fn a_list_without_a_star_says_nothing() {
        assert_eq!((steps("0: 500Mhz\n"), steps(""), steps("odd *")), (None, None, None));
    }
}
