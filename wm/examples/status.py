#!/usr/bin/env python3
"""Writes a line with the workspaces and the title of the window that is used, whenever one of them changes.

Such a line is what many bars can show. Start it from a program that runs in Luminus:

    python3 status.py
"""

import json
import subprocess


def used_title():
    said = subprocess.run(["luminus", "get", "windows"], capture_output=True, text=True, check=True)
    return next((window["title"] for window in json.loads(said.stdout) if window["active"]), "")


def draw_spaces(screens):
    # The screen that was used last. The workspace that it shows stands in [ ], and one without windows is a dot.
    screen = next((screen for screen in screens if screen["active"]), None)
    if screen is None:
        return ""
    marks = []
    for space in screen["workspaces"]:
        mark = str(space["number"]) if space["windows"] > 0 else "·"
        marks.append(f"[{mark}]" if space["shown"] else mark)
    return " ".join(marks)


def main():
    spaces = last = ""
    with subprocess.Popen(["luminus", "watch"], stdout=subprocess.PIPE, text=True) as watch:
        for line in watch.stdout:
            event = json.loads(line)
            if event["event"] == "screens":
                spaces = draw_spaces(event["screens"])
            now = f"{spaces}  {used_title()}"
            if now != last:
                print(now, flush=True)
                last = now


if __name__ == "__main__":
    try:
        main()
    except (KeyboardInterrupt, subprocess.CalledProcessError):
        pass  # Somebody has stopped it, or Luminus has ended.
