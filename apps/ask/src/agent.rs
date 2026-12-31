//! What polkit talks with when it wants to know whether somebody may do something.

use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::{env, fs, thread};

use plumora_base::complain;
use plumora_base::{always, clean};
use plumora_bus::{BUS, Later};
use zbus::message::Header;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, connection, fdo};

use crate::request::Event;
use crate::request::Request;
use plumora_base::{Bell, User};

const POLKIT: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY: (&str, &str) = ("/org/freedesktop/PolicyKit1/Authority", "org.freedesktop.PolicyKit1.Authority");
const LOGIND: &str = "org.freedesktop.login1";
const PLACE: &str = "/org/plumora/ask";
/// Somebody chooses between a few, not between all of a company.
const MOST_USERS: usize = 8;

type Values = HashMap<String, OwnedVariant>;

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Refused {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    /// Somebody has said no. Programs then complain less.
    Cancelled(String),
}

struct Agent(Bell<Event>);

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        action: &str,
        message: &str,
        _icon: &str,
        details: HashMap<String, String>,
        cookie: &str,
        identities: Vec<(String, Values)>,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), Refused> {
        is_from_polkit(&header, connection).await?;
        let users: Vec<User> = numbers(&identities).into_iter().filter_map(User::of).collect();
        if users.is_empty() {
            return Err(Refused::Failed("nobody here can allow this".into()));
        }
        let request = Request {
            cookie: cookie.to_string(),
            message: clean(message),
            action: clean(action),
            program: program(&details),
            users,
            done: Later::default(),
        };
        let done = request.done.clone();
        if !self.0.send(Event::Begins(request)) {
            return Err(Refused::Failed("the desktop ends".into()));
        }
        if done.wait().await { Ok(()) } else { Err(Refused::Cancelled("somebody has said no".into())) }
    }

    async fn cancel_authentication(
        &self,
        cookie: &str,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), Refused> {
        is_from_polkit(&header, connection).await?;
        self.0.send(Event::Ends(cookie.to_string()));
        Ok(())
    }
}

/// Anybody else could show a window that looks as if the computer asked.
async fn is_from_polkit(header: &Header<'_>, connection: &Connection) -> Result<(), Refused> {
    let owner =
        connection.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), "GetNameOwner", &(POLKIT,)).await?;
    let owner: String = owner.body().deserialize()?;
    let is = header.sender().is_some_and(|sender| sender.as_str() == owner);
    if is { Ok(()) } else { Err(Refused::Failed("only polkit may ask".into())) }
}

/// The users, with the one to whom the desktop belongs first.
fn numbers(identities: &[(String, Values)]) -> Vec<u32> {
    let users = identities.iter().filter(|(kind, _)| kind == "unix-user");
    let mut numbers: Vec<u32> = users.filter_map(|(_, about)| u32::try_from(&**about.get("uid")?).ok()).collect();
    let own = User::own_number();
    numbers.sort_by_key(|number| *number != own);
    numbers.dedup();
    numbers.truncate(MOST_USERS);
    numbers
}

/// What wants it: `pkexec` says the command, and for all others the system knows it.
fn program(details: &HashMap<String, String>) -> Option<String> {
    let said = ["command_line", "program"].iter().find_map(|name| details.get(*name)).map(|said| clean(said));
    said.filter(|said| !said.is_empty()).or_else(|| {
        let number: u32 = details.get("polkit.subject-pid")?.parse().ok()?;
        let file = fs::read_link(format!("/proc/{number}/exe")).ok().map(|file| file.display().to_string());
        // The name of a program of somebody else is all that can be read.
        let name = file.or_else(|| fs::read_to_string(format!("/proc/{number}/comm")).ok())?;
        Some(clean(name.trim())).filter(|name| !name.is_empty())
    })
}

/// Asks polkit for the questions of this session as long as the program runs. `address` is another bus, for tests.
pub fn start(address: Option<String>, bell: Bell<Event>) {
    thread::spawn(move || {
        // The end of the program ends it.
        let (_sender, never) = channel::<()>();
        always("polkit", &never, || live(address.as_deref(), &bell));
    });
}

fn live(address: Option<&str>, bell: &Bell<Event>) -> zbus::Result<()> {
    let builder = match address {
        Some(address) => connection::Builder::address(address),
        None => connection::Builder::system(),
    };
    let (sender, signals) = channel();
    let rule = format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{POLKIT}'");
    let builder = builder.serve_at(PLACE, Agent(bell.clone()));
    let connection = plumora_bus::begin(builder, &[rule], &sender, |signal| signal)?;
    let lived = register(&connection).map(|()| {
        for signal in &signals {
            let Some(signal) = signal else { break };
            let Ok((_, _, new)) = signal.body().deserialize::<(String, String, String)>() else { continue };
            bell.send(Event::AllEnd);
            if !new.is_empty()
                && let Err(error) = register(&connection)
            {
                complain!("plumora-ask: polkit is new, but does not take this program: {error}");
                break;
            }
        }
    });
    bell.send(Event::AllEnd);
    plumora_bus::end(connection);
    lived
}

fn register(connection: &Connection) -> zbus::Result<()> {
    let session = Variant::from(session(connection)?);
    let subject = ("unix-session", HashMap::from([("session-id", session)]));
    let set = |name: &&str| env::var(name).ok().filter(|it| !it.is_empty());
    let language = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set);
    let about = (subject, language.unwrap_or_else(|| "C.UTF-8".into()), PLACE);
    let (path, interface) = AUTHORITY;
    let called = connection.call_method(Some(POLKIT), path, Some(interface), "RegisterAuthenticationAgent", &about);
    zbus::block_on(called).map(drop)
}

/// The number of the session. Who keeps the sessions, logind or elogind, also knows it.
fn session(connection: &Connection) -> zbus::Result<String> {
    if let Some(session) = env::var("XDG_SESSION_ID").ok().filter(|session| !session.is_empty()) {
        return Ok(session);
    }
    zbus::block_on(async {
        let manager = Some("org.freedesktop.login1.Manager");
        let own = (std::process::id(),);
        let path = connection.call_method(Some(LOGIND), "/org/freedesktop/login1", manager, "GetSessionByPID", &own);
        let found = path.await?.body();
        let path: OwnedObjectPath = found.deserialize()?;
        let what = ("org.freedesktop.login1.Session", "Id");
        let properties = Some("org.freedesktop.DBus.Properties");
        let id = connection.call_method(Some(LOGIND), &path, properties, "Get", &what).await?;
        let id: OwnedVariant = id.body().deserialize()?;
        String::try_from(id).map_err(|_| fdo::Error::Failed("the session has no number".into()).into())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use plumora_bus::Trial;
    use zbus::message::Header;
    use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, connection, fdo};

    use super::{PLACE, POLKIT, start};
    use crate::request::Event;
    use plumora_base::{Heard, User, bell};

    const LONG: Duration = Duration::from_secs(20);

    struct Registered {
        who: String,
        kind: String,
        session: String,
        path: String,
    }

    struct Authority(Sender<Registered>);

    #[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
    impl Authority {
        fn register_authentication_agent(
            &self,
            subject: (String, HashMap<String, OwnedVariant>),
            _language: &str,
            path: &str,
            #[zbus(header)] header: Header<'_>,
        ) {
            let session = subject.1["session-id"].downcast_ref::<String>().unwrap();
            let who = header.sender().unwrap().to_string();
            self.0.send(Registered { who, kind: subject.0, session, path: path.into() }).unwrap();
        }
    }

    struct Logind;

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Logind {
        #[zbus(name = "GetSessionByPID")]
        fn session_of(&self, _number: u32) -> fdo::Result<OwnedObjectPath> {
            Ok(OwnedObjectPath::try_from("/session/c7").unwrap())
        }
    }

    struct Session;

    #[zbus::interface(name = "org.freedesktop.login1.Session")]
    impl Session {
        #[zbus(property)]
        fn id(&self) -> &str {
            "c7"
        }
    }

    fn connect(address: &str) -> Connection {
        zbus::block_on(connection::Builder::address(address).build()).unwrap()
    }

    fn event(heard: &mut Heard<Event>) -> Event {
        let end = Instant::now() + LONG;
        while Instant::now() < end {
            if let Some(event) = heard.take().pop() {
                return event;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("nothing was heard");
    }

    /// Asks as polkit does. What comes back is the error, or nothing.
    fn ask(from: &Connection, agent: &str, cookie: &'static str) -> Receiver<Option<String>> {
        let (sender, answer) = channel();
        let (from, agent) = (from.clone(), agent.to_string());
        thread::spawn(move || {
            let details = HashMap::from([("command_line", "/usr/bin/id -u")]);
            let who = vec![("unix-user", HashMap::from([("uid", Variant::from(User::own_number()))]))];
            let about = ("org.example.do", "Do something", "icon", details, cookie, who);
            let interface = Some("org.freedesktop.PolicyKit1.AuthenticationAgent");
            let called = from.call_method(Some(agent.as_str()), PLACE, interface, "BeginAuthentication", &about);
            let error = match zbus::block_on(called) {
                Err(zbus::Error::MethodError(name, ..)) => Some(name.to_string()),
                Err(other) => Some(other.to_string()),
                Ok(_) => None,
            };
            let _ = sender.send(error);
        });
        answer
    }

    #[test]
    fn polkit_asks_and_gets_its_answer() {
        let bus = Trial::new();
        let (sender, registered) = channel();
        let polkit = connection::Builder::address(bus.address.as_str())
            .name(POLKIT)
            .name("org.freedesktop.login1")
            .serve_at("/org/freedesktop/PolicyKit1/Authority", Authority(sender))
            .serve_at("/org/freedesktop/login1", Logind)
            .serve_at("/session/c7", Session);
        let polkit = zbus::block_on(polkit.build()).unwrap();
        let (bell, mut heard) = bell().unwrap();
        start(Some(bus.address.clone()), bell);
        let agent = registered.recv_timeout(LONG).unwrap();
        assert_eq!((agent.kind.as_str(), agent.path.as_str()), ("unix-session", PLACE));
        assert!(agent.session == "c7" || std::env::var("XDG_SESSION_ID").is_ok());

        let answer = ask(&polkit, &agent.who, "one");
        let Event::Begins(request) = event(&mut heard) else { panic!("it is a question") };
        assert_eq!((request.message.as_str(), request.action.as_str()), ("Do something", "org.example.do"));
        assert_eq!(request.program.as_deref(), Some("/usr/bin/id -u"));
        assert_eq!(request.users[0].number, User::own_number());
        assert!(answer.recv_timeout(Duration::from_millis(100)).is_err(), "polkit waits until somebody has answered");
        request.done.give(true);
        assert_eq!(answer.recv_timeout(LONG).unwrap(), None);

        let answer = ask(&polkit, &agent.who, "two");
        let Event::Begins(request) = event(&mut heard) else { panic!("it is a question") };
        request.done.give(false);
        assert_eq!(answer.recv_timeout(LONG).unwrap().unwrap(), "org.freedesktop.PolicyKit1.Error.Cancelled");

        // Any other program that wants to look like the computer.
        let answer = ask(&connect(&bus.address), &agent.who, "three").recv_timeout(LONG).unwrap();
        assert_eq!(answer.unwrap(), "org.freedesktop.PolicyKit1.Error.Failed");
        assert!(heard.take().is_empty(), "nobody is asked");
    }
}
