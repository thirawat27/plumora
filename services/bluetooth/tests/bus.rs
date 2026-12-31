//! With a real bus, and a stand-in on it for BlueZ, which hears one pair of headphones that show a number.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use plumora_bluetooth::Bluetooth;
use plumora_bus::Trial;
use plumora_link::{Bluetooth as Told, BluetoothAct, Question, State};
use zbus::message::Header;
use zbus::{Connection, ObjectPath, OwnedObjectPath, connection, fdo};

const RADIO: &str = "/org/bluez/hci0";
const PHONES: &str = "/org/bluez/hci0/dev_1";
const ID: &str = "00:11:22:33:44:55";

struct Adapter {
    is_on: bool,
}

#[zbus::interface(name = "org.bluez.Adapter1")]
impl Adapter {
    #[zbus(property)]
    fn powered(&self) -> bool {
        self.is_on
    }

    #[zbus(property)]
    fn set_powered(&mut self, on: bool) {
        self.is_on = on;
    }

    fn start_discovery(&self) {}

    fn stop_discovery(&self) {}
}

/// Whose agent it is, as only that one is asked.
#[derive(Default)]
struct Agents(Option<(String, OwnedObjectPath)>);

#[zbus::interface(name = "org.bluez.AgentManager1")]
impl Agents {
    fn register_agent(&mut self, path: OwnedObjectPath, _can: &str, #[zbus(header)] header: Header<'_>) {
        self.0 = Some((header.sender().unwrap().to_string(), path));
    }
}

#[derive(Default)]
struct Phones {
    is_known: bool,
    is_on: bool,
}

#[zbus::interface(name = "org.bluez.Device1")]
impl Phones {
    #[zbus(property)]
    fn address(&self) -> &str {
        ID
    }

    #[zbus(property)]
    fn name(&self) -> &str {
        "Headphones"
    }

    #[zbus(property)]
    fn alias(&self) -> &str {
        "Headphones"
    }

    #[zbus(property)]
    fn adapter(&self) -> ObjectPath<'static> {
        ObjectPath::try_from(RADIO).unwrap()
    }

    #[zbus(property, name = "RSSI")]
    fn strength(&self) -> i16 {
        -50
    }

    #[zbus(property)]
    fn paired(&self) -> bool {
        self.is_known
    }

    #[zbus(property)]
    fn connected(&self) -> bool {
        self.is_on
    }

    #[zbus(property)]
    fn trusted(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn set_trusted(&self, _is: bool) {}

    #[zbus(name = "Pair")]
    async fn pair(
        &mut self,
        #[zbus(connection)] bus: &Connection,
        #[zbus(object_server)] server: &zbus::ObjectServer,
        #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let agents = server.interface::<_, Agents>("/org/bluez").await?;
        let (who, place) = agents.get().await.0.clone().unwrap();
        let about = (ObjectPath::try_from(PHONES).unwrap(), 1234_u32);
        bus.call_method(Some(who), place, Some("org.bluez.Agent1"), "RequestConfirmation", &about).await?;
        self.is_known = true;
        self.paired_changed(&to).await?;
        Ok(())
    }

    fn cancel_pairing(&self) {}

    async fn connect(&mut self, #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) -> fdo::Result<()> {
        self.is_on = true;
        self.connected_changed(&to).await?;
        Ok(())
    }

    async fn disconnect(
        &mut self,
        #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        self.is_on = false;
        self.connected_changed(&to).await?;
        Ok(())
    }
}

fn wait(told: &Receiver<State>, what: &str, is: impl Fn(&Told) -> bool) -> Told {
    let until = Instant::now() + Duration::from_secs(10);
    while let Ok(state) = told.recv_timeout(until.saturating_duration_since(Instant::now())) {
        let State::Bluetooth(now) = state else { panic!("it tells of something else") };
        if is(&now) {
            return now;
        }
    }
    panic!("{what}");
}

#[test]
fn a_device_is_connected_when_its_number_is_right() {
    let trial = Trial::new();
    let (tell, told) = channel();
    let bluetooth = Bluetooth::start(Some(trial.address.clone()), move |state| tell.send(state).unwrap());
    wait(&told, "nothing is told without BlueZ", |now| !now.is_there);

    let bluez = zbus::block_on(async {
        connection::Builder::address(trial.address.as_str())
            .serve_at("/", fdo::ObjectManager)
            .serve_at("/org/bluez", Agents::default())
            .serve_at(RADIO, Adapter { is_on: false })
            .serve_at(PHONES, Phones::default())
            .name("org.bluez")
            .build()
            .await
    })
    .unwrap();
    let now = wait(&told, "it does not see that BlueZ has come", |now| now.is_on == Some(false));
    assert_eq!((now.devices.len(), now.devices[0].is_known), (1, false));

    bluetooth.act(BluetoothAct::Radio(true)).unwrap();
    wait(&told, "the radio stays off", |now| now.is_on == Some(true));
    bluetooth.act(BluetoothAct::Search(true)).unwrap();
    wait(&told, "it does not search", |now| now.searches);

    for (answer, failed) in [(None, true), (Some(String::new()), false)] {
        bluetooth.act(BluetoothAct::Join(ID.into())).unwrap();
        let now = wait(&told, "nobody asks for the number", |now| now.asks.is_some());
        assert_eq!((now.asks, now.searches), (Some(Question::Same("001234".into())), false));
        bluetooth.act(BluetoothAct::Answer(answer)).unwrap();
        let now = wait(&told, "it does not end", |now| now.begins.is_none());
        // The stand-in answers with the error of the agent, and not with one of its own.
        assert_eq!(now.failed.is_some(), failed);
        assert_eq!(now.devices[0].is_known && now.devices[0].is_on, !failed);
    }

    bluetooth.act(BluetoothAct::Leave(ID.into())).unwrap();
    wait(&told, "it stays connected", |now| !now.devices[0].is_on);
    zbus::block_on(bluez.close()).unwrap();
    wait(&told, "it does not see that BlueZ has gone", |now| !now.is_there && now.devices.is_empty());
}
