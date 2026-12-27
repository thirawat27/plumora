# Extensions for Plumora

An extension adds something to the desktop: a word on the bar with a view that opens from it, a switch in the
panel, results in the search, something on the desktop, or something that can be done with files. This page is
for people who write one.

An extension is a **program of its own**, in any language. It says in lines of JSON what it wants to show, and
Plumora draws it in the look of the desktop. It never draws by itself, it runs in a closed room, and it has only
what it asked for and what the person allowed. If it hangs, crashes or says too much, the desktop ends it and
goes on.

## A first one

Make a folder `org.example.hello` with two files. `extension.json`:

```json
{
  "plumora": 1,
  "id": "org.example.hello",
  "version": "1.0",
  "name": { "en": "Hello", "th": "สวัสดี" },
  "text": { "en": "Counts how often you have said hello" },
  "author": "Mali",
  "icon": "smile",
  "run": ["python3", "hello.py"],
  "shows": ["bar"]
}
```

`hello.py`:

```python
import json, sys

def say(what):
    print(json.dumps(what), flush=True)

count = 0

def show():
    say({"type": "bar", "icon": "smile", "text": str(count), "hint": "Hello"})
    say({"type": "view", "title": "Hello", "rows": [
        {"type": "value", "icon": "smile", "text": str(count), "note": "times"},
        {"type": "button", "id": "more", "icon": "plus", "text": "Say hello", "strong": True},
    ]})

say({"plumora": 1})
show()
for line in sys.stdin:
    event = json.loads(line)
    if event["type"] == "click" and event.get("id") == "more":
        count += 1
        show()
```

Install it and turn it on. In the settings this is the page **Extensions**; in a terminal:

```
plumora extension install org.example.hello
plumora extension on org.example.hello
```

The same can be done in a shell. This one shows how long the computer has been on, once a minute
(`"run": ["sh", "uptime.sh"]` and `"update": 60` in its file):

```sh
#!/bin/sh
echo '{"plumora": 1}'
while read -r line; do
    case $line in *'"type":"hello"'* | *'"type":"update"'*) ;; *) continue ;; esac
    read -r seconds rest < /proc/uptime
    echo "{\"type\": \"bar\", \"icon\": \"clock\", \"text\": \"$((${seconds%.*} / 3600)) h\"}"
done
```

## How the two talk

* Each line on the output of the extension is one JSON object, in UTF-8. Each line on its input is one too.
* The first line of both has `"plumora": 1`, the version of this interface. All others have a `"type"`.
* **Whatever is not known is left out**, by both: a type, a field, an icon. So an old extension works on a new
  desktop, and a new one on an old desktop. The number changes only if that is ever no longer possible.
* When its input ends, an extension has a second and a half to finish. Then its room is gone.
* It may also end by itself, without an error, as soon as it has said everything. What it has shown stays, and it
  is started again when there is something to tell it. That is the best way for one that seldom has something to
  do: it then needs no memory at all.
* Remember to write each line out at once (`flush`).
* What it writes to its error output is kept for the person: the last line is shown when it has failed.

## The file `extension.json`

| Field | |
| --- | --- |
| `plumora` | `1` |
| `id` | Its name for computers, such as `org.example.hello`: small letters, digits, `-` and at least one dot. The installed folder is called like this. |
| `version` | Any text |
| `name`, `text`, `author` | A text, or one for each language: `{"en": "Hello", "pt_BR": "Olá"}`. English is taken where a language is missing. |
| `link` | A page about it, `https://…` |
| `icon` | An icon, see below. A picture has to be in the folder of the extension, with at most 512 × 512 points. |
| `run` | The program and its words, without a shell: `["python3", "hello.py"]` or `["./hello"]`. It starts in its own folder. Say in `text` if it needs a program that not every computer has. |
| `shows` | Where it shows something: `bar`, `tile` (a switch in the panel), `desktop`, `search` |
| `update` | How many seconds are between two `update` events, at most 86400. Leave it out if you need none. |
| `needs` | What it wants to be allowed to do, see below |
| `settings` | What people can choose, see below |
| `files` | What can be done with files, see below |

### What it can ask for

The person reads this in plain words before it is turned on, and is asked again when an update wants more.

| In `needs` | |
| --- | --- |
| `"network": true` | The internet and the network at home. Without this there is no network at all. |
| `"read": ["pictures", "~/My notes"]` | Reads these folders: `desktop`, `documents`, `downloads`, `music`, `pictures`, `videos`, or one below the home folder that is not hidden. Its name has no space at its end, and no letters that turn the direction of the others. In the room they are `/read/pictures` and `/read/My notes`. |
| `"clipboard": true` | Puts a text into the clipboard. Nobody can read the clipboard. |
| `"programs": true` | Starts programs that are installed, and opens pages in the browser |
| `"messages": true` | Shows messages |

`"search"` in `shows`, `files`, and an `update` of less than a minute are asked for in the same way.

### Settings

```json
"settings": [
  {"name": "place",  "type": "text",   "label": {"en": "Place"}, "hint": "Bangkok", "usual": ""},
  {"name": "large",  "type": "switch", "label": "Large", "note": "Needs more room", "usual": true},
  {"name": "pause",  "type": "number", "label": "Pause", "least": 5, "most": 60, "step": 5, "unit": "min", "usual": 20},
  {"name": "degree", "type": "choice", "label": "Degrees", "usual": "c",
   "choices": [{"value": "c", "label": "°C"}, {"value": "f", "label": "°F"}]}
]
```

Plumora shows them on the page of the extension and keeps them. The values are in `hello`, and come again in a
`settings` event when the person changes one. Do not ask for passwords: they would be kept as plain text.

### Something for files

```json
"files": [{"id": "count", "name": {"en": "Count the words"}, "icon": "document", "kinds": ["text/*"]}]
```

It stands in the menu of files. For each use the program is started a second time, with a `files` event after
`hello`; then its input ends. It can read those files, and nothing else. It has two minutes. A link is handed over
only if it leads to a place that people see: below their home folder or on a drive, and not in a hidden folder. A file
whose name is not in UTF-8 has to be renamed first. In both cases the person is told, and nothing is started.

## What an extension hears

| `type` | Other fields | |
| --- | --- | --- |
| `hello` | `plumora`, `language` (`"pt"`), `locale` (`"pt_BR"`), `direction` (`"ltr"`, `"rtl"`), `dark`, `half_days` (3 PM and not 15:00), `settings`, `data`, `read` | The first line. `data` is the folder that it can write to; `read` has the places of the folders that it may read. |
| `update` | | The time from its file has gone by. From a minute on it comes together with the clock on the bar. |
| `click` | `place` (`bar`, `tile`, `view`, `desktop`), `id`, `button` (`left`, `right`, `middle`) | A click. If there is a view, a left click on the bar opens it too. |
| `scroll` | `place`, `steps` | The wheel on the bar: above 0 is up. |
| `change` | `place`, `id`, `value` | A switch, a slider, a choice, or a field after Enter |
| `opened`, `closed` | | Its view. It need not be kept up to date while it is closed. |
| `search` | `number`, `text` | Something was typed into the search. Answer with `results` and the same `number`. |
| `choose` | `id`, `text` | One of its results was chosen. `text` is what was typed. |
| `settings` | `settings` | The person has changed something. |
| `look` | `dark` | The desktop has become dark or light. |
| `files` | `action`, `files` | See above. The files are places in the room. |

## What an extension says

| `type` | Fields | |
| --- | --- | --- |
| `bar` | `icon`, `text`, `number` (a small one on the icon), `progress` (0 to 1), `hint`, `hidden` | On the bar. A long text is cut. |
| `tile` | `icon`, `text`, `state`, `on`, `hidden` | A switch in the panel. A click on it comes as `click`; say yourself that it is `on` then. |
| `view` | `title`, `rows` | What opens from the bar |
| `desktop` | `title`, `rows`, `hidden` | On the desktop, once the person has put it there |
| `results` | `number`, `results`: `[{"id", "icon", "title", "text"}]`, at most 5 | For the search. They are shown only while nothing else was typed, so be quick. |
| `message` | `title`, `text` | At most three in a minute |
| `copy` | `text` | Puts it into the clipboard, only shortly after a click. This, `open` and `start` together work five times for each click. |
| `open` | `address` (`https://…`) | Opens a page, only shortly after a click |
| `start` | `program`: the name of its `.desktop` file without the end | Starts a program, only shortly after a click |
| `close` | | Closes its view |

Each one replaces what was there. Say it only when something has changed.

Above a `view` and what stands on the desktop there is always the icon and the name of the extension, from its file. A
`title` stands below that. What is typed into a `field` can always be read: there is none for passwords.

### Rows

| `type` | Fields |
| --- | --- |
| `title` | `text` |
| `text` | `text` (with lines), `color` (`quiet`, `accent`, `danger`), `bold` |
| `value` | `icon`, `text`, `note`: something large, such as a temperature |
| `item` | `icon`, `title`, `text`, `end` (stands at the end), `on` (is chosen), `id` (then it can be clicked) |
| `button` | `id`, `text`, `icon`, `strong` |
| `buttons` | `buttons`: up to 6 beside each other |
| `switch` | `id`, `text`, `on` |
| `slider` | `id`, `text`, `least`, `most`, `value` |
| `choice` | `id`, `text`, `choices`: `[{"value", "label"}]`, `value` |
| `field` | `id`, `hint`, `value` |
| `picture` | `file`, `height` |
| `progress` | `text`, `value` (0 to 1) |
| `divider` | |
| `list` | `rows`: these stand on a ground of their own. There is no list in a list. |

An **icon** is the name of one from Alovira, in small letters with `-`: `sun`, `cloud-rain`, `clock`, `coffee`,
`globe`. It takes the color of the text. A **picture** is a PNG file in the folder of the extension
(`sun.png`) or in its data (`/data/map.png`), of at most 4 MB and 2000 × 2000 points. An icon can be one too.
Change its name when you change a picture.

## The room

* `/extension` is its own folder, and cannot be changed. It is the current folder at the start.
* `/data` is for what it wants to keep, up to 100 MB. `HOME` is there too. It goes with the extension.
* `/usr` is the system, to read. So it finds `sh` and, where it is installed, `python3`.
* `/tmp` has 32 MB and is empty at each start.
* Nothing else of the computer is there: no files, no other programs, no windows, no sound, no bus, no passwords.
* `"network"` is all or nothing. It includes programs on this computer that listen to the network.

What it can use:

| | |
| --- | --- |
| Processes | 32 |
| Memory | 512 MB for each process; 300 MB for all together |
| Processor | Half of one for all together; everything of the person comes first |
| Files | 64 MB for each, 256 open ones |
| Lines | 256 KB each. 10 a second; for a short time 40 at once |
| Rows | 200 in a view |
| Texts | 200 letters, in a `text` row 4000, and 20 000 in all of these together |

An extension that wants more is slowed down, or ended with the reason on its page. The same happens to one that
says nonsense or does not read its input. One that has failed is started again; after the third time within ten
minutes it stays off, and the person is told.

Plumora closes the room with [Bubblewrap](https://github.com/containers/bubblewrap). **Where that is missing, or
where the system forbids it, extensions do not run**, and their page says so. Only those that come with Plumora
itself run there, as they are as trustworthy as the desktop. The sums for all processes together are kept by
systemd. Without it Plumora looks at them once a minute, so an extension can use more for a short time. With the
network, a kernel before 6.12 and X11 programs, there is no safe room for those of others either.

## Give it to others

Pack the folder as `.zip`, `.tar` or `.tar.gz`. People open it on the page **Extensions**. Links, devices and
files that would land outside of the folder are refused, and so is more than 64 MB or 2000 files. A newer one
replaces the older one and keeps its data and its settings.

It is a newer one if its `id`, its `author` (the English one) and its `link` are the same. If the author or the link
differs, the person is asked before it takes the place of the other. It then starts turned off, without rights and
settings, and with an empty `/data`. What the other one has kept is put aside, and comes back only with one of the same
author and link, or goes when the extension is removed. The same happens with an `id` of those that come with Plumora.

**The author and the link are only what the file claims. There is no signature, and nobody checks them:** whoever wants
to deceive can write the name of somebody else. So take extensions, and newer ones too, only from where you trust.

Try it as people will: `plumora extension list` shows which are on, and what is wrong with a file. The
page of an extension says why it was ended. Do not forget dark and light,
long words, and languages that are written from the right.

Three small ones come with Plumora, in `/usr/share/plumora/extensions`: the weather, a reminder of breaks, and the
time elsewhere. They use this same door.
