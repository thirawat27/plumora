//! The processor: what it is called, how fast it goes now, and how much there is to do.

use std::path::Path;
use std::time::Duration;

use crate::small::{number, text};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chip {
    pub model: Option<String>,
    /// In megahertz, one for each that tells it.
    pub clocks: Vec<u32>,
    /// How many wanted to work in the last 1, 5 and 15 minutes.
    pub load: Option<[f32; 3]>,
    /// Since the computer began.
    pub uptime: Option<Duration>,
    /// Of all processes.
    pub threads: Option<u32>,
}

pub fn chip(processes: &Path, system: &Path, numbers: &[usize]) -> Chip {
    let about = text(&processes.join("cpuinfo")).unwrap_or_default();
    let own = |number_of: &usize| {
        let file = system.join(format!("devices/system/cpu/cpu{number_of}/cpufreq/scaling_cur_freq"));
        number(&file).filter(|clock| *clock > 0).map(|clock| (clock / 1000) as u32)
    };
    let mut clocks: Vec<u32> = numbers.iter().filter_map(own).collect();
    if clocks.is_empty() {
        clocks = clocks_of(&about);
    }
    let (load, threads) = text(&processes.join("loadavg")).map(|text| load(&text)).unwrap_or_default();
    Chip {
        // Small computers say here what they are, and only its maker knows what the processor is called.
        model: model(&about).or_else(|| text(&system.join("firmware/devicetree/base/model"))),
        clocks,
        load,
        uptime: text(&processes.join("uptime")).and_then(|text| uptime(&text)),
        threads,
    }
}

fn values<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    let of =
        move |line: &'a str| line.split_once(':').filter(|(is, _)| is.trim() == name).map(|(_, value)| value.trim());
    text.lines().filter_map(of).filter(|value| !value.is_empty())
}

fn model(text: &str) -> Option<String> {
    let name = values(text, "model name").chain(values(text, "Model")).chain(values(text, "Hardware")).next()?;
    // `Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz`
    let name = name.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let name = name.split(" @ ").next()?.split_whitespace().filter(|word| *word != "CPU");
    Some(name.collect::<Vec<_>>().join(" ")).filter(|name| !name.is_empty())
}

fn clocks_of(text: &str) -> Vec<u32> {
    let all = values(text, "cpu MHz").filter_map(|value| value.parse::<f32>().ok());
    all.filter(|clock| *clock >= 1.0).map(|clock| clock.round() as u32).collect()
}

/// `0.20 0.18 0.12 1/813 11206`: the load, and how many threads there are.
fn load(text: &str) -> (Option<[f32; 3]>, Option<u32>) {
    let mut words = text.split_whitespace();
    let mut next = || words.next()?.parse::<f32>().ok();
    let load = (|| Some([next()?, next()?, next()?]))();
    let threads = text.split_whitespace().nth(3).and_then(|word| word.split_once('/')?.1.parse().ok());
    (load, threads)
}

fn uptime(text: &str) -> Option<Duration> {
    Duration::try_from_secs_f64(text.split_whitespace().next()?.parse().ok()?).ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::Duration;

    use super::{Chip, chip, clocks_of, load, model, uptime};
    use crate::small::copy;

    const LAPTOP: &str = "processor\t: 0\nvendor_id\t: GenuineIntel\nmodel\t\t: 142\n\
        model name\t: Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz\ncpu MHz\t\t: 799.998\n\n\
        processor\t: 1\nmodel name\t: Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz\ncpu MHz\t\t: 3700.1\n";

    #[test]
    fn a_processor_has_a_short_name() {
        assert_eq!(model(LAPTOP).as_deref(), Some("Intel Core i7-8550U"));
        let amd = "model name\t: AMD Ryzen 9 7950X 16-Core Processor\n";
        assert_eq!(model(amd).as_deref(), Some("AMD Ryzen 9 7950X 16-Core Processor"));
        let board = "processor\t: 0\nBogoMIPS\t: 108.00\n\nRevision\t: c03115\nModel\t\t: Raspberry Pi 4 Model B\n";
        assert_eq!(model(board).as_deref(), Some("Raspberry Pi 4 Model B"));
        assert_eq!((model(""), model("model name\t:\n"), model("odd")), (None, None, None));
        assert_eq!((clocks_of(LAPTOP), clocks_of("cpu MHz : x\ncpu MHz : 0.0\n")), (vec![800, 3700], vec![]));
    }

    #[test]
    fn what_there_is_to_do() {
        assert_eq!(load("0.20 1.18 12.50 1/813 11206\n"), (Some([0.2, 1.18, 12.5]), Some(813)));
        assert_eq!((load("0.20 x"), load("")), ((None, None), (None, None)));
        assert_eq!(uptime("3725.41 9000.00\n"), Some(Duration::from_millis(3_725_410)));
        assert_eq!((uptime("-1"), uptime("")), (None, None));
    }

    #[test]
    fn the_system_knows_better_how_fast_it_is() {
        let folder = copy(
            "chip",
            &[
                ("cpuinfo", LAPTOP),
                ("devices/system/cpu/cpu0/cpufreq/scaling_cur_freq", "1200000\n"),
                ("devices/system/cpu/cpu2/cpufreq/scaling_cur_freq", "4300000\n"),
                ("devices/system/cpu/cpu3/cpufreq/scaling_cur_freq", "<unknown>\n"),
            ],
        );
        assert_eq!(chip(&folder, &folder, &[0, 2, 3]).clocks, [1200, 4300]);
        // The first one is switched off, and the others tell nothing there.
        assert_eq!(chip(&folder, Path::new("/nowhere"), &[1]).clocks, [800, 3700]);
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(chip(Path::new("/nowhere"), Path::new("/nowhere"), &[0]), Chip::default());
    }
}
