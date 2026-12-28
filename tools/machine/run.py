#!/usr/bin/env python3
"""Starts a system of prepare.sh in QEMU and does what the script in it asks for: run.py <disk> <kernel> <initrd>
<new folder for the pictures>. It ends with 0 if everything has passed."""
import json, os, re, socket, subprocess, sys, tarfile, threading, time

disk, kernel, initrd, pictures = sys.argv[1:]
os.makedirs(pictures)
pictures = os.path.abspath(pictures)
control = os.path.join(pictures, "qmp")
given = os.path.join(pictures, "given.tar")
machine = subprocess.Popen(
    ["qemu-system-x86_64", "-machine", "q35,accel=kvm:tcg", "-cpu", "max", "-smp", "2", "-m", "3072", "-no-reboot",
     "-display", "none", "-device", "virtio-vga,xres=1366,yres=768", "-device", "qemu-xhci", "-device", "usb-kbd",
     "-device", "usb-tablet", "-audiodev", "none,id=a", "-device", "intel-hda", "-device", "hda-duplex,audiodev=a",
     "-drive", f"if=virtio,format=raw,file={disk}", "-kernel", kernel, "-initrd", initrd,
     "-device", "virtio-serial", "-chardev", f"file,id=given,path={given}",
     "-device", "virtserialport,chardev=given,name=plumora",
     "-append", "root=/dev/vda rw console=ttyS0 quiet systemd.show_status=0 selinux=0 systemd.firstboot=off audit=0",
     "-serial", "stdio", "-monitor", "none", "-qmp", f"unix:{control},server,nowait"],
    stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, errors="replace")

link = None
def tell(command, **words):
    global link
    if link is None:
        plain = socket.socket(socket.AF_UNIX)
        plain.connect(control)
        link = plain.makefile("rw")
        link.readline()
        tell("qmp_capabilities")
    link.write(json.dumps({"execute": command, "arguments": words}) + "\n")
    link.flush()
    while True:
        answer = json.loads(link.readline())
        if "error" in answer:
            print("QEMU says:", answer["error"]["desc"])
        if "return" in answer or "error" in answer:
            return

def press(name):
    keys = ["shift", name.lower()] if name.isupper() and len(name) == 1 else [{"-": "minus"}.get(name, name)]
    tell("send-key", keys=[{"type": "qcode", "data": key} for key in keys])
    time.sleep(0.08)

def move(across, down):
    axes = {"x": int(across) * 32767 // 1366, "y": int(down) * 32767 // 768}
    tell("input-send-event",
         events=[{"type": "abs", "data": {"axis": axis, "value": value}} for axis, value in axes.items()])

passed, start = False, time.time()
# Also one that says nothing any more.
limit = threading.Timer(900, machine.kill)
limit.start()
for line in machine.stdout:
    line = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", line).strip()
    if not line:
        continue
    print(f"{time.time() - start:6.1f} {line}", flush=True)
    word, _, rest = line.partition(" ")
    if word == "@shot":
        tell("screendump", filename=os.path.join(pictures, rest + ".png"), format="png")
    elif word == "@type":
        for sign in rest:
            press(sign)
    elif word == "@key":
        press(rest)
    elif word == "@move":
        move(*rest.split())
    elif word == "@passed":
        passed = True
machine.wait()
limit.cancel()
if os.path.exists(control):
    os.remove(control)
# What the script inside has written to /dev/virtio-ports/plumora.
if os.path.getsize(given):
    with tarfile.open(given) as files:
        files.extractall(pictures, filter="data")
os.remove(given)
sys.exit(0 if passed else 1)
