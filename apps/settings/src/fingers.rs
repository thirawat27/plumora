//! The fingers that a reader knows, as fprintd keeps them, and how it learns another one.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use plumora_look::words::to_say;
use zbus::{Connection, Message, OwnedObjectPath, OwnedVariant, connection};

use crate::service::{LONG_PATIENCE, Why, why};

const NAME: &str = "net.reactivated.Fprint";
const PLACE: &str = "/net/reactivated/Fprint/Manager";
const MANAGER: &str = "net.reactivated.Fprint.Manager";
const DEVICE: &str = "net.reactivated.Fprint.Device";

/// As fprintd calls them, and as people do.
pub const FINGERS: [(&str, &str); 10] = [
    ("right-index-finger", to_say("Right index finger")),
    ("left-index-finger", to_say("Left index finger")),
    ("right-thumb", to_say("Right thumb")),
    ("left-thumb", to_say("Left thumb")),
    ("right-middle-finger", to_say("Right middle finger")),
    ("left-middle-finger", to_say("Left middle finger")),
    ("right-ring-finger", to_say("Right ring finger")),
    ("left-ring-finger", to_say("Left ring finger")),
    ("right-little-finger", to_say("Right little finger")),
    ("left-little-finger", to_say("Left little finger")),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fingers {
    pub reader: String,
    /// How often it wants to see a finger to learn it.
    pub times: u32,
    /// A finger is drawn over it, and not laid on it.
    pub is_drawn: bool,
    /// Their places in [`FINGERS`].
    pub known: Vec<usize>,
}

/// Nothing without a reader.
pub fn read(connection: &Connection) -> zbus::Result<Option<Fingers>> {
    let reader = match call(connection, PLACE, MANAGER, "GetDefaultDevice", &()) {
        Ok(reader) => reader.body().deserialize::<OwnedObjectPath>()?.to_string(),
        Err(error) if says(&error, "NoSuchDevice") => return Ok(None),
        Err(error) => return Err(error),
    };
    let ask = |name: &str| -> zbus::Result<OwnedVariant> {
        let told = call(connection, &reader, "org.freedesktop.DBus.Properties", "Get", &(DEVICE, name))?;
        told.body().deserialize()
    };
    let times = ask("num-enroll-stages").ok().and_then(|is| i32::try_from(&*is).ok());
    let is_drawn = ask("scan-type").is_ok_and(|is| <&str>::try_from(&*is) == Ok("swipe"));
    let known = match call(connection, &reader, DEVICE, "ListEnrolledFingers", &("",)) {
        Ok(known) => known.body().deserialize::<Vec<String>>()?,
        Err(error) if says(&error, "NoEnrolledPrints") => Vec::new(),
        Err(error) => return Err(error),
    };
    let known = (0..FINGERS.len()).filter(|place| known.iter().any(|name| name == FINGERS[*place].0)).collect();
    let times = times.and_then(|times| u32::try_from(times).ok()).unwrap_or_default();
    Ok(Some(Fingers { reader, times, is_drawn, known }))
}

pub fn forget_finger(connection: &Connection, reader: &str, finger: usize) -> zbus::Result<()> {
    call(connection, reader, DEVICE, "Claim", &("",))?;
    let done = call(connection, reader, DEVICE, "DeleteEnrolledFinger", &(FINGERS[finger].0,));
    // It goes free with the connection, too.
    let _ = call(connection, reader, DEVICE, "Release", &());
    done.map(drop)
}

fn says(error: &zbus::Error, name: &str) -> bool {
    plumora_bus::refusal(error).is_some_and(|(is, _)| is.rsplit('.').next() == Some(name))
}

fn call<B>(connection: &Connection, place: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(NAME), place, Some(interface), what, about))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// Somebody may have to type a password first.
    #[default]
    Begins,
    /// It has seen the finger so often, and may say why once was not enough.
    Shows(u32, Option<&'static str>),
    Done,
    Failed(Why),
}

/// The reader learns a finger as long as somebody has this.
pub struct Learning {
    pub finger: usize,
    step: Arc<Mutex<Step>>,
    events: Sender<Option<Message>>,
}

impl Learning {
    pub fn begin(reader: String, finger: usize) -> Self {
        Self::with(connection::Builder::system, reader, finger)
    }

    fn with<'a>(bus: impl FnOnce() -> connection::Builder<'a> + Send + 'static, reader: String, finger: usize) -> Self {
        let step = Arc::new(Mutex::new(Step::Begins));
        let (events, heard) = channel();
        let (tell, told) = (events.clone(), Arc::clone(&step));
        thread::spawn(move || {
            let say = |step| *told.lock().unwrap_or_else(PoisonError::into_inner) = step;
            let rule = format!("type='signal',sender='{NAME}',path='{reader}',member='EnrollStatus'");
            let begun = plumora_bus::begin_within(LONG_PATIENCE, bus(), &[rule], &tell, |event| event);
            let done = begun.map_err(|error| why(&error)).and_then(|connection| {
                let done = learn(&connection, &reader, FINGERS[finger].0, &heard, &say);
                // The reader is free with this, whatever became of it.
                plumora_bus::end(connection);
                done
            });
            say(done.map_or_else(Step::Failed, |()| Step::Done));
        });
        Self { finger, step, events }
    }

    pub fn step(&self) -> Step {
        self.step.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Learning {
    fn drop(&mut self) {
        let _ = self.events.send(None);
    }
}

fn learn(
    connection: &Connection,
    reader: &str,
    finger: &str,
    heard: &Receiver<Option<Message>>,
    say: &dyn Fn(Step),
) -> Result<(), Why> {
    let ask = |what: &str, about: &str| {
        let done = if about.is_empty() && what != "Claim" {
            call(connection, reader, DEVICE, what, &())
        } else {
            call(connection, reader, DEVICE, what, &(about,))
        };
        done.map(drop).map_err(|error| why(&error))
    };
    ask("Claim", "")?;
    ask("EnrollStart", finger)?;
    let mut seen = 0;
    say(Step::Shows(seen, None));
    let done = loop {
        // Nobody wants it any more, or the bus has gone.
        let Ok(Some(signal)) = heard.recv() else { break Ok(()) };
        let Ok((result, is_over)) = signal.body().deserialize::<(String, bool)>() else { continue };
        if result == "enroll-completed" {
            break Ok(());
        }
        if result == "enroll-stage-passed" {
            seen += 1;
        }
        if is_over {
            break Err(Why::Other(refusal(&result).to_string()));
        }
        say(Step::Shows(seen, again(&result)));
    };
    let _ = ask("EnrollStop", "");
    done
}

/// Why it has to see the finger once more.
fn again(result: &str) -> Option<&'static str> {
    Some(match result {
        "enroll-stage-passed" => return None,
        "enroll-swipe-too-short" => to_say("That was too short. Once more."),
        "enroll-finger-not-centered" => to_say("Lay the finger in the middle, once more."),
        "enroll-remove-and-retry" => to_say("Lift the finger, and once more."),
        _ => to_say("That was not clear. Once more."),
    })
}

/// Why it does not learn the finger.
fn refusal(result: &str) -> &'static str {
    match result {
        "enroll-duplicate" => to_say("The reader knows this finger already."),
        "enroll-data-full" => to_say("The reader has no room for another finger."),
        "enroll-disconnected" => to_say("The reader is no longer there."),
        _ => to_say("The reader could not learn the finger."),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use plumora_bus::Trial;
    use zbus::object_server::SignalEmitter;
    use zbus::{OwnedObjectPath, connection, fdo};

    use super::{DEVICE, FINGERS, Learning, MANAGER, NAME, PLACE, Step, forget_finger, read};
    use crate::service::Why;

    type Known = Arc<Mutex<Vec<String>>>;

    struct Manager;

    #[zbus::interface(name = "net.reactivated.Fprint.Manager")]
    impl Manager {
        fn get_default_device(&self) -> OwnedObjectPath {
            OwnedObjectPath::try_from("/reader").unwrap()
        }
    }

    struct Reader(Known, Vec<(&'static str, bool)>);

    #[zbus::interface(name = "net.reactivated.Fprint.Device")]
    impl Reader {
        #[zbus(property, name = "num-enroll-stages")]
        fn stages(&self) -> i32 {
            2
        }

        #[zbus(property, name = "scan-type")]
        fn kind(&self) -> &str {
            "swipe"
        }

        fn list_enrolled_fingers(&self, _user: &str) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }

        fn claim(&self, user: &str) {
            assert_eq!(user, "", "for whoever asks");
        }

        fn release(&self) {}

        fn delete_enrolled_finger(&self, finger: &str) {
            self.0.lock().unwrap().retain(|known| known != finger);
        }

        async fn enroll_start(
            &self,
            finger: &str,
            #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        ) -> fdo::Result<()> {
            for (result, is_over) in &self.1 {
                Self::enroll_status(&emitter, result, *is_over).await?;
            }
            if self.1.last() == Some(&("enroll-completed", true)) {
                self.0.lock().unwrap().push(finger.to_string());
            }
            Ok(())
        }

        fn enroll_stop(&self) {
            self.0.lock().unwrap().push("stopped".into());
        }

        #[zbus(signal)]
        async fn enroll_status(emitter: &SignalEmitter<'_>, result: &str, is_over: bool) -> zbus::Result<()>;
    }

    fn reader(bus: &Trial, says: &[(&'static str, bool)]) -> (zbus::Connection, Known) {
        assert!(MANAGER.starts_with(NAME) && DEVICE.starts_with(NAME));
        let known = Known::default();
        let service = connection::Builder::address(bus.address.as_str())
            .name(NAME)
            .serve_at(PLACE, Manager)
            .serve_at("/reader", Reader(known.clone(), says.to_vec()));
        (zbus::block_on(service.build()).unwrap(), known)
    }

    fn end(bus: &Trial, until: impl Fn(&Step) -> bool) -> Step {
        let address = bus.address.clone();
        let learning =
            Learning::with(move || connection::Builder::address(address.leak() as &str), "/reader".into(), 0);
        let begun = Instant::now();
        while !until(&learning.step()) {
            assert!(begun.elapsed() < Duration::from_secs(10), "{:?}", learning.step());
            std::thread::sleep(Duration::from_millis(5));
        }
        learning.step()
    }

    fn is_over(step: &Step) -> bool {
        matches!(step, Step::Done | Step::Failed(_))
    }

    #[test]
    fn a_finger_is_learned_and_forgotten() {
        let bus = Trial::new();
        let (_service, known) =
            reader(&bus, &[("enroll-stage-passed", false), ("enroll-retry-scan", false), ("enroll-completed", true)]);
        assert_eq!(end(&bus, is_over), Step::Done);
        let us = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
        let is = read(&us).unwrap().unwrap();
        assert_eq!((is.times, is.is_drawn, is.known), (2, true, vec![0]));
        forget_finger(&us, &is.reader, 0).unwrap();
        assert!(!known.lock().unwrap().iter().any(|name| name == FINGERS[0].0));
    }

    #[test]
    fn a_reader_says_why_it_does_not_learn_it() {
        let bus = Trial::new();
        let (_service, _) = reader(&bus, &[("enroll-duplicate", true)]);
        assert_eq!(end(&bus, is_over), Step::Failed(Why::Other("The reader knows this finger already.".into())));
    }

    #[test]
    fn whoever_has_had_enough_ends_it() {
        let bus = Trial::new();
        let (_service, known) = reader(&bus, &[("enroll-stage-passed", false), ("enroll-swipe-too-short", false)]);
        let step = end(&bus, |step| matches!(step, Step::Shows(1, Some(_))));
        assert_eq!(step, Step::Shows(1, Some("That was too short. Once more.")));
        let begun = Instant::now();
        while known.lock().unwrap().is_empty() {
            assert!(begun.elapsed() < Duration::from_secs(10), "nobody has told the reader");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
