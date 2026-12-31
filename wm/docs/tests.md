# Tests

```sh
meson test -C build                       # all of them
meson test -C build 'tabs plain'          # one, without a graphics card
meson test -C build tabs --print-errorlogs
```

Each test starts a real Luminus without a screen, opens windows in it, moves a pointer that does not exist, and looks at
the picture that comes out.

- `tabs plain` tests `luminus-plain`. It works everywhere.
- `tabs` tests `luminus`, and is only there on a computer with a graphics card in `/dev/dri/renderD128`. The card of the
  module `vgem` is enough.
- `documents` compares these pages with the program.

## With the memory checkers

Before you send something, run all of them with the checkers for wrong memory as well. This builds Luminus twice in a
folder of its own, and leaves nothing behind:

```sh
sh tests/run.sh
```

It needs the libraries in the place where `package/libraries.sh` puts them.

## Write one

This is a whole test. It opens a window and fills the screen with it:

```c
// Filling the screen: fill <luminus>
#include <linux/input-event-codes.h>

#include "program.h"

enum {
	RED = 0xffff0000,
	SUPER = 64,
};

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	CHECK(red->active && !red->maximized);

	keys_press(program, SUPER, KEY_UP, 0);
	CHECK(red->maximized && red->width == 1280 && red->height == 720);
	const struct shot shot = shot_screen(program);
	CHECK(shot_dot(&shot, 5, 5) == RED);

	program_end(program);
	return EXIT_SUCCESS;
}
```

1. Save it as `tests/fill.c`.
2. Add `'fill'` to the list of tests in `meson.build`.
3. Run `meson test -C build 'fill plain'`.

[program.h](../tests/program.h) has everything that a test can do: windows, layers, keys, the pointer, and pictures of
the screen. Settings go into a file, which `program_start_with` takes.

## What makes a good test

- It fails without your change. Try that.
- It looks at what a person would see: the picture, the size, and which window has the keyboard.
- It waits for something and not for a time, wherever that is possible. `program_settle` waits until Luminus has done
  all that it was asked for.
- `CHECK` says which line was not so.
