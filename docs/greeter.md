# The login screen

`plumora-greeter` is a login screen for [greetd](https://git.sr.ht/~kennylevinsen/greetd). It is a package of its own,
and installing it changes nothing: the login screen that you have stays until you switch this one on. The archive for all
other distributions has it inside.

It shows the people of the computer, asks for whatever PAM asks for, and starts the desktop that you choose. It
remembers who logged in last, and with which desktop. All of it works with the keyboard: Tab and the arrow keys go
around, Enter chooses, Escape goes back.

## Switch it on

1. Install `greetd` and `plumora-greeter`. The desktop itself, the package `plumora`, has to be there too. With the archive
   only `greetd` is missing.
2. Write down which login screen you have now, so that you can go back. With systemd this shows it:
   `systemctl status display-manager`
3. Keep the settings of greetd: `sudo cp /etc/greetd/config.toml /etc/greetd/config.toml.before`
4. In `/etc/greetd/config.toml`, change `command` below `[default_session]`, and leave `user` as it is. Each
   distribution has its own user for this, such as `_greetd` on Debian and `greeter` on Arch.

   ```toml
   [default_session]
   command = "plumora-greeter"
   user = "greeter"
   ```

   The package has the same as an example in `/usr/share/doc/plumora-greeter/config.toml`. The archive has it in
   `/usr/local/share/doc/plumora-greeter/config.toml`, where `command` is the whole path: greetd may not look into
   `/usr/local/bin` by itself.
5. Give it a place to remember who was here last, with the user from step 4. Without it the login screen works too,
   but on some distributions it forgets.

   ```sh
   sudo install -d -o greeter -m 700 /var/lib/plumora-greeter
   ```
6. Try whether you can log in on a console: Ctrl+Alt+F3, and back with Ctrl+Alt+F1 or F7. That is the way back if
   something is wrong.
7. Let greetd start with the computer in place of the login screen that you have. With systemd, where `gdm` stands for
   yours: `sudo systemctl disable gdm`, then `sudo systemctl enable greetd`. With OpenRC: `sudo rc-update del gdm`, then
   `sudo rc-update add greetd`. Then restart the computer.

## Switch it off

On a console if need be, the other way round: `sudo systemctl disable greetd`, then `sudo systemctl enable gdm`, and
restart the computer. To keep greetd with another login screen, put its settings back:
`sudo mv /etc/greetd/config.toml.before /etc/greetd/config.toml`. Do this before you remove the package.

## Settings

The keyboard and the language are those of the computer. Whoever looks after it can choose something else in
`/etc/plumora/greeter.toml`, with the names of [the settings of the desktop](settings.md). For example:

```toml
[keyboard]
layouts = ["us", "th"]
```

Super+Space goes to the next layout. The button with a keyboard opens one on the screen, and a tablet without a real one has
it from the beginning.

To have the login screen read aloud, switch on the reader in the same file:

```toml
[access]
reader = true
```

This needs Orca with a voice such as espeak-ng, Xwayland, and a user in step 4 who may use the sound of the computer. The
password is not spoken. If Orca is missing, the login screen works as before, and the log of greetd says why it is silent.

The pictures of people are those in `/var/lib/AccountsService/icons`, or `.face` in the home of somebody if the login
screen may read it. In most homes it may not.

## What it cannot do

- **Desktops for X11** are not in the list. They need somebody who starts an X server for them, and this does not do
  it.
- **An expired password** cannot be changed here, because greetd does not ask for a new one. The login screen says so.
  Log in on a console to choose a new one.
- **A fingerprint** works if PAM is set up for it in `/etc/pam.d/greetd`. While PAM waits for a finger, greetd listens
  to nothing else: a password that you type, or somebody else whom you choose, has to wait until PAM gives up on the
  finger.
- **Sleep, restart and shut down** are there only if logind or elogind lets the login screen do them without a
  password.
- People whom only the network knows are not in the list. Choose “Somebody else” and type the name.
