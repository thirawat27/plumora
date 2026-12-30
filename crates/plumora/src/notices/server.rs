//! The service on the bus of the session. One thread hears the programs and never waits for an answer; the
//! other one speaks, and sees to it that either this desktop or mako owns the name.

use super::picture::Small;
use super::store::Say;
use super::{IS_OLD, Job, Shared, now, wire};
use crate::dbus::{Builder, Connection, MessageIterator};
use crate::notice;
use serde_json::Value;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use zbus::DynamicType;
use zbus::export::serde::Serialize;
use zbus::message::{Flags, Header, Message, Type};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// Programs only put signs beside their icons where somebody has this name.
const LAUNCHER: &str = "com.canonical.Unity";
const LAUNCHER_ENTRY: &str = "com.canonical.Unity.LauncherEntry";

const BUS: &str = "org.freedesktop.DBus";
const PEER: &str = "org.freedesktop.DBus.Peer";
const INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

/// How many messages the library keeps for us. A picture can have 60 MB; the others wait in the bus.
const QUEUE: NonZeroUsize = NonZeroUsize::new(2).unwrap();

/// How long the bus may take for an answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// What programs may use. Only what is really there stands here.
const ABLE: [&str; 10] = [
    "actions",
    "action-icons",
    "body",
    "body-hyperlinks",
    "body-markup",
    "icon-static",
    "inline-reply",
    "persistence",
    "x-canonical-private-synchronous",
    "x-dunst-stack-tag",
];

const ABOUT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN"
"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.Notifications">
<method name="Notify"><arg type="s" direction="in" name="app_name"/><arg type="u" direction="in" name="replaces_id"/>
<arg type="s" direction="in" name="app_icon"/><arg type="s" direction="in" name="summary"/>
<arg type="s" direction="in" name="body"/><arg type="as" direction="in" name="actions"/>
<arg type="a{sv}" direction="in" name="hints"/><arg type="i" direction="in" name="expire_timeout"/>
<arg type="u" direction="out" name="id"/></method>
<method name="CloseNotification"><arg type="u" direction="in" name="id"/></method>
<method name="GetCapabilities"><arg type="as" direction="out" name="capabilities"/></method>
<method name="GetServerInformation"><arg type="s" direction="out" name="name"/><arg type="s" direction="out" name="vendor"/>
<arg type="s" direction="out" name="version"/><arg type="s" direction="out" name="spec_version"/></method>
<signal name="NotificationClosed"><arg type="u" name="id"/><arg type="u" name="reason"/></signal>
<signal name="ActionInvoked"><arg type="u" name="id"/><arg type="s" name="action_key"/></signal>
<signal name="ActivationToken"><arg type="u" name="id"/><arg type="s" name="activation_token"/></signal>
<signal name="NotificationReplied"><arg type="u" name="id"/><arg type="s" name="text"/></signal>
</interface></node>"#;

static NUMBER_OF_BUS: OnceLock<String> = OnceLock::new();

/// The number of the bus of this session. It is another one in the next session.
pub(super) fn bus() -> &'static str {
    NUMBER_OF_BUS.get().map_or("", String::as_str)
}

pub(super) fn run(shared: &Arc<Shared>, jobs: &Receiver<Job>, old_bus: String) {
    let connect = || {
        let bus = Builder::session().max_queued(QUEUE).method_timeout(PATIENCE);
        bus.build()
    };
    let connection = match connect() {
        Ok(connection) => connection,
        Err(error) => return eprintln!("messages of programs are not shown: {error}"),
    };
    // From here on nothing is lost that comes.
    let messages = MessageIterator::from(&connection);
    let (ears, heard) = (connection.clone(), shared.clone());
    std::thread::spawn(move || hear(&ears, &heard, messages));
    let mut mouth = Mouth { connection, shared: shared.clone() };
    mouth.begin(&old_bus);
    for job in jobs {
        mouth.work(job);
    }
}

// ---- What programs say

fn hear(connection: &Connection, shared: &Shared, messages: MessageIterator) {
    for message in messages {
        // Without a bus there is no session any more.
        let Ok(message) = message else { return };
        let is_little = message.data().first() == Some(&b'l');
        let header = message.header();
        let result = match header.message_type() {
            Type::MethodCall => answer(connection, shared, &message, &header, is_little),
            Type::Signal => {
                follow(shared, &message, &header, is_little);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            eprintln!("a program got no answer about its message: {error}");
        }
    }
}

/// What a call wants, or the name of an error and what there is to say about it.
fn answer(
    connection: &Connection,
    shared: &Shared,
    message: &Message,
    header: &Header,
    is_little: bool,
) -> zbus::Result<()> {
    let member = header.member().map(|member| member.as_str()).unwrap_or_default();
    let interface = header.interface().map(|interface| interface.as_str());
    let is_quiet = header.primary().flags().contains(Flags::NO_REPLY_EXPECTED);
    let refuse = |name: &str, why: &str| {
        if is_quiet { Ok(()) } else { connection.reply_error(header, name, &why) }
    };
    let body = message.body();
    let types = body.signature().to_string_no_parens();
    let is_called = |name: &str, wanted: &str| member == name && interface.is_none_or(|it| it == wanted);
    if is_called("Notify", NAME) {
        let note = (types == wire::SIGNATURE).then(|| wire::read(body.data(), is_little)).flatten();
        let Some(note) = note else {
            return refuse("org.freedesktop.DBus.Error.InvalidArgs", "Notify takes susssasa{sv}i");
        };
        // Whatever its size is, only a small copy stays.
        let picture = note.picture.as_ref().and_then(Small::from_raw);
        let from = header.sender().map(|sender| sender.as_str()).unwrap_or_default();
        let mut id = 0;
        shared.change(|store| {
            let (new, said) = store.take(&note, picture, from, now());
            id = new;
            said
        });
        return if is_quiet { Ok(()) } else { connection.reply(header, &id) };
    }
    if is_called("CloseNotification", NAME) {
        let id = (types == "u").then(|| wire::Reader::new(body.data(), is_little).number()).flatten();
        let Some(id) = id else {
            return refuse("org.freedesktop.DBus.Error.InvalidArgs", "CloseNotification takes u");
        };
        let mut is_known = false;
        shared.change(|store| {
            let said = store.close(id);
            is_known = said.is_some();
            said.unwrap_or_default()
        });
        return match is_known {
            _ if is_quiet => Ok(()),
            true => connection.reply(header, &()),
            // The specification wants an error without words.
            false => refuse("org.freedesktop.Notifications.Error.InvalidId", ""),
        };
    }
    if is_quiet {
        return Ok(());
    }
    if is_called("GetCapabilities", NAME) {
        connection.reply(header, &ABLE.as_slice())
    } else if is_called("GetServerInformation", NAME) {
        connection.reply(header, &("Plumora", "Plumora", env!("CARGO_PKG_VERSION"), "1.2"))
    } else if is_called("Introspect", INTROSPECTABLE) {
        connection.reply(header, &ABOUT)
    } else if is_called("Ping", PEER) {
        connection.reply(header, &())
    } else {
        refuse("org.freedesktop.DBus.Error.UnknownMethod", "there is no such method")
    }
}

/// A signal: a program has left, or puts a sign beside its icon.
fn follow(shared: &Shared, message: &Message, header: &Header, is_little: bool) {
    let is = |interface: &str, member: &str| {
        header.interface().is_some_and(|it| it.as_str() == interface)
            && header.member().is_some_and(|it| it.as_str() == member)
    };
    let Some(sender) = header.sender().map(|sender| sender.as_str()) else { return };
    let body = message.body();
    let is_new = if sender == BUS && is(BUS, "NameOwnerChanged") {
        match wire::read_texts(body.data(), is_little) {
            Some([name, _, ""]) if name.starts_with(':') => {
                let mut state = shared.open();
                state.store.left(name) | state.signs.left(name)
            }
            _ => false,
        }
    } else if is(LAUNCHER_ENTRY, "Update") && body.signature().to_string_no_parens() == "sa{sv}" {
        let sign = wire::read_sign(body.data(), is_little);
        sign.is_some_and(|sign| shared.open().signs.take(&sign, sender))
    } else {
        false
    };
    if is_new {
        shared.ring();
    }
}

// ---- What we say

struct Mouth {
    connection: Connection,
    shared: Arc<Shared>,
}

impl Mouth {
    /// Asks the bus itself. Only this thread may wait for an answer, because the other one makes room for it.
    fn ask<B: Serialize + DynamicType>(&self, member: &str, body: &B) -> zbus::Result<Message> {
        self.connection.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), member, body)
    }

    fn begin(&mut self, old_bus: &str) {
        let number = self.ask("GetId", &()).and_then(|answer| answer.body().deserialize::<String>());
        let number = NUMBER_OF_BUS.get_or_init(|| number.unwrap_or_default());
        if old_bus != number {
            // Those of another session.
            self.shared.alter(|store| store.clear(None));
        }
        let state = self.shared.open();
        let open: Vec<String> = state
            .store
            .all()
            .iter()
            .filter(|message| message.is_open)
            .map(|message| message.from.clone())
            .collect();
        drop(state);
        // A program that has left since then says nothing about it any more.
        let left = "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg2=''";
        self.report("AddMatch", self.ask("AddMatch", &left));
        for name in open {
            let is_there = self.ask("NameHasOwner", &name).and_then(|answer| answer.body().deserialize());
            if !is_there.unwrap_or(false) {
                self.shared.alter(|store| {
                    store.left(&name);
                    Vec::new()
                });
            }
        }
        self.shared.ring();
        leave_word_for_mako();
        self.report("ReloadConfig", self.ask("ReloadConfig", &()));
    }

    fn report<T>(&self, what: &str, result: zbus::Result<T>) {
        if let Err(error) = result {
            eprintln!("messages of programs, {what}: {error}");
        }
    }

    fn work(&mut self, job: Job) {
        match job {
            Job::Say(said) => said.into_iter().for_each(|said| self.say(said)),
            Job::Token(id, token) => self.signal(None, "ActivationToken", &(id, token)),
            Job::Serve(true) => self.serve(),
            Job::Serve(false) => {
                // Their programs hear nothing of them from mako.
                let said = self.shared.alter(|store| store.clear(None));
                said.into_iter().for_each(|said| self.say(said));
                self.report("ReleaseName", self.ask("ReleaseName", &NAME));
                if let Err(error) = self.ask("StartServiceByName", &(NAME, 0_u32)) {
                    eprintln!("mako does not start, and the messages stay here: {error}");
                    IS_OLD.store(false, Ordering::Release);
                    self.serve();
                } else if self.shared.open().store.is_quiet {
                    crate::shell::run(&["makoctl", "mode", "-a", "do-not-disturb"]);
                }
            }
            Job::Signs(on) => {
                let rule = format!("type='signal',interface='{LAUNCHER_ENTRY}',member='Update'");
                if on {
                    self.report("AddMatch", self.ask("AddMatch", &rule));
                    // Another program may have it already, and then this one waits.
                    self.report("RequestName", self.ask("RequestName", &(LAUNCHER, 0_u32)));
                } else {
                    // At the start there was none.
                    _ = self.ask("RemoveMatch", &rule);
                    _ = self.ask("ReleaseName", &LAUNCHER);
                    self.shared.open().signs.clear();
                    self.shared.ring();
                }
            }
        }
    }

    fn say(&self, said: Say) {
        match said {
            Say::Closed(id, why) => self.signal(None, "NotificationClosed", &(id, why)),
            Say::Action(id, key) => self.signal(None, "ActionInvoked", &(id, key)),
            // Nobody else has to read it.
            Say::Reply(id, text, to) => self.signal(Some(&to), "NotificationReplied", &(id, text)),
        }
    }

    fn signal<B: Serialize + DynamicType>(&self, to: Option<&str>, name: &str, body: &B) {
        self.report(name, self.connection.emit_signal(to, PATH, NAME, name, body));
    }

    /// Takes the name. Mako does not give it away, so it is asked to end once the bus has us in its row: then
    /// there is no moment in which nobody has it.
    fn serve(&self) {
        const REPLACE: u32 = 2;
        const WAITS: u32 = 2;
        let answer = self.ask("RequestName", &(NAME, REPLACE));
        match answer.and_then(|answer| answer.body().deserialize::<u32>()) {
            Ok(WAITS) => {}
            Ok(_) => return,
            Err(error) => return eprintln!("messages of programs are not shown: {error}"),
        }
        let owner = self.ask("GetNameOwner", &NAME).and_then(|answer| answer.body().deserialize::<String>());
        let process = owner.and_then(|owner| {
            self.ask("GetConnectionUnixProcessID", &owner)
                .and_then(|answer| answer.body().deserialize::<u32>())
        });
        let Ok(process) = process else { return };
        let name = std::fs::read_to_string(format!("/proc/{process}/comm")).unwrap_or_default();
        if name.trim() != "mako" {
            return eprintln!("{} shows the messages of programs, and not this desktop", name.trim());
        }
        self.take_over();
        let process = i32::try_from(process).ok().and_then(rustix::process::Pid::from_raw);
        if let Some(process) = process
            && let Err(error) = rustix::process::kill_process(process, rustix::process::Signal::TERM)
        {
            eprintln!("mako goes on showing the messages: {error}");
        }
    }

    /// What mako shows and has shown.
    fn take_over(&self) {
        let history = notice::list("ListHistory");
        let shown = notice::list("ListNotifications");
        self.shared.change(|store| {
            let mut said = Vec::new();
            for (list, is_open) in [(history, false), (shown, true)] {
                for message in list.iter().rev() {
                    let id = message["id"]["data"].as_u64().unwrap_or_default() as u32;
                    if store.get(id).is_some() {
                        continue;
                    }
                    let note = from_mako(message);
                    let (id, more) = store.take(&note, None, "", now());
                    store.take_over(id, is_open);
                    said.extend(more);
                }
            }
            said
        });
    }
}

/// A message in the words of mako. It says nothing about most hints.
fn from_mako(message: &Value) -> wire::Note<'_> {
    let text = |key: &str| notice::text(message, key);
    let actions = message["actions"]["data"].as_object().into_iter().flatten();
    wire::Note {
        program: text("app-name"),
        replaces: message["id"]["data"].as_u64().unwrap_or_default() as u32,
        icon: text("app-icon"),
        title: text("summary"),
        text: text("body"),
        actions: actions.filter_map(|(key, name)| Some((key.as_str(), name.as_str()?))).collect(),
        urgency: message["urgency"]["data"].as_u64().map(|urgency| urgency.min(2) as u8),
        entry: text("desktop-entry"),
        expires: -1,
        ..Default::default()
    }
}

/// While this desktop is not there, such as when it starts again, the bus starts mako for a message, in our
/// look. The file is in the folder of the session, which counts before what the package of mako brings.
fn leave_word_for_mako() {
    let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    let folder = PathBuf::from(folder).join("dbus-1/services");
    let text = format!("[D-BUS Service]\nName={NAME}\nExec=/usr/bin/plumora-notify\n");
    let done = std::fs::create_dir_all(&folder).and_then(|()| {
        undora_shared::files::write_whole(&folder.join(format!("{NAME}.service")), text.as_bytes())
    });
    if let Err(error) = done {
        eprintln!("a message can be lost while the desktop starts again: {error}");
    }
}
