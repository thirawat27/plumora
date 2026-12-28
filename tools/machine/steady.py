#!/usr/bin/env python3
"""Finds views that jump or flicker, in what the desktop said to the compositor with WAYLAND_DEBUG=client:
steady.py <log> [--need <namespace>]... It ends with 1 if a view was moved or resized without its picture, and with 2
if one that is needed never changed, because then nothing was shown. steady.py --test tests itself."""
import re, sys, unittest

# What may be covered by windows gets no pictures then, and is moved at once.
BELOW = ("undora-wallpaper", "undora-icons", "undora-clock", "undora-thing")
# Older libraries write name@7, newer ones name#7.
LINE = re.compile(r"\[([^\]]+)\]\s+(?:\{[^}]*\}\s+)?(-> )?(\w+)[#@](\d+)\.(\w+)\((.*)\)\s*$")
NUMBER = re.compile(r"[#@](\d+)")
PLACE = ("set_size", "set_margin", "set_anchor")


class View:
    def __init__(self, surface, name):
        self.surface, self.name = surface, name
        self.known, self.told, self.scale = {}, {}, 1
        self.picture, self.has_new, self.is_shown = None, False, False


def read(log):
    """The breaches as (namespace, what, time), and the names of the views that were changed while they were shown."""
    layers, surfaces, sizes, found, changed = {}, {}, {}, [], set()
    had_bar, is_gone = False, False
    for line in log.splitlines():
        match = LINE.search(line)
        if not match or not match[2]:
            continue
        time, _, kind, number, call, words = match.groups()
        time = f"[{time}]"
        parts = [word.strip() for word in words.split(",")]
        if call == "get_layer_surface":
            layer, surface = (NUMBER.search(part)[1] for part in parts[:2])
            layers[layer] = surfaces[surface] = View(surface, parts[-1].strip('"'))
        elif call in ("create_buffer", "create_immed"):
            first = 2 if call == "create_buffer" else 1
            sizes[NUMBER.search(parts[0])[1]] = tuple(int(part) for part in parts[first:first + 2])
        elif kind == "zwlr_layer_surface_v1" and number in layers:
            view = layers[number]
            if call in PLACE:
                view.told[call] = tuple(parts)
            elif call == "destroy":
                del layers[number]
                surfaces.pop(view.surface, None)
        elif kind == "wl_surface" and number in surfaces:
            view = surfaces[number]
            if call == "set_buffer_scale":
                view.scale = int(parts[0])
            elif call == "attach":
                new = NUMBER.search(parts[0])
                view.picture, view.has_new = sizes.get(new[1]) if new else None, bool(new)
            elif call == "commit":
                is_moved = any(view.known.get(name) != value for name, value in view.told.items())
                if is_moved and view.is_shown and not view.name.startswith(BELOW):
                    changed.add(view.name)
                    if not view.has_new:
                        found.append((view.name, "moved without a picture", time))
                view.known.update(view.told)
                wanted = view.known.get("set_size", ("0", "0"))
                if view.has_new and view.picture and not view.name.startswith(BELOW):
                    pairs = zip(view.picture, (int(side) * view.scale for side in wanted))
                    if any(side and side != real for real, side in pairs):
                        found.append((view.name, "picture in the old size", time))
                view.is_shown |= view.has_new
                view.has_new, view.told = False, {}
        has_bar = any(view.name == "undora-bar" and view.is_shown for view in layers.values())
        if had_bar and not has_bar and not is_gone:
            found.append(("undora-bar", "no bar", time))
        had_bar, is_gone = had_bar or has_bar, had_bar and not has_bar
    return found, changed


def breaches(log):
    return read(log)[0]


def result(log, needed):
    """What the program ends with, and what it prints."""
    found, changed = read(log)
    missing = [name for name in needed if name not in changed]
    lines = [f"{time} {name}: {what}" for name, what, time in found]
    lines += [f"{name} was never moved or resized" for name in missing]
    lines.append(f"{len(found)} breaches; changed while shown: {', '.join(sorted(changed)) or 'nothing'}")
    return (1 if found else 2 if missing else 0), lines


def opened(name="undora-quick", layer=31, surface=30, buffer=41, sign="#"):
    made = f"new id zwlr_layer_surface_v1#{layer}, wl_surface#{surface}"
    text = f"""[1.0] -> zwlr_layer_shell_v1#9.get_layer_surface({made}, nil, 3, "{name}")
[1.1] -> zwlr_layer_surface_v1#{layer}.set_size(392, 646)
[1.2] -> wl_surface#{surface}.commit()
[1.3] -> wl_shm_pool#40.create_buffer(new id wl_buffer#{buffer}, 0, 392, 646, 1568, 0)
[1.4] -> wl_surface#{surface}.attach(wl_buffer#{buffer}, 0, 0)
[1.5] -> wl_surface#{surface}.commit()
"""
    return text.replace("#", sign)


BIGGER = "[2.0] -> zwlr_layer_surface_v1#31.set_size(392, 746)\n"
PICTURE = """[2.1] -> zwp_linux_buffer_params_v1#50.create_immed(new id wl_buffer#51, 392, 746, 875713089, 0)
[2.2] -> wl_surface#30.attach(wl_buffer#51, 0, 0)
"""
COMMIT = "[2.3] -> wl_surface#30.commit()\n"


class Tests(unittest.TestCase):
    def test_a_size_alone_is_a_breach(self):
        self.assertEqual(breaches(opened() + BIGGER + COMMIT), [("undora-quick", "moved without a picture", "[2.3]")])

    def test_a_size_with_its_picture_is_none(self):
        self.assertEqual(read(opened() + BIGGER + PICTURE + COMMIT), ([], {"undora-quick"}))

    def test_the_same_size_again_is_none(self):
        self.assertEqual(read(opened() + BIGGER.replace("746", "646") + COMMIT), ([], set()))

    def test_an_old_size_is_a_breach(self):
        old = "[2.2] -> wl_surface#30.attach(wl_buffer#41, 0, 0)\n"
        self.assertEqual(breaches(opened() + BIGGER + old + COMMIT),
                         [("undora-quick", "picture in the old size", "[2.3]")])

    def test_scale_2_wants_twice_the_pixels(self):
        scale = "[1.9] -> wl_surface#30.set_buffer_scale(2)\n"
        self.assertEqual(len(breaches(opened() + scale + BIGGER + PICTURE + COMMIT)), 1)
        large = PICTURE.replace("392, 746", "784, 1492")
        self.assertEqual(breaches(opened() + scale + BIGGER + large + COMMIT), [])

    def test_a_gap_without_a_bar(self):
        bar, end = opened("undora-bar"), "[3.0] -> zwlr_layer_surface_v1#31.destroy()\n"
        other = opened("undora-bar", 61, 60, 71)
        self.assertEqual(breaches(bar + end + other), [("undora-bar", "no bar", "[3.0]")])
        self.assertEqual(breaches(bar + other + end), [])

    def test_both_ways_to_write_an_object(self):
        log = (opened() + BIGGER + COMMIT).replace("#", "@").replace("] ", "] {Default Queue} ")
        self.assertEqual(len(breaches(log)), 1)

    def test_a_needed_view_that_never_changed_ends_with_2(self):
        self.assertEqual(result(opened(), ["undora-quick"])[0], 2)
        self.assertEqual(result(opened() + BIGGER + PICTURE + COMMIT, ["undora-quick"])[0], 0)
        self.assertEqual(result(opened() + BIGGER + COMMIT, ["undora-peek"])[0], 1)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        unittest.main(argv=sys.argv[:1])
    words = sys.argv[1:]
    needed = [words[at + 1] for at, word in enumerate(words) if word == "--need"]
    with open(words[0], errors="replace") as file:
        code, lines = result(file.read(), needed)
    print("\n".join(lines))
    sys.exit(code)
