// Windows that arrange themselves, in all ways, with the keys and with the pointer: tile <plumora-wm>
#include <linux/input-event-codes.h>
#include <signal.h>

#include "program.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	WHITE = 0xffffffff,
	SHIFT = 1,
	CTRL = 4,
	ALT = 8,
	SUPER = 64,
};

static bool is(struct program *program, uint32_t color, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int box[4] = {0, 0, -1, -1};
	shot_find(&shot, color, box);
	if (box[0] == left && box[1] == top && box[2] - box[0] + 1 == width && box[3] - box[1] + 1 == height) {
		return true;
	}
	fprintf(stderr, "it is %dx%d at %d,%d\n", box[2] - box[0] + 1, box[3] - box[1] + 1, box[0], box[1]);
	return false;
}

static bool is_away(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	return !shot_find(&shot, color, box);
}

static void super(struct program *program, uint32_t key) {
	keys_press(program, SUPER, key, 0);
	program_settle(program);
}

static void super_alt(struct program *program, uint32_t key) {
	keys_press(program, SUPER | ALT, key, 0);
	program_settle(program);
}

static struct sheet *open_window(struct program *program, uint32_t color, const char *title) {
	struct sheet *sheet = window_open(program, 400, 300, color, title);
	program_settle(program);
	return sheet;
}

static void drag(struct program *program, struct sheet *sheet, uint32_t edges, int x, int y, int to_x, int to_y) {
	hand_move(program, x, y);
	hand_press(program, true);
	if (edges == 0) {
		xdg_toplevel_move(sheet->toplevel, program->seat, program->serial);
	} else {
		xdg_toplevel_resize(sheet->toplevel, program->seat, program->serial, edges);
	}
	program_settle(program);
	hand_move(program, to_x, to_y);
	program_settle(program);
	hand_press(program, false);
	program_settle(program);
}

// Each one takes half of what is left.
static void halves(struct program *program, struct sheet *red, struct sheet *green) {
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
	struct sheet *blue = open_window(program, BLUE, "Blue");
	CHECK(is(program, GREEN, 644, 8, 628, 348) && is(program, BLUE, 644, 364, 628, 348));
	// To its neighbor with the keyboard, and in its place.
	super_alt(program, KEY_UP);
	CHECK(green->active);
	super_alt(program, KEY_LEFT);
	CHECK(red->active);
	super(program, KEY_RIGHT);
	CHECK(red->active && is(program, RED, 644, 8, 628, 348) && is(program, GREEN, 8, 8, 628, 704));
	super(program, KEY_LEFT);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 348));

	// Dropped on another one it changes places with it, and elsewhere it goes back.
	drag(program, blue, 0, 900, 500, 300, 300);
	CHECK(is(program, BLUE, 8, 8, 628, 704) && is(program, RED, 644, 364, 628, 348));
	drag(program, blue, 0, 300, 300, 310, 0);
	CHECK(!blue->maximized && is(program, BLUE, 8, 8, 628, 704));
	drag(program, red, 0, 900, 500, 300, 300);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, BLUE, 644, 364, 628, 348));

	// The border next to the first one can be moved from both sides, and no other one.
	drag(program, red, XDG_TOPLEVEL_RESIZE_EDGE_RIGHT, 630, 300, 730, 300);
	CHECK(is(program, RED, 8, 8, 728, 704) && is(program, GREEN, 744, 8, 528, 348) && is(program, BLUE, 744, 364, 528, 348));
	drag(program, green, XDG_TOPLEVEL_RESIZE_EDGE_LEFT, 750, 100, 650, 100);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 348));
	drag(program, green, XDG_TOPLEVEL_RESIZE_EDGE_BOTTOM, 800, 350, 800, 250);
	CHECK(is(program, GREEN, 644, 8, 628, 348));

	// Those that fill the screen come back to their places, and those that are put away leave them to others.
	xdg_toplevel_set_maximized(green->toplevel);
	program_settle(program);
	CHECK(green->maximized && is(program, GREEN, 0, 0, 1280, 720));
	super(program, KEY_DOWN);
	CHECK(!green->maximized && is(program, GREEN, 644, 8, 628, 348));
	xdg_toplevel_set_minimized(green->toplevel);
	program_settle(program);
	CHECK(is_away(program, GREEN) && is(program, BLUE, 644, 8, 628, 704));
	sheet_close(blue);
	program_settle(program);
	CHECK(is(program, RED, 8, 8, 1264, 704));
	super(program, KEY_D);
	CHECK(is_away(program, RED));
	super(program, KEY_D);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(green->active && is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
}

// Some have a place of their own.
static void loose(struct program *program, struct sheet *red, struct sheet *green) {
	super(program, KEY_F);
	CHECK(is(program, GREEN, 472, 242, 400, 300));
	super_alt(program, KEY_LEFT);
	CHECK(red->active && is(program, RED, 8, 8, 1264, 704));
	keys_alt(program, KEY_TAB);
	super(program, KEY_F);
	CHECK(green->active && is(program, GREEN, 644, 8, 628, 704));

	struct sheet *dialog = window_open(program, 200, 100, WHITE, "Dialog");
	xdg_toplevel_set_parent(dialog->toplevel, green->toplevel);
	wl_surface_commit(dialog->surface);
	program_settle(program);
	program_settle(program);
	struct shot shot = shot_screen(program);
	int at[4];
	CHECK(shot_find(&shot, WHITE, at) && at[2] - at[0] == 199 && at[3] - at[1] == 99);
	CHECK(is(program, RED, 8, 8, 628, 704));
	// It goes where its window goes, here partly over the edge of the screen.
	super_alt(program, KEY_LEFT);
	super(program, KEY_RIGHT);
	CHECK(is(program, WHITE, 0, at[1], at[0] - 636 + 200, 100) && is(program, RED, 644, 8, 628, 704));
	super(program, KEY_LEFT);
	keys_alt(program, KEY_TAB);
	CHECK(is(program, WHITE, at[0], at[1], 200, 100));
	sheet_close(dialog);
	// One that has only one size.
	struct sheet *fixed = window_open(program, 200, 100, WHITE, "Fixed");
	xdg_toplevel_set_min_size(fixed->toplevel, 200, 100);
	xdg_toplevel_set_max_size(fixed->toplevel, 200, 100);
	sheet_paint(fixed);
	keys_press(program, CTRL | SUPER, KEY_T, 0);
	keys_press(program, CTRL | SUPER, KEY_T, 0);
	program_settle(program);
	CHECK(is(program, WHITE, 540, 310, 200, 100) && is(program, RED, 8, 8, 628, 704));
	sheet_close(fixed);
	program_settle(program);
	CHECK(green->active);
}

// A large one, and all others beside it.
static void main_and_side(struct program *program) {
	struct sheet *blue = open_window(program, BLUE, "Blue"), *white = open_window(program, WHITE, "White");
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 229));
	CHECK(is(program, BLUE, 644, 245, 628, 229) && is(program, WHITE, 644, 482, 628, 230));
	sheet_close(white);
	sheet_close(blue);
	program_settle(program);
}

// Columns in a row that may be longer than the screen.
static void row(struct program *program, struct sheet *red, struct sheet *green) {
	CHECK(green->active && is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
	struct sheet *blue = open_window(program, BLUE, "Blue");
	CHECK(is_away(program, RED) && is(program, GREEN, 8, 8, 628, 704) && is(program, BLUE, 644, 8, 628, 704));
	// The screen moves along, and no more than it has to.
	super_alt(program, KEY_LEFT);
	CHECK(green->active && is(program, GREEN, 8, 8, 628, 704));
	super_alt(program, KEY_LEFT);
	CHECK(red->active && is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
	// A new one opens next to it and leaves all others as wide as they are.
	struct sheet *white = open_window(program, WHITE, "White");
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, WHITE, 644, 8, 628, 704) && is_away(program, GREEN));
	sheet_close(white);
	program_settle(program);
	CHECK(red->active && is(program, GREEN, 644, 8, 628, 704));

	// In steps, one after another.
	super(program, KEY_W);
	CHECK(is(program, RED, 8, 8, 840, 704) && is(program, GREEN, 856, 8, 424, 704));
	super(program, KEY_W);
	CHECK(is(program, RED, 8, 8, 1264, 704) && is_away(program, GREEN));
	super(program, KEY_W);
	CHECK(is(program, RED, 8, 8, 416, 704) && is(program, GREEN, 432, 8, 628, 704));
	drag(program, red, XDG_TOPLEVEL_RESIZE_EDGE_RIGHT, 420, 300, 632, 300);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));

	// Two in one column, and apart again.
	super_alt(program, KEY_RIGHT);
	super(program, KEY_J);
	CHECK(green->active && is(program, RED, 8, 8, 628, 348) && is(program, GREEN, 8, 364, 628, 348));
	CHECK(is(program, BLUE, 644, 8, 628, 704));
	super(program, KEY_UP);
	CHECK(is(program, GREEN, 8, 8, 628, 348) && is(program, RED, 8, 364, 628, 348));
	super(program, KEY_DOWN);
	super(program, KEY_J);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704) && is_away(program, BLUE));
	super(program, KEY_RIGHT);
	CHECK(green->active && is(program, GREEN, 644, 8, 628, 704) && is(program, BLUE, 8, 8, 628, 704));
	sheet_close(blue);
	program_settle(program);
	// The end of the row goes no further than the edge of the screen.
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
}

static void one(struct program *program, struct sheet *red, struct sheet *green) {
	CHECK(green->active && is(program, GREEN, 8, 8, 1264, 704) && is_away(program, RED));
	super_alt(program, KEY_LEFT);
	CHECK(red->active && is(program, RED, 8, 8, 1264, 704) && is_away(program, GREEN));
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(green->active && is(program, GREEN, 8, 8, 1264, 704));
	struct sheet *blue = open_window(program, BLUE, "Blue");
	CHECK(is(program, BLUE, 8, 8, 1264, 704));
	sheet_close(blue);
	program_settle(program);
	CHECK(green->active && is(program, GREEN, 8, 8, 1264, 704));
}

// Another workspace has a way of its own, and so has another screen.
static void apart(struct program *program, struct sheet *red, struct sheet *green) {
	super(program, KEY_T);
	CHECK(is(program, GREEN, 8, 8, 628, 704) || is(program, GREEN, 644, 8, 628, 704));
	keys_press(program, SUPER | SHIFT, KEY_2, 0);
	program_settle(program);
	CHECK(green->active && is(program, GREEN, 472, 242, 400, 300));
	super(program, KEY_1);
	CHECK(red->active && is(program, RED, 8, 8, 1264, 704));
	super(program, KEY_2);
	keys_press(program, SUPER | SHIFT, KEY_1, 0);
	program_settle(program);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));

	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	super(program, KEY_O);
	CHECK(is_away(program, GREEN) && is(program, RED, 8, 8, 1264, 704));
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	program_settle(program);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct sheet *red = open_window(program, RED, "Red"), *green = open_window(program, GREEN, "Green");
	CHECK(is(program, GREEN, 472, 242, 400, 300));
	super(program, KEY_T);
	halves(program, red, green);
	loose(program, red, green);
	super(program, KEY_T);
	main_and_side(program);
	super(program, KEY_T);
	row(program, red, green);
	super(program, KEY_T);
	one(program, red, green);
	// Everything is where it was before.
	super(program, KEY_T);
	CHECK(is(program, GREEN, 472, 242, 400, 300));
	super(program, KEY_T);
	super(program, KEY_T);
	super(program, KEY_T);
	super(program, KEY_T);
	super(program, KEY_T);
	apart(program, red, green);
	program_end(program);
	return EXIT_SUCCESS;
}
