// Alt+Tab, which chooses a window as long as Alt is held: choice <plumora-wm>
#include <linux/input-event-codes.h>

#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	SHIFT = 1,
	ALT = 8,
	SUPER = 64,
};

static void hold(struct program *program, uint32_t modifiers) {
	zwp_virtual_keyboard_v1_modifiers(program->keys, modifiers, 0, 0, 0);
	program_settle(program);
}

static void press(struct program *program, uint32_t key) {
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 0);
	program_settle(program);
}

static struct sheet *open_window(struct program *program, uint32_t color, const char *name) {
	struct sheet *sheet = window_open(program, 300, 200, color, name);
	xdg_toplevel_set_app_id(sheet->toplevel, name);
	program_settle(program);
	return sheet;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	// There is nothing to choose from.
	hold(program, ALT);
	press(program, KEY_TAB);
	press(program, KEY_GRAVE);
	hold(program, 0);

	struct sheet *one = open_window(program, 0xffff0000, "web"), *two = open_window(program, 0xff00ff00, "files");
	struct sheet *three = open_window(program, 0xff0000ff, "web"), *four = open_window(program, 0xffffffff, "notes");

	// Nothing happens until Alt is let go, and then it is the third one that was used before.
	hold(program, ALT);
	press(program, KEY_TAB);
	press(program, KEY_TAB);
	press(program, KEY_TAB);
	CHECK(four->active && program->typed == four->surface);
	hold(program, 0);
	CHECK(one->active && !four->active && program->typed == one->surface);

	// The order is now one, four, three, two. Back and forth, also with the arrows.
	hold(program, ALT | SHIFT);
	press(program, KEY_TAB);
	hold(program, ALT);
	press(program, KEY_LEFT);
	press(program, KEY_LEFT);
	press(program, KEY_DOWN);
	hold(program, 0);
	CHECK(three->active);

	// Escape leaves all as it was, and so does the pointer.
	const unsigned heard = program->keys_heard;
	hold(program, ALT);
	press(program, KEY_TAB);
	press(program, KEY_ESC);
	hold(program, 0);
	CHECK(three->active && program->keys_heard == heard);
	hold(program, ALT);
	press(program, KEY_TAB);
	hand_move(program, 5, 5);
	hand_press(program, true);
	hand_press(program, false);
	hold(program, 0);
	CHECK(three->active);

	// Enter uses it at once. After that the keys are for the window again.
	hold(program, ALT);
	press(program, KEY_TAB);
	press(program, KEY_ENTER);
	CHECK(one->active);
	press(program, KEY_A);
	CHECK(program->keys_heard == heard + 2);
	hold(program, 0);
	CHECK(one->active);

	// Only the windows of one program.
	hold(program, ALT);
	press(program, KEY_GRAVE);
	hold(program, 0);
	CHECK(three->active);
	hold(program, ALT);
	press(program, KEY_GRAVE);
	press(program, KEY_GRAVE);
	hold(program, 0);
	CHECK(three->active);

	// It closes the one that is chosen, and goes on with the next one: three, one, four, two.
	hold(program, ALT);
	press(program, KEY_TAB);
	press(program, KEY_DELETE);
	CHECK(one->closed && !three->closed);
	sheet_close(one);
	hold(program, 0);
	CHECK(four->active);

	// A window and its dialog are one, and the dialog has the keyboard again.
	struct sheet *dialog = window_open(program, 100, 100, 0xffff00ff, "Dialog");
	xdg_toplevel_set_parent(dialog->toplevel, four->toplevel);
	wl_surface_commit(dialog->surface);
	program_settle(program);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(three->active);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(dialog->active);

	// In Thai the key lies at the same place.
	keys_press(program, ALT, KEY_TAB, 1);
	program_settle(program);
	CHECK(three->active && !two->active);
	program_end(program);
	return EXIT_SUCCESS;
}
