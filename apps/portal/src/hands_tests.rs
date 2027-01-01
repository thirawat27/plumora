use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;

use plumora_link::{CastDoes, Stream};
use reis::ei::{self, button::ButtonState, keyboard::KeyState};
use reis::event::{Device, DeviceCapability as Can, EiConvertEventIterator, EiEvent};

use super::{Ground, grounds, point};

fn stream(number: u32, place: Option<(i32, i32)>) -> Stream {
    Stream { number, size: (100, 50), place }
}

#[test]
fn a_point_belongs_to_the_screen_below_it() {
    let all: Vec<Ground> = grounds(&[stream(7, Some((-100, 0))), stream(8, None), stream(9, Some((0, 10)))]);
    assert_eq!(all.iter().map(|ground| ground.place).collect::<Vec<_>>(), [(0, 0), (100, 10)]);
    assert_eq!(point(&all, (20.0, 30.0)), Some(CastDoes::MoveTo { stream: 7, x: 20.0, y: 30.0 }));
    assert_eq!(point(&all, (100.0, 30.0)), Some(CastDoes::MoveTo { stream: 9, x: 0.0, y: 20.0 }));
    assert_eq!(point(&all, (120.0, 5.0)), None);
    assert_eq!(point(&all, (f32::NAN, 5.0)), None);
}

/// A program that is far away.
pub struct Distant {
    context: ei::Context,
    events: EiConvertEventIterator,
}

impl Distant {
    pub fn new(hands: OwnedFd) -> Self {
        let context = ei::Context::new(UnixStream::from(hands)).unwrap();
        let (_, events) = context.handshake_blocking("far", ei::handshake::ContextType::Sender).unwrap();
        Self { context, events }
    }

    /// Nothing when it has ended.
    fn next(&mut self) -> Option<EiEvent> {
        self.events.next()?.ok()
    }

    /// Waits until it can use so many.
    pub fn devices(&mut self, count: usize) -> Vec<Device> {
        let mut all = Vec::new();
        while all.len() < count {
            match self.next().unwrap() {
                EiEvent::SeatAdded(it) => {
                    it.seat.bind_capabilities(
                        Can::Pointer | Can::PointerAbsolute | Can::Keyboard | Can::Scroll | Can::Button,
                    );
                    self.context.flush().unwrap();
                }
                EiEvent::DeviceResumed(it) => all.push(it.device),
                _ => {}
            }
        }
        all
    }

    /// Returns what has to come of it.
    pub fn work(&self, devices: &[Device]) -> Vec<CastDoes> {
        let with = |can| devices.iter().find(|device| device.has_capability(can)).unwrap();
        let (near, far, keys) = (with(Can::Pointer), with(Can::PointerAbsolute), with(Can::Keyboard));
        devices.iter().for_each(|device| device.device().start_emulating(1, 1));
        let frame = |device: &Device| device.device().frame(1, 1);
        near.interface::<ei::Pointer>().unwrap().motion_relative(1.5, -2.0);
        frame(near);
        let region = &far.regions()[0];
        assert_eq!((region.x, region.y, region.width, region.height), (0, 0, 1366, 768));
        assert_eq!(region.mapping_id.as_deref(), Some("42"));
        far.interface::<ei::PointerAbsolute>().unwrap().motion_absolute(10.5, 20.0);
        frame(far);
        far.interface::<ei::Button>().unwrap().button(272, ButtonState::Press);
        frame(far);
        // Two halves of a step are one.
        for _ in 0..2 {
            near.interface::<ei::Scroll>().unwrap().scroll_discrete(0, 60);
            frame(near);
        }
        keys.interface::<ei::Keyboard>().unwrap().key(30, KeyState::Press);
        frame(keys);
        self.context.flush().unwrap();
        vec![
            CastDoes::Move(1.5, -2.0),
            CastDoes::MoveTo { stream: 42, x: 10.5, y: 20.0 },
            CastDoes::Button { button: 272, is_down: true },
            CastDoes::Turn { is_across: false, steps: 1 },
            CastDoes::Key { key: 30, is_down: true },
        ]
    }

    pub fn has_ended(&mut self) -> bool {
        while self.next().is_some() {}
        true
    }
}
