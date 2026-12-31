//! Popups beside a layer.

use std::time::{Duration, Instant};

use crate::support::Manager;
use plumora_surface::{Area, Client, Depth, Edges, Event, Keys, Layer, LayerId, Popup, Side};

/// Hears events until one is about this layer or popup and is no pointer.
fn wait_for(client: &mut Client, id: LayerId) -> Event {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < end, "it takes too long");
        let events = client.wait(Some(end), &[]).unwrap();
        let is_it = |event: &Event| matches!(event, Event::Resized(of) | Event::Closed(of) if *of == id);
        if let Some(event) = events.into_iter().find(is_it) {
            return event;
        }
    }
}

#[test]
fn a_popup_opens_and_moves_beside_a_layer() {
    let manager = Manager::start("");
    let mut client = manager.connect();
    let edges = Edges { bottom: true, left: true, right: true, top: false };
    let screen = client.screens()[0].id;
    let layer = client.open(&Layer {
        name: "bar",
        screen,
        depth: Depth::Top,
        edges,
        size: (0, 76),
        keeps: 66,
        keys: Keys::Never,
    });
    assert_eq!(wait_for(&mut client, layer), Event::Resized(layer));
    let around = Area::new(20, 10, 44, 56);
    let mut popup = Popup { on: layer, around, side: Side::Above, size: (300, 200), takes_clicks: true };
    let id = client.open_popup(&popup).unwrap();
    assert_eq!(wait_for(&mut client, id), Event::Resized(id));
    assert_eq!(client.size(id).unwrap().0, (300, 200));
    popup.size = (120, 40);
    popup.around.x = 900;
    assert!(client.change_popup(id, &popup));
    assert_eq!(wait_for(&mut client, id), Event::Resized(id));
    assert_eq!(client.size(id).unwrap().0, (120, 40));
    let inner = client.open_popup(&Popup { on: id, side: Side::Right, ..popup.clone() }).unwrap();
    assert_eq!(wait_for(&mut client, inner), Event::Resized(inner));
    client.close(inner);
    client.close(id);
    client.close(layer);
    assert_eq!(client.open_popup(&popup), None);
    client.wait(Some(Instant::now() + Duration::from_millis(100)), &[]).unwrap();
}
