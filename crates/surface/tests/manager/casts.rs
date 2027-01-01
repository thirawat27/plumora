//! Moving pictures of a screen and of windows.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use plumora_surface::{Cast, CastOf, CastPicture, CastSaid, CastTo, Client};

use crate::support::{Manager, until};

enum Heard {
    Said(CastSaid),
    /// The size, and the color of the pixel in the middle.
    Picture((u32, u32), [u8; 3]),
}

fn cast(client: &Client, of: CastOf) -> (Cast, Receiver<Heard>) {
    let (sender, heard) = channel();
    let pictures = sender.clone();
    let keeps = move |picture: CastPicture<'_>| {
        let (wide, high) = picture.size;
        let at = (high / 2 * wide + wide / 2) as usize * 4;
        let _ = pictures.send(Heard::Picture(picture.size, picture.pixels[at..at + 3].try_into().unwrap()));
    };
    let to = CastTo::Keeper { rate: 30, keeps: Box::new(keeps) };
    let cast = client.cast(of, false, to, move |said| drop(sender.send(Heard::Said(said)))).unwrap();
    (cast, heard)
}

fn hear(heard: &Receiver<Heard>) -> Heard {
    heard.recv_timeout(Duration::from_secs(8)).expect("nothing comes")
}

fn picture(heard: &Receiver<Heard>) -> ((u32, u32), [u8; 3]) {
    loop {
        match hear(heard) {
            Heard::Picture(size, color) => return (size, color),
            Heard::Said(CastSaid::Size(_)) => {}
            Heard::Said(other) => panic!("{other:?}"),
        }
    }
}

#[test]
fn what_is_shown_can_change_and_go_while_it_runs() {
    let manager = Manager::start("");
    let mut client = manager.connect();
    client.follow_windows();
    let window = manager.open("White", "org.a.White");
    until(&mut client, |client| client.windows().iter().any(|it| it.title == "White"));
    let (screen, white) = (client.screens()[0].clone(), client.windows()[0].id);
    let (cast, heard) = cast(&client, CastOf::Screen(screen.id));
    let (size, _) = picture(&heard);
    assert_eq!(Some(size), screen.size);

    client.recast(&cast, CastOf::Window(white)).unwrap();
    while picture(&heard) != ((200, 100), [255; 3]) {}
    window.end();
    while !matches!(hear(&heard), Heard::Said(CastSaid::Gone)) {}
    // It goes on with something else.
    client.recast(&cast, CastOf::Screen(screen.id)).unwrap();
    while picture(&heard).0 != size {}
    drop(cast);
    while heard.recv_timeout(Duration::from_secs(5)).is_ok() {}
}
