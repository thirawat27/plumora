#!/usr/bin/env python3
"""Starts Luminus as a desktop does, together with programs that it trusts: desktop.py <luminus> <program>...

Only trusted programs see luminus-shell-v1. Each of them gets a connection of its own, so that nobody else can say that
it is one of them. docs/protocol.md explains it.
"""

import os
import socket
import subprocess
import sys


def start_trusted(door, program):
    """One end of a new connection goes to Luminus, the other one to the program."""
    ours, theirs = socket.socketpair()
    socket.send_fds(door, [b"\0"], [ours.fileno()])
    ours.close()
    settings = dict(os.environ, WAYLAND_SOCKET=str(theirs.fileno()))
    subprocess.Popen([program], env=settings, pass_fds=[theirs.fileno()])
    theirs.close()


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    door, inside = socket.socketpair()
    hears, says = os.pipe()
    manager = subprocess.Popen(
        [sys.argv[1], "--ready", str(says), "--trusted", str(inside.fileno())],
        pass_fds=[says, inside.fileno()],
    )
    inside.close()
    os.close(says)
    # Luminus writes two lines once programs may come, and closes its end.
    with os.fdopen(hears) as ready:
        names = ready.read().split("\n")
    if len(names) < 2:
        sys.exit("Luminus has not started")
    os.environ["WAYLAND_DISPLAY"], os.environ["DISPLAY"] = names[:2]
    for program in sys.argv[2:]:
        start_trusted(door, program)
    # All other programs of the session would be started here, without WAYLAND_SOCKET.
    sys.exit(manager.wait())


if __name__ == "__main__":
    main()
