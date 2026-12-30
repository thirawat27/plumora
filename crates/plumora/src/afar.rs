//! This computer used from another one. The program `wayvnc` shows the screen and takes the keys; here it gets its
//! settings, its keys and its password, and the desktop hears who comes. It never runs without encryption and
//! a password, and the password is one that nobody has thought up.

use crate::folders;
use crate::shell::{keep, kept};
use crate::worker::Teller;
use std::fs::{DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Error, Read, Result, Write};
use std::net::UdpSocket;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const SERVER: &str = "wayvnc";
const CONTROL: &str = "wayvncctl";
/// Whether the person wants it.
const CHOICE: &str = "from-afar";
/// Its settings and keys, which only the person can read.
const FOLDER: &str = "afar";
const SETTINGS: &str = "wayvnc";
const PASSWORD: &str = "password";
/// Signs of a password. With 31 to choose from, these are 79 bits.
const LENGTH: usize = 16;
/// How often a server that has just begun is asked whether it listens, with a tenth of a second between.
const TRIES: usize = 50;

/// What the person on the other computer has to type.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Door {
    pub address: String,
    pub name: String,
    pub password: String,
}

pub fn is_installed() -> bool {
    let has = |name: &str| {
        ["/usr/bin", "/usr/local/bin"].iter().any(|folder| Path::new(folder).join(name).exists())
    };
    has(SERVER) && has(CONTROL)
}

pub fn is_wanted() -> bool {
    kept(CHOICE).is_some_and(|text| text.trim() == "on")
}

pub fn want(on: bool) {
    keep(CHOICE, if on { "on\n" } else { "off\n" });
}

fn folder() -> Option<PathBuf> {
    Some(folders::config()?.join("plumora").join(FOLDER))
}

/// Where the server is told things. The folder belongs to the person alone.
fn socket() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("plumora-afar"))
}

/// What to type on the other computer, if there is a password already.
pub fn door() -> Option<Door> {
    let password = std::fs::read_to_string(folder()?.join(PASSWORD)).ok()?.trim().to_string();
    Some(Door { address: address(), name: name(), password })
}

/// The address of this computer in its network. Nothing is sent for that.
fn address() -> String {
    let own = || {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.connect("192.0.2.1:9")?;
        socket.local_addr()
    };
    own().map(|address| address.ip().to_string()).unwrap_or_default()
}

fn name() -> String {
    let name = std::env::var("USER").unwrap_or_default();
    // It becomes a line of a file.
    if name.is_empty() || name.contains(|sign: char| sign.is_control() || sign.is_whitespace()) {
        return "plumora".to_string();
    }
    name
}

fn new_password() -> Result<String> {
    const SIGNS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz234567892";
    let mut bytes = [0; LENGTH];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| char::from(SIGNS[usize::from(byte % 32)])).collect())
}

fn write_private(file: &Path, text: &str) -> Result<()> {
    let new = file.with_extension("new");
    _ = std::fs::remove_file(&new);
    let mut open = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    open.write_all(text.as_bytes())?;
    std::fs::rename(&new, file)
}

fn settings(folder: &Path, name: &str, password: &str) -> String {
    let file = |name: &str| folder.join(name).display().to_string();
    format!(
        "address=0.0.0.0\nport=5900\nenable_auth=true\nrelax_encryption=false\nusername={name}\npassword={password}\n\
         rsa_private_key_file={}\nprivate_key_file={}\ncertificate_file={}\n",
        file("rsa.pem"),
        file("key.pem"),
        file("certificate.pem")
    )
}

fn openssl(folder: &Path, words: &[&str]) -> Result<()> {
    let done = Command::new("openssl").args(words).current_dir(folder).stdin(Stdio::null()).output()?;
    if done.status.success() {
        return Ok(());
    }
    Err(Error::other(format!("openssl: {}", String::from_utf8_lossy(&done.stderr).trim())))
}

/// Makes what is missing: the keys once, and the password also when somebody wants a new one.
fn prepare(is_new: bool) -> Result<PathBuf> {
    let folder = folder().ok_or_else(|| Error::other("there is no home"))?;
    DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    // Each is only there once it is whole.
    if !folder.join("rsa.pem").exists() {
        openssl(&folder, &["genrsa", "-traditional", "-out", "rsa.new", "3072"])?;
        std::fs::rename(folder.join("rsa.new"), folder.join("rsa.pem"))?;
    }
    if !folder.join("certificate.pem").exists() {
        let words = "req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -sha256 -days 3650 -nodes \
                     -subj /CN=Plumora -keyout key.pem -out certificate.new";
        openssl(&folder, &words.split_whitespace().collect::<Vec<_>>())?;
        std::fs::rename(folder.join("certificate.new"), folder.join("certificate.pem"))?;
    }
    let file = folder.join(PASSWORD);
    let known = std::fs::read_to_string(&file).ok().map(|text| text.trim().to_string());
    let password = match known.filter(|known| !is_new && known.len() == LENGTH) {
        Some(known) => known,
        None => {
            let password = new_password()?;
            write_private(&file, &password)?;
            password
        }
    };
    let file = folder.join(SETTINGS);
    write_private(&file, &settings(&folder, &name(), &password))?;
    Ok(file)
}

fn control(words: &[&str]) -> Result<Command> {
    let socket = socket().ok_or_else(|| Error::other("there is no folder for the session"))?;
    let mut command = Command::new(CONTROL);
    command.arg("--socket").arg(socket).arg("--json").args(words).stdin(Stdio::null()).stderr(Stdio::null());
    Ok(command)
}

fn listens() -> bool {
    socket().is_some_and(|socket| UnixStream::connect(socket).is_ok())
}

/// Ends the server, and with it every connection.
pub fn stop() {
    if !listens() {
        return;
    }
    match control(&["wayvnc-exit"]).and_then(|mut command| command.stdout(Stdio::null()).status()) {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("{CONTROL} ends with {status}"),
        Err(error) => eprintln!("{CONTROL}: {error}"),
    }
    for _ in 0..TRIES {
        if !listens() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    eprintln!("{SERVER} does not end");
}

/// How often somebody has begun to follow a server.
static FOLLOWERS: AtomicU64 = AtomicU64::new(0);

/// Sees to it that the server runs, with a new password if somebody wants one, and tells the desktop how many use this
/// computer. A server from before the desktop has started anew goes on.
pub fn begin(is_new: bool, teller: &Teller) -> Result<()> {
    if is_new {
        stop();
        // The old password would go on.
        if listens() {
            return Err(Error::other(format!("{SERVER} goes on")));
        }
    }
    let mut server = None;
    if !listens() {
        let settings = prepare(is_new)?;
        let socket = socket().ok_or_else(|| Error::other("there is no folder for the session"))?;
        let mut command = Command::new(SERVER);
        command.arg("--config").arg(settings).arg("--socket").arg(socket);
        // It outlives a desktop that starts anew, and nothing of it belongs into a journal.
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        let mut child = command.spawn()?;
        wait_for(&mut child)?;
        server = Some(child);
    }
    let teller = teller.clone();
    let turn = FOLLOWERS.fetch_add(1, Relaxed) + 1;
    std::thread::spawn(move || {
        if let Err(error) = follow(&teller) {
            eprintln!("nobody hears who uses this computer: {error}");
            // Without the sign on the bar nobody may be here. A server that has begun since then has a follower of its
            // own, and would only end because of the one before it.
            if FOLLOWERS.load(Relaxed) == turn {
                stop();
            }
        }
        if let Some(mut server) = server {
            _ = server.wait();
        }
        // Another one can run by now, and it tells its own number.
        if !listens() {
            teller.tell(|shell| shell.set_guests(0));
        }
    });
    Ok(())
}

fn wait_for(server: &mut Child) -> Result<()> {
    for _ in 0..TRIES {
        if listens() {
            return Ok(());
        }
        if let Some(status) = server.try_wait()? {
            return Err(Error::other(format!("{SERVER} ends with {status}")));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    _ = server.kill();
    _ = server.wait();
    Err(Error::other(format!("{SERVER} does not listen")))
}

/// Tells how many there are until the server ends.
fn follow(teller: &Teller) -> Result<()> {
    let mut events = control(&["event-receive"])?.stdout(Stdio::piped()).spawn()?;
    let told = tell_guests(teller, &mut events);
    _ = events.kill();
    events.wait()?;
    if told? && listens() { Err(Error::other(format!("{CONTROL} has ended"))) } else { Ok(()) }
}

/// Whether the desktop is still there when `events` has ended.
fn tell_guests(teller: &Teller, events: &mut Child) -> Result<bool> {
    // Asked after the ear is open, so that nobody comes in between.
    let there = control(&["client-list"])?.output()?;
    let mut goes_on = teller.tell({
        let count = guests(&String::from_utf8_lossy(&there.stdout));
        move |shell| shell.set_guests(count)
    });
    if let Some(lines) = events.stdout.take() {
        for line in BufReader::new(lines).lines() {
            if let Some(count) = count_in(&line?) {
                goes_on = teller.tell(move |shell| shell.set_guests(count));
            }
            if !goes_on {
                break;
            }
        }
    }
    Ok(goes_on)
}

/// From the list of all who are there.
fn guests(text: &str) -> usize {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|all| Some(all.as_array()?.len()))
        .unwrap_or(0)
}

/// From a line that tells that somebody has come or gone.
fn count_in(line: &str) -> Option<usize> {
    let event: serde_json::Value = serde_json::from_str(line).ok()?;
    if !matches!(event["method"].as_str()?, "client-connected" | "client-disconnected") {
        return None;
    }
    usize::try_from(event["params"]["connection_count"].as_u64()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_comes_in_without_a_password() {
        let text = settings(Path::new("/home/a/.config/plumora/afar"), "a", "secret");
        for line in ["enable_auth=true", "relax_encryption=false", "username=a", "password=secret"] {
            assert!(text.lines().any(|known| known == line), "{line}");
        }
        assert!(text.contains("certificate_file=/home/a/.config/plumora/afar/certificate.pem\n"));
        let (one, other) = (new_password().unwrap(), new_password().unwrap());
        assert!(one != other && one.len() == LENGTH && one.bytes().all(|sign| sign.is_ascii_alphanumeric()));
    }

    #[test]
    fn who_comes_and_goes_is_counted() {
        let come =
            r#"{"method":"client-connected","params":{"id":"0x1","address":null,"connection_count":2}}"#;
        assert_eq!(count_in(come), Some(2));
        assert_eq!(count_in(&come.replace("connected", "disconnected").replace('2', "0")), Some(0));
        for odd in
            ["", "nonsense", r#"{"method":"capture-changed","params":{"output":"A"}}"#, r#"{"method":7}"#]
        {
            assert_eq!(count_in(odd), None, "{odd}");
        }
        assert_eq!([guests("[]"), guests(r#"[{"id":"1"},{"id":"2"}]"#), guests("x")], [0, 2, 0]);
    }

    #[test]
    fn a_secret_is_only_for_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let file = std::env::temp_dir().join(format!("plumora-afar-{}", std::process::id()));
        std::fs::write(&file, "old").unwrap();
        write_private(&file, "new").unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        std::fs::remove_file(&file).unwrap();
    }
}
