//! Starts a machine and does what the script in it asks for. Its folder has `disk.qcow2`, `vmlinuz`, `initrd` and
//! `given.tar`; the pictures go to `pictures` in it.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::asked::{Asked, read};
use crate::steps::{empty, run};

/// Longer than every script needs, also without KVM.
const LONGEST: Duration = Duration::from_secs(900);

pub fn start(folder: &Path) -> Result<(), String> {
    let pictures = folder.join("pictures");
    empty(&pictures)?;
    // The disk stays as it is: what the machine writes goes to a file beside it.
    run(Command::new("qemu-img").current_dir(folder).stdout(Stdio::null()).args([
        "create",
        "-f",
        "qcow2",
        "-b",
        "disk.qcow2",
        "-F",
        "qcow2",
        "run.qcow2",
    ]))?;
    // The names of sockets may only be short, and not every folder can hold them.
    let sockets = std::env::temp_dir().join(format!("plumora-machine-{}", std::process::id()));
    empty(&sockets)?;
    let machine = Machine(qemu(folder, &sockets).spawn().map_err(|error| format!("cannot start QEMU: {error}"))?);
    let done = serve(machine, &sockets, &pictures);
    let _ = fs::remove_dir_all(&sockets);
    let _ = fs::remove_file(folder.join("run.qcow2"));
    done
}

/// It is gone when this is.
struct Machine(Child);

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn qemu(folder: &Path, sockets: &Path) -> Command {
    let mut command = Command::new("qemu-system-x86_64");
    command.current_dir(folder).stdin(Stdio::null());
    command.args(["-machine", "q35", "-accel", "kvm", "-accel", "tcg", "-cpu", "max", "-smp", "2", "-m", "3072"]);
    command.args(["-no-reboot", "-display", "none", "-monitor", "none", "-serial", "stdio", "-nic", "none"]);
    command.args(["-device", "virtio-vga,xres=1366,yres=768", "-device", "qemu-xhci"]);
    command.args(["-device", "usb-kbd", "-device", "usb-tablet", "-device", "virtio-rng-pci"]);
    command.args(["-drive", "if=virtio,format=qcow2,file=run.qcow2,cache=unsafe"]);
    command.args(["-drive", "if=virtio,format=raw,file=given.tar,readonly=on"]);
    command.args(["-kernel", "vmlinuz", "-initrd", "initrd", "-append"]);
    command.arg("root=/dev/vda rw console=tty0 console=ttyS0 quiet selinux=0 systemd.firstboot=off");
    let place = |name: &str| sockets.join(name).display().to_string();
    command.args(["-qmp", &format!("unix:{},server=on,wait=off", place("control"))]);
    command.args(["-device", "virtio-serial", "-device", "virtserialport,chardev=asks,name=plumora"]);
    command.args(["-chardev", &format!("socket,id=asks,path={},server=on,wait=off", place("asks"))]);
    command
}

fn serve(mut machine: Machine, sockets: &Path, pictures: &Path) -> Result<(), String> {
    let start = Instant::now();
    let mut control = Control::new(reach(&sockets.join("control"), &mut machine)?)?;
    let asks = reach(&sockets.join("asks"), &mut machine)?;
    asks.set_read_timeout(Some(LONGEST)).map_err(|error| format!("cannot set a limit: {error}"))?;
    let mut answers = asks.try_clone().map_err(|error| format!("cannot answer the machine: {error}"))?;
    for line in BufReader::new(asks).lines() {
        let line = line.map_err(|error| format!("the machine says nothing any more: {error}"))?;
        println!("{:6.1} asks: {line}", start.elapsed().as_secs_f32());
        let asked = read(&line);
        let answer = match &asked {
            Ok(Asked::Passed | Asked::Failed(_)) => Ok(()),
            Ok(asked) => control.does(asked, pictures),
            Err(error) => Err(error.clone()),
        };
        let answer = answer.map_or_else(|error| error.replace('\n', " "), |()| "ok".to_string());
        writeln!(answers, "{answer}").map_err(|error| format!("cannot answer the machine: {error}"))?;
        match asked {
            Ok(Asked::Passed) => return Ok(()),
            Ok(Asked::Failed(why)) => return Err(format!("the machine says: {why}")),
            _ => {}
        }
        if start.elapsed() > LONGEST {
            return Err("the machine takes too long".to_string());
        }
    }
    Err("the machine has ended before its script".to_string())
}

/// QEMU makes its sockets a moment after it has started.
fn reach(path: &Path, machine: &mut Machine) -> Result<UnixStream, String> {
    for _ in 0..100 {
        if let Ok(stream) = UnixStream::connect(path) {
            return Ok(stream);
        }
        if let Ok(Some(ended)) = machine.0.try_wait() {
            return Err(format!("QEMU has ended: {ended}"));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("cannot reach QEMU at {}", path.display()))
}

/// Talks to QEMU itself.
struct Control {
    says: BufReader<UnixStream>,
    hears: UnixStream,
}

impl Control {
    fn new(stream: UnixStream) -> Result<Self, String> {
        let hears = stream.try_clone().map_err(|error| format!("cannot talk to QEMU: {error}"))?;
        let mut control = Self { says: BufReader::new(stream), hears };
        control.next()?;
        control.tell("qmp_capabilities", json!({}))?;
        Ok(control)
    }

    fn does(&mut self, asked: &Asked, pictures: &Path) -> Result<(), String> {
        match asked {
            Asked::Shot(name) => {
                let file = pictures.join(format!("{name}.png"));
                self.tell("screendump", json!({"filename": file, "format": "png"}))
            }
            Asked::Key(keys) => {
                let keys: Vec<Value> = keys.iter().map(|key| json!({"type": "qcode", "data": key})).collect();
                self.tell("send-key", json!({"keys": keys}))
            }
            Asked::Move(across, down) => {
                let axis = |name: &str, place: &u32| json!({"type": "abs", "data": {"axis": name, "value": place * 32767 / 1000}});
                self.tell("input-send-event", json!({"events": [axis("x", across), axis("y", down)]}))
            }
            Asked::Button(name, down) => {
                let event = json!({"type": "btn", "data": {"button": name, "down": down}});
                self.tell("input-send-event", json!({"events": [event]}))
            }
            Asked::Passed | Asked::Failed(_) => Ok(()),
        }
    }

    fn tell(&mut self, command: &str, words: Value) -> Result<(), String> {
        writeln!(self.hears, "{}", json!({"execute": command, "arguments": words}))
            .map_err(|error| format!("cannot talk to QEMU: {error}"))?;
        loop {
            // In between it reports what happens in the machine.
            let answer = self.next()?;
            if let Some(error) = answer.get("error") {
                return Err(format!("QEMU says: {}", error["desc"].as_str().unwrap_or("no")));
            }
            if answer.get("return").is_some() {
                return Ok(());
            }
        }
    }

    fn next(&mut self) -> Result<Value, String> {
        let mut line = String::new();
        self.says.read_line(&mut line).map_err(|error| format!("cannot hear QEMU: {error}"))?;
        serde_json::from_str(&line).map_err(|error| format!("cannot understand QEMU: {error}"))
    }
}
