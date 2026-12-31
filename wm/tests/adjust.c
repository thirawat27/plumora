// Moving and resizing a window with the keys: adjust <plumora-wm>
#define _DEFAULT_SOURCE // for usleep
#include <linux/input-event-codes.h>
#include <unistd.h>

#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	SHIFT = 1,
	SUPER = 64,
};

static bool lies(struct program *program, uint32_t color, int x, int y, int width, int height) {
	int box[4] = {0};
	for (int left = 3; left > 0; left--) {
		program_settle(program);
	}
	struct shot shot = shot_screen(program);
	const bool found = shot_find(&shot, color, box);
	const bool right = found && box[0] == x && box[1] == y && box[2] - box[0] + 1 == width &&
		box[3] - box[1] + 1 == height;
	if (!right) {
		fprintf(stderr, "it is %d %d %d %d\n", box[0], box[1], box[2], box[3]);
	}
	return right;
}

static void press(struct program *program, uint32_t others, uint32_t key) {
	keys_press(program, others, key, 0);
	program_settle(program);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	keys_alt(program, KEY_F7); // Nothing is there.
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	CHECK(lies(program, RED, 440, 210, 400, 300));

	// The arrows move it, and the program does not hear of them.
	const unsigned heard = program->keys_heard;
	keys_alt(program, KEY_F7);
	press(program, 0, KEY_RIGHT);
	press(program, 0, KEY_RIGHT);
	press(program, 0, KEY_UP);
	press(program, SHIFT, KEY_LEFT);
	press(program, 0, KEY_A);
	CHECK(lies(program, RED, 471, 194, 400, 300) && program->keys_heard == heard);
	press(program, 0, KEY_ENTER);
	press(program, 0, KEY_LEFT);
	CHECK(program->keys_heard == heard + 2 && lies(program, RED, 471, 194, 400, 300));

	// And their size, of which Escape makes what it was.
	keys_alt(program, KEY_F8);
	press(program, 0, KEY_RIGHT);
	press(program, 0, KEY_DOWN);
	press(program, 0, KEY_DOWN);
	CHECK(lies(program, RED, 471, 194, 416, 332));
	press(program, 0, KEY_ESC);
	CHECK(lies(program, RED, 471, 194, 400, 300));
	keys_alt(program, KEY_F8);
	press(program, 0, KEY_LEFT);
	press(program, 0, KEY_ENTER);
	CHECK(lies(program, RED, 471, 194, 384, 300));

	// It cannot leave the screen, however long the arrow is held.
	keys_alt(program, KEY_F7);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_UP, 1);
	program_settle(program);
	CHECK(lies(program, RED, 471, 178, 384, 300));
	for (int tenths = 25; tenths > 0; tenths--) {
		usleep(100000);
		program_settle(program);
	}
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_UP, 0);
	CHECK(lies(program, RED, 471, 0, 384, 300));
	usleep(200000);
	press(program, 0, KEY_DOWN);
	CHECK(lies(program, RED, 471, 16, 384, 300));
	press(program, 0, KEY_ESC);
	CHECK(lies(program, RED, 471, 194, 384, 300));

	// One that fills something is taken off, and Escape puts it back.
	press(program, SUPER, KEY_UP);
	CHECK(red->maximized && lies(program, RED, 0, 0, 1280, 720));
	keys_alt(program, KEY_F7);
	CHECK(!red->maximized && lies(program, RED, 471, 194, 384, 300));
	press(program, 0, KEY_ESC);
	CHECK(red->maximized && lies(program, RED, 0, 0, 1280, 720));
	press(program, SUPER, KEY_DOWN);
	CHECK(lies(program, RED, 471, 194, 384, 300));

	// Another window that comes ends it, and so do other shortcuts and the pointer.
	keys_alt(program, KEY_F7);
	struct sheet *green = window_open(program, 100, 100, GREEN, "Green");
	press(program, 0, KEY_RIGHT);
	CHECK(green->active && lies(program, GREEN, 590, 310, 100, 100));
	keys_alt(program, KEY_F7);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(red->active);
	press(program, 0, KEY_RIGHT);
	CHECK(lies(program, RED, 471, 194, 384, 300));
	keys_alt(program, KEY_F7);
	hand_move(program, 5, 5);
	hand_press(program, true);
	hand_press(program, false);
	press(program, 0, KEY_RIGHT);
	CHECK(lies(program, RED, 471, 194, 384, 300));

	// It goes while it is moved.
	keys_alt(program, KEY_F8);
	sheet_close(red);
	program_settle(program);
	press(program, 0, KEY_RIGHT);
	CHECK(green->active && lies(program, GREEN, 590, 310, 100, 100));
	program_end(program);
	return EXIT_SUCCESS;
}
