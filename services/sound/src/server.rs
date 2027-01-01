//! A connection to the server for sound. One asks, and another one hears what changes, so that no change ever comes
//! where an answer should.

use std::fs;
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, Command, CommandReply, MAX_VERSION, Prop, Props, ProtocolError, SetClientNameReply,
    SubscriptionMask,
};

/// A server that is busy gets so long for an answer.
const PATIENCE: Duration = Duration::from_secs(5);
const COOKIE: usize = 256;

pub type Result<T> = std::result::Result<T, ProtocolError>;

pub struct Server {
    socket: BufReader<UnixStream>,
    version: u16,
    last: u32,
}

impl Server {
    pub fn reach(place: Option<&Path>) -> Result<Self> {
        let usual = || pulseaudio::socket_path_from_env().unwrap_or_else(|| PathBuf::from("pulse/native"));
        let place = place.map_or_else(usual, Path::to_path_buf);
        let socket = UnixStream::connect(place)?;
        socket.set_read_timeout(Some(PATIENCE))?;
        socket.set_write_timeout(Some(PATIENCE))?;
        let mut server = Self { socket: BufReader::new(socket), version: MAX_VERSION, last: 0 };
        let cookie = pulseaudio::cookie_path_from_env().and_then(|path| fs::read(path).ok());
        // Where there is none the person counts, but without something of this length PulseAudio ends the talk.
        let cookie = cookie.filter(|cookie| cookie.len() == COOKIE).unwrap_or_else(|| vec![0; COOKIE]);
        let greeting = AuthParams { version: MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        let answer: AuthReply = server.ask(&Command::Auth(greeting))?;
        server.version = answer.version.min(MAX_VERSION);
        let mut own = Props::new();
        own.set(Prop::ApplicationName, c"Plumora");
        let _: SetClientNameReply = server.ask(&Command::SetClientName(own))?;
        Ok(server)
    }

    pub fn ask<T: CommandReply>(&mut self, what: &Command) -> Result<T> {
        let number = self.send(what)?;
        let (answered, answer) = protocol::read_reply_message(&mut self.socket, self.version)?;
        if answered == number { Ok(answer) } else { Err(ProtocolError::Invalid("the answer to another".into())) }
    }

    /// For what has no answer but that it is done.
    pub fn act(&mut self, what: &Command) -> Result<()> {
        self.send(what)?;
        protocol::read_ack_message(&mut self.socket).map(drop)
    }

    fn send(&mut self, what: &Command) -> Result<u32> {
        self.last += 1;
        protocol::write_command_message(self.socket.get_mut(), self.last, what, self.version)?;
        Ok(self.last)
    }

    /// Sends what is to be played.
    pub fn give(&mut self, channel: u32, samples: &[u8]) -> Result<()> {
        protocol::write_memblock(self.socket.get_mut(), channel, samples, 0)
    }

    /// What it says next by itself.
    pub fn hear(&mut self) -> Result<Command> {
        protocol::read_command_message(&mut self.socket, self.version).map(|(_, said)| said)
    }

    /// Calls `changed` for each change until it is no use any more, or the server ends.
    pub fn listen(mut self, mut changed: impl FnMut() -> bool) -> Result<()> {
        let all = SubscriptionMask::SINK
            | SubscriptionMask::SOURCE
            | SubscriptionMask::SINK_INPUT
            | SubscriptionMask::SOURCE_OUTPUT
            | SubscriptionMask::SERVER;
        self.act(&Command::Subscribe(all))?;
        self.socket.get_ref().set_read_timeout(None)?;
        while changed() {
            protocol::read_command_message(&mut self.socket, self.version)?;
        }
        Ok(())
    }
}
