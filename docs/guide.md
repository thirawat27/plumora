# Use Plumora

From the installation to the day on which you remove it again. There is no finished version yet: until there is one, use
Plumora in a virtual machine, and [build the package](../README.md#build-it) yourself.

## What the computer needs

- A graphics card whose driver knows KMS, which is every usual one. Without 3D it works as well, with less blur.
- glibc 2.34 or newer, or the package for Alpine.
- D-Bus and polkit. Each package brings them, and the installer of the archive says when something is missing.

Some pages need a service that most distributions have anyway. Without it that page says so, and the rest works:

| For | It needs |
| --- | --- |
| Wi-Fi, cables and VPNs | NetworkManager. Programs such as iwd or ConnMan alone are not enough |
| Wi-Fi with a code | `zbarcam` and `zbarimg` of ZBar, in the package `zbar-tools` or `zbar`. That of Alpine has only `zbarimg`, for pictures |
| Showing the screen in a call, and using the computer from far away | PipeWire with WirePlumber, and `xdg-desktop-portal` with `xdg-desktop-portal-gtk` |
| Videos of the screen | PipeWire with WirePlumber, and GStreamer with its plugins, see below |
| Unlocking with a security key | `pam_u2f` and `pamu2fcfg`, see below |
| Bluetooth | BlueZ |
| Sound | PipeWire or PulseAudio |
| The battery | UPower |
| Drives in the file manager | UDisks2 |
| Sleep, restart and shut down | logind or elogind |
| Printers | CUPS |
| Printers that Windows shares | `smbspool` of Samba, in the package `smbclient` or `samba-client` |
| The time and its zone | Nothing. It uses systemd, and does without it on OpenRC, runit and System V |
| A firewall | firewalld or ufw |

The packages for Debian, Fedora, openSUSE and Arch name what is only needed for some things as recommended, suggested or
optional. That for Alpine and the archive cannot, so here are the names:

| Distribution | Videos of the screen | A security key |
| --- | --- | --- |
| Debian, Ubuntu | `gstreamer1.0-tools`, `gstreamer1.0-plugins-base`, `-good` and `-bad` | `libpam-u2f`, `pamu2fcfg` |
| Fedora | `gstreamer1`, `gstreamer1-plugins-base`, `-good` and `-bad-free` | `pam-u2f`, `pamu2fcfg` |
| openSUSE | `gstreamer-utils`, `gstreamer-plugins-base`, `-good` and `-bad` | `pam_u2f` |
| Arch | `gstreamer`, `gst-plugins-base`, `-good` and `-bad` | `pam-u2f` |
| Alpine | `gstreamer-tools`, `gst-plugins-base`, `-good` and `-bad` | `pam-u2f` |

Windows can ask who prints on a printer that it shares. Plumora does not keep that name and password: the window for printing asks
for them. A program whose window does not ask leaves the document waiting, and the page "Printers" shows it.

## Install it

Each of these adds Plumora to the list of desktops at the login, and changes nothing else. The desktop that you have
stays. In place of `<version>` stands what your file is called.

| Distribution | Command |
| --- | --- |
| Debian, Ubuntu | `sudo apt install ./plumora_<version>.deb` |
| Fedora | `sudo dnf install ./plumora-<version>.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./plumora-<version>.rpm` |
| Arch | `sudo pacman -U plumora-<version>.pkg.tar.zst` |
| Alpine | `sudo apk add --allow-untrusted ./plumora-<version>.apk` |
| All others with glibc, such as Linux Mint, Manjaro, CachyOS, AlmaLinux, Void and Devuan | the archive, see below |

Packages are for the version of the distribution in their name. On another one, take the archive:

```sh
tar -xf plumora-<version>-x86_64.tar.xz
cd plumora-<version>-x86_64
./install.sh --check      # only says what is missing
sudo ./install.sh         # into /usr/local, or elsewhere with --prefix
```

Then log out, choose **Plumora** at the login screen, and log in. If your login screen does not show desktops for
Wayland, there is [one of our own](greeter.md).

## The first login

A window asks for the language, the keyboard, the network and the look. All of it can be skipped, and changed later in
the settings. `plumora welcome` opens the window again.

## Every day

| Keys | What they do |
| --- | --- |
| Super | The start menu. Type at once to find a program, a file or a setting, or to do a sum. Or say what you want: `meeting tomorrow at 10`, `wake me at 7`, `dark mode on` |
| Super+A | The control panel: network, sound, light, notifications and the calendar |
| Super+Tab | All windows and workspaces |
| Alt+Tab | The next window |
| Super+Left, Super+Right | The window takes half of the screen |
| Super+Up, Super+Down | It fills the screen, and goes back or away |
| Super+T | The windows of the workspace arrange themselves in the next way |
| Super+Enter | A terminal |
| Alt+F4 | Closes the window |
| Super+Shift+T | Opens the window again that you have closed by mistake |
| Super+V | What you have copied |
| Super+. | Emoji and signs |
| Super+Shift+S | The shelf: files, pictures and texts wait there for their new place |
| Print | A picture of the screen |
| Super+L | Locks the screen |
| Super+Equal, Super+Minus | The magnifier |
| Super+Ctrl+Return | Reads aloud what is on the screen |
| Super+Ctrl+O | The keyboard on the screen |
| Super+Alt+R | Begin and end a video of the screen |
| Super+Alt+D | Draw on the screen while everything goes on, for a video or a talk |
| Ctrl+Shift+Escape | The task manager |
| Ctrl+Alt+Delete | Log out, sleep, restart or shut down |

The page "Shortcuts" in the settings has all of them, and can change them together with the bars in one go.
Files go to a phone and come from it with a code for its camera: "Send to a phone" stands in the menu of every file. What
that means for others in the same network is told [with the command](command.md#to-and-from-a-phone).

Whatever can be set is also [in one file](settings.md), and scripts use [the command](command.md).

## Its languages

Plumora speaks English, Thai, Arabic, Chinese (simplified and traditional), French, German, Hindi, Indonesian, Japanese,
Korean, Portuguese (of Brazil), Russian, Spanish and Vietnamese. Choose one under Settings, Language: the desktop uses it from
the next login on. Chinese, Japanese, Korean and Hindi need a font of your distribution with their signs, such as Noto.

Most of these texts have not been read by somebody who grew up with the language. To mend one, or to add a language, copy a file from
[assets/words](../assets/words) to `/usr/local/share/plumora/words/`, such as `de.po` or `pt_BR.po`, and change it there. Only the texts
in it count, all others stay as they are, and a program reads it when it starts. Send it to the project and everybody has it.

- What stands in braces, such as `{time}`, keeps its name and has to be there. A text without it is not used.
- The search finds emoji by their names in English, Thai and Arabic only, and events typed as a sentence are understood in English and
  Thai, and partly in Arabic.

## When something is wrong

- **The computer is slow, has no internet or no sound, or its battery empties fast:** the page "Problems" in the settings
  says why, and has a button that mends it. So does the start menu: type "slow", "no internet" or "no sound". In a terminal it
  is `plumora why`.
- **A program has ended by itself:** the page "Problems" in the settings keeps what is known of it, and so does
  `plumora crashes`.
- **The desktop behaves strangely:** `plumora restart` begins its parts anew. Your windows stay open.
- **A setting made it worse:** `plumora check` names what is wrong in the file. To go back to all that is usual, move
  `~/.config/plumora/settings.toml` away.
- **It does not start at all:** press Ctrl+Alt+F3, log in there, and remove it as below, or choose another desktop at the
  login screen.
- Then [tell us](https://github.com/thirawat27/plumora/issues), with the name of your distribution.

## Update it

Install the new file over the old one, with the same command. Your settings stay, and the new version counts from the next
login.

## Remove it

1. If you use the login screen of Plumora, [switch it off](greeter.md#switch-it-off) first. Without that nobody can log in
   any more.
2. Log in with another desktop, or on a console.
3. Remove the package:

| Distribution | Command |
| --- | --- |
| Debian, Ubuntu | `sudo apt remove plumora` |
| Fedora | `sudo dnf remove plumora` |
| openSUSE | `sudo zypper remove plumora` |
| Arch | `sudo pacman -R plumora` |
| Alpine | `sudo apk del plumora` |
| The archive | `sudo sh /usr/local/lib/plumora/uninstall.sh` |

Nothing of Plumora stays in the system. What belongs to you stays in your home:

| Folder | What is in it |
| --- | --- |
| `~/.config/plumora` | Your settings |
| `~/.local/share/plumora` | **Your calendars**, and pictures of looks that you have opened |
| `~/.local/state/plumora` | What was used last, and other things that it remembers |

Whoever does not want them any more deletes these three. Keep the calendars if you still need them: they are plain iCalendar
files, and other programs can read them.
