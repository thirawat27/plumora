//! What the server says, and what the desktop shows of it.

use std::ffi::{CStr, CString};

use plumora_base::clean;
use plumora_link::{Device, Level, Player, Sound, Source};
use pulseaudio::protocol::{
    ChannelVolume, Command, Props, ServerInfo, SinkInfo, SinkInputInfo, SourceInfo, SourceOutputInfo, Volume,
};

use crate::server::{Result, Server};

/// Nobody has more of anything.
const MOST: usize = 64;
/// Louder than this nothing gets.
const LOUDEST: u16 = 150;
/// What PulseAudio and PipeWire offer when there is no real device.
const NOTHING: &str = "auto_null";

#[derive(Default)]
pub struct All {
    server: ServerInfo,
    outputs: Vec<SinkInfo>,
    inputs: Vec<SourceInfo>,
    players: Vec<SinkInputInfo>,
    listeners: Vec<SourceOutputInfo>,
}

impl All {
    pub fn ask(server: &mut Server) -> Result<Self> {
        let mut all = Self {
            server: server.ask(&Command::GetServerInfo)?,
            outputs: server.ask(&Command::GetSinkInfoList)?,
            inputs: server.ask(&Command::GetSourceInfoList)?,
            players: server.ask(&Command::GetSinkInputInfoList)?,
            listeners: server.ask(&Command::GetSourceOutputInfoList)?,
        };
        // What an output plays can be heard too, but it is no microphone.
        all.inputs.retain(|input| input.monitor_of_sink_index.is_none());
        all.outputs.truncate(MOST);
        all.inputs.truncate(MOST);
        all.players.truncate(MOST);
        all.listeners.truncate(MOST);
        Ok(all)
    }

    pub fn told(&self) -> Sound {
        let device = |id: &CStr, name: Option<&CString>, levels: &ChannelVolume, muted, chosen: Option<&CString>| {
            let (id, is_chosen) = (id.to_string_lossy().into_owned(), chosen.is_some_and(|chosen| **chosen == *id));
            let name = name.map(|name| clean(&name.to_string_lossy())).filter(|name| !name.is_empty());
            let is_real = !id.starts_with(NOTHING);
            let name = name.unwrap_or_else(|| clean(&id));
            is_real.then_some(Device { id, name, level: level(levels, muted), is_chosen })
        };
        let (output, input) = (self.server.default_sink_name.as_ref(), self.server.default_source_name.as_ref());
        let outputs = self.outputs.iter();
        let inputs = self.inputs.iter();
        let is_microphone =
            |listener: &&SourceOutputInfo| self.inputs.iter().any(|input| input.index == listener.source_index);
        let mut listeners: Vec<String> = self
            .listeners
            .iter()
            .filter(is_microphone)
            // One that only shows how loud it is has this.
            .filter(|listener| listener.resample_method.as_deref() != Some(c"peaks"))
            .map(|listener| name(&listener.props, &listener.name))
            .collect();
        listeners.sort_unstable();
        listeners.dedup();
        Sound {
            outputs: outputs
                .filter_map(|it| device(&it.name, it.description.as_ref(), &it.cvolume, it.muted, output))
                .collect(),
            inputs: inputs
                .filter_map(|it| device(&it.name, it.description.as_ref(), &it.cvolume, it.muted, input))
                .collect(),
            players: self.players.iter().filter(|player| is_seen(player)).map(player).collect(),
            listeners,
        }
    }

    pub fn levels(&self, source: &Source) -> Option<&ChannelVolume> {
        let is = |name: &CString, id: &String| name.as_bytes() == id.as_bytes();
        match source {
            Source::Output(id) => self.outputs.iter().find(|it| is(&it.name, id)).map(|it| &it.cvolume),
            Source::Input(id) => self.inputs.iter().find(|it| is(&it.name, id)).map(|it| &it.cvolume),
            Source::Player(number) => self.players.iter().find(|it| it.index == *number).map(|it| &it.cvolume),
        }
    }
}

/// Short sounds such as that of a message come and go too fast to be of use.
fn is_seen(player: &SinkInputInfo) -> bool {
    player.has_volume && player.volume_writable && word(&player.props, c"media.role") != "event"
}

fn player(player: &SinkInputInfo) -> Player {
    let names =
        [c"pipewire.access.portal.app_id", c"application.id", c"application.icon_name", c"application.process.binary"];
    let program = names.into_iter().map(|name| word(&player.props, name)).find(|name| !name.is_empty());
    Player {
        number: player.index,
        program: program.unwrap_or_default(),
        name: name(&player.props, &player.name),
        title: clean(&player.name.to_string_lossy()),
        level: level(&player.cvolume, player.muted),
    }
}

fn word(props: &Props, name: &CStr) -> String {
    let bytes = props.get_bytes(name).unwrap_or_default();
    clean(&String::from_utf8_lossy(bytes.strip_suffix(b"\0").unwrap_or(bytes)))
}

fn name(props: &Props, other: &CStr) -> String {
    let names = [c"application.name", c"application.process.binary"].map(|name| word(props, name));
    names.into_iter().find(|name| !name.is_empty()).unwrap_or_else(|| clean(&other.to_string_lossy()))
}

fn level(levels: &ChannelVolume, is_silent: bool) -> Level {
    let loudest = levels.channels().iter().map(Volume::as_u32).max().unwrap_or(0);
    let part = f64::from(loudest) / f64::from(Volume::NORM.as_u32()) * 100.0;
    Level { loud: part.round().min(f64::from(u16::MAX)) as u16, is_silent }
}

/// The loudest side gets this, and the others keep their share.
pub fn louder(before: &ChannelVolume, loud: u16) -> ChannelVolume {
    let wanted = f64::from(loud.min(LOUDEST)) / 100.0 * f64::from(Volume::NORM.as_u32());
    let loudest = before.channels().iter().map(Volume::as_u32).max().unwrap_or(0);
    let mut after = ChannelVolume::empty();
    for one in before.channels() {
        // After silence all sides are alike.
        let share = if loudest == 0 { 1.0 } else { f64::from(one.as_u32()) / f64::from(loudest) };
        after.push(Volume::from_u32_clamped((wanted * share).round() as u32));
    }
    after
}

#[cfg(test)]
mod tests {
    use plumora_link::Level;
    use pulseaudio::protocol::{ChannelVolume, Volume};

    use super::{level, louder};

    fn levels(all: &[u32]) -> ChannelVolume {
        let mut levels = ChannelVolume::empty();
        all.iter().for_each(|one| levels.push(Volume::from_u32_clamped(*one)));
        levels
    }

    #[test]
    fn the_loudest_side_counts_and_the_others_keep_their_share() {
        let before = levels(&[0x8000, 0x4000]);
        assert_eq!(level(&before, true), Level { loud: 50, is_silent: true });
        assert_eq!(louder(&before, 100).channels(), levels(&[0x10000, 0x8000]).channels());
        assert_eq!(louder(&levels(&[0, 0]), 50).channels(), levels(&[0x8000, 0x8000]).channels());
        assert_eq!(louder(&before, 0).channels(), levels(&[0, 0]).channels());
        assert_eq!(level(&louder(&before, u16::MAX), false).loud, 150);
        assert_eq!(level(&levels(&[]), false).loud, 0);
    }

    #[test]
    fn each_step_stays_as_it_was_set() {
        let mut now = levels(&[0x10000, 0xC000]);
        for loud in (1..=150).rev() {
            now = louder(&now, loud);
            assert_eq!(level(&now, false).loud, loud);
        }
    }
}
