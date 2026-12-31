# Draw the titles yourself

```sh
wayland-scanner client-header protocol/luminus-shell-v1.xml luminus-shell-v1-client.h
wayland-scanner private-code protocol/luminus-shell-v1.xml luminus-shell-v1.c
cc -o titles examples/titles.c luminus-shell-v1.c -I. $(pkg-config --cflags --libs wayland-client)
python3 examples/desktop.py luminus ./titles
```

Now each window has a title with three round buttons, drawn by [titles.c](../examples/titles.c). It has less than 200
lines, and all of them are about this. Take it and draw what you like.

## Who does what

Your program draws pictures and says where the buttons are. Luminus puts the pictures on the windows, moves them, and
does what the buttons say. So a title never lags behind its window, and if your program crashes, the last picture stays
and its buttons still work. Start the program again, and it goes on from there.

Only one program at a time can draw the titles, and Luminus has to [trust](protocol.md#how-a-program-is-trusted) it.

## Step by step

1. Bind `luminus_frames_v1` and say with `set_style` how high titles are, from 1 to 200 points, and which colors the
   ground and the line around windows have. Before that no window has a title.
2. A `frame` event comes for each window that needs one.
3. The new `luminus_frame_v1` tells what the window is like: `title`, `program`, `state`, `width`, `scale`, `tabs` and
   `pointer`. Keep what you need.
4. After `done`, draw. Say with `set_button` where the buttons are, and with `set_tab` where the tabs are. Then `show`
   the picture.
5. After `gone`, destroy the object.

## The picture

It has three pieces beside each other:

```text
| left | name                      |               ground              | right |
  stays at the left end            loses its end when there is no room  stays at the right end
```

- `show` takes the widths of the three pieces in points. Any of them can be 0, but not all.
- The buffer is as high as the title. Draw it with `scale` divided by 120 dots for each point, so that it is sharp.
- Behind the picture lies the ground. It is there at once, whatever size the window takes. Leave the picture clear where
  you have nothing to draw, so that the round corners of the window are seen.
- Do not draw again when only `width` changes, unless your name has another place then. Luminus moves the pieces.
- You may destroy the buffer after `show`, but nobody may write into it any more.

## Buttons and tabs

- The places are in points from the left end of the picture. A button is as high as the title, so that it is easy to
  hit.
- `set_button` and `set_tab` are for the next picture. What you do not name is not in it.
- `pointer` says which button or tab is below the pointer, and whether it is held down. Draw it in another color.
- A window that shares its place gets `tabs` and then a `tab` event for each. The tabs have to be in the piece with the
  name.
- Beside the buttons and tabs people hold the window to move it, so leave some room.

## If you do not want this

Without such a program Luminus draws plain titles itself. Their size and colors are in the
[settings](settings.md#windows-and-titles).
