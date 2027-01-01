//! An alarm with a stand-in for the server.

use std::io::{BufReader, Read};
use std::os::unix::net::UnixListener;
use std::sync::mpsc::channel;
use std::time::Duration;
use std::{env, fs, process, thread};

use plumora_sound::{Playing, Tune};
use pulseaudio::protocol::{
    self, AuthReply, Command, CreatePlaybackStreamReply, Request, SampleFormat, SetClientNameReply,
};

const VERSION: u16 = 35;

#[test]
fn a_tune_is_played_as_long_as_somebody_wants_it() {
    let place = env::temp_dir().join(format!("plumora-play-{}", process::id()));
    let _ = fs::remove_file(&place);
    let listener = UnixListener::bind(&place).unwrap();
    let (heard, plays) = channel();
    thread::spawn(move || {
        let mut to = listener.accept().unwrap().0;
        let mut from = BufReader::new(to.try_clone().unwrap());
        loop {
            let (number, command) = protocol::read_command_message(&mut from, VERSION).unwrap();
            macro_rules! reply {
                ($what:expr) => {
                    protocol::write_reply_message(&mut to, number, $what, VERSION).unwrap()
                };
            }
            match command {
                Command::Auth(_) => reply!(&AuthReply { version: VERSION, use_memfd: false, use_shm: false }),
                Command::SetClientName(_) => reply!(&SetClientNameReply { client_id: 1 }),
                Command::CreatePlaybackStream(stream) => {
                    assert_eq!((stream.sample_spec.format, stream.sample_spec.channels), (SampleFormat::S16Le, 1));
                    let (sample_spec, channel_map) = (stream.sample_spec, stream.channel_map);
                    let requested_bytes = 4000;
                    reply!(&CreatePlaybackStreamReply {
                        channel: 5,
                        requested_bytes,
                        sample_spec,
                        channel_map,
                        ..CreatePlaybackStreamReply::default()
                    });
                    break;
                }
                other => panic!("{other:?}"),
            }
        }
        // It ends by going.
        while let Ok(about) = protocol::read_descriptor(&mut from) {
            let mut samples = vec![0; about.length as usize];
            from.read_exact(&mut samples).unwrap();
            let is_loud = samples.as_chunks::<2>().0.iter().any(|sample| i16::from_le_bytes(*sample) > 1000);
            let _ = heard.send((about.channel, samples.len(), is_loud));
            thread::sleep(Duration::from_millis(5));
            let more = Command::Request(Request { channel: 5, length: 6000 });
            if protocol::write_command_message(&mut to, u32::MAX, &more, VERSION).is_err() {
                break;
            }
        }
    });
    let playing = Playing::start(Some(place.clone()), Tune::Bells, Duration::from_secs(60));
    let next = || plays.recv_timeout(Duration::from_secs(10));
    assert_eq!(next(), Ok((5, 4000, true)));
    assert_eq!(next(), Ok((5, 6000, true)));
    drop(playing);
    // What was asked for before can still come, and then the other side is gone.
    while next().is_ok() {}
    assert!(plays.try_recv().is_err());
    fs::remove_file(place).unwrap();
}

#[test]
fn without_a_server_it_says_why() {
    let place = env::temp_dir().join(format!("plumora-no-sound-{}", process::id()));
    assert!(plumora_sound::play_once(Some(&place), plumora_sound::Chime::Message).is_err());
}
