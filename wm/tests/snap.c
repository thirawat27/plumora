// Halves and quarters of the screen, with the keys and with the pointer: snap <plumora-wm>
#include <linux/input-event-codes.h>
#include <signal.h>

#include "program.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	WHITE = 0xffffffff,
	SUPER = 64,
	CTRL = 4,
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
}

static void with_keys(struct program *program, struct sheet *red) {
	super(program, KEY_LEFT);
	CHECK(is(program, RED, 8, 8, 628, 704) && !red->maximized);
	super(program, KEY_LEFT);
	CHECK(is(program, RED, 8, 8, 628, 704));
	super(program, KEY_UP);
	CHECK(is(program, RED, 8, 8, 628, 348));
	super(program, KEY_RIGHT);
	CHECK(is(program, RED, 644, 8, 628, 348));
	super(program, KEY_DOWN);
	CHECK(is(program, RED, 644, 8, 628, 704));
	super(program, KEY_DOWN);
	CHECK(is(program, RED, 644, 364, 628, 348));
	super(program, KEY_UP);
	super(program, KEY_UP);
	CHECK(is(program, RED, 644, 8, 628, 348));
	// All of the screen, and it knows its quarter again afterwards.
	super(program, KEY_UP);
	CHECK(red->maximized && is(program, RED, 0, 0, 1280, 720));
	super(program, KEY_DOWN);
	CHECK(!red->maximized && is(program, RED, 644, 8, 628, 348));
	super(program, KEY_DOWN);
	super(program, KEY_DOWN);
	super(program, KEY_DOWN);
	CHECK(!red->active && is_away(program, RED));
	keys_alt(program, KEY_TAB);
	CHECK(red->active && is(program, RED, 644, 364, 628, 348));
	// None of these keys was for the program.
	CHECK(program->keys_heard == 0);
	super(program, KEY_Q);
	CHECK(program->keys_heard == 2);
	// It fills the screen without a border, and comes back to its quarter.
	xdg_toplevel_set_fullscreen(red->toplevel, NULL);
	program_settle(program);
	CHECK(is(program, RED, 0, 0, 1280, 720));
	super(program, KEY_LEFT);
	CHECK(is(program, RED, 0, 0, 1280, 720));
	xdg_toplevel_unset_fullscreen(red->toplevel);
	program_settle(program);
	CHECK(is(program, RED, 644, 364, 628, 348));
}

static void drag(struct program *program, struct sheet *sheet, int x, int y, int to_x, int to_y) {
	hand_move(program, x, y);
	hand_press(program, true);
	xdg_toplevel_move(sheet->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, to_x, to_y);
	hand_move(program, to_x, to_y);
}

static void with_pointer(struct program *program, struct sheet *red) {
	// Taken off it has its own size, with the pointer at the same part of it.
	drag(program, red, 644 + 314, 400, 640, 300);
	hand_press(program, false);
	CHECK(is(program, RED, 440, 264, 400, 300));
	drag(program, red, 640, 300, 0, 300);
	hand_press(program, false);
	CHECK(is(program, RED, 8, 8, 628, 704));
	drag(program, red, 300, 300, 1279, 719);
	hand_press(program, false);
	CHECK(is(program, RED, 644, 364, 628, 348));
	drag(program, red, 900, 400, 640, 0);
	hand_press(program, false);
	CHECK(red->maximized && is(program, RED, 0, 0, 1280, 720));
	// Away from the edge again it is only moved.
	drag(program, red, 640, 300, 1279, 300);
	hand_move(program, 640, 300);
	hand_press(program, false);
	CHECK(!red->maximized && is(program, RED, 440, 175, 400, 300));
	// The middle of the lower edge means nothing.
	drag(program, red, 640, 300, 640, 719);
	hand_press(program, false);
	CHECK(is(program, RED, 440, 594, 400, 126));
	drag(program, red, 640, 600, 640, 306);
	hand_press(program, false);
	CHECK(is(program, RED, 440, 300, 400, 300));
}

// On the right is another screen, which only a part of the window comes from.
static void on_two_screens(struct program *program, struct sheet *red) {
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	super(program, KEY_RIGHT);
	CHECK(is(program, RED, 644, 8, 628, 704));
	super(program, KEY_RIGHT);
	CHECK(is_away(program, RED));
	super(program, KEY_RIGHT);
	super(program, KEY_LEFT);
	super(program, KEY_LEFT);
	CHECK(is(program, RED, 644, 8, 628, 704));
	// When its screen goes, it keeps its half on the other one.
	super(program, KEY_RIGHT);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	program_settle(program);
	CHECK(is(program, RED, 8, 8, 628, 704));
}

// A window that closes while it is dragged leaves nothing behind on the screen.
static void gone_meanwhile(struct program *program, struct sheet *red) {
	hand_move(program, 640, 700);
	struct shot before = shot_screen(program);
	const uint32_t ground = shot_dot(&before, 300, 400);
	struct sheet *green = window_open(program, 300, 200, GREEN, "Green");
	drag(program, green, 640, 360, 0, 300);
	struct shot meanwhile = shot_screen(program);
	CHECK(shot_dot(&meanwhile, 300, 400) != ground);
	sheet_close(green);
	program_settle(program);
	struct shot after = shot_screen(program);
	CHECK(shot_dot(&after, 300, 400) == ground);
	hand_press(program, false);
	CHECK(red->active);
}

static void desktop(struct program *program, struct sheet *red) {
	struct sheet *green = window_open(program, 300, 200, GREEN, "Green");
	super(program, KEY_D);
	CHECK(is_away(program, RED) && is_away(program, GREEN) && program->typed == NULL);
	// The same with the Thai layout, where this key is another letter.
	keys_press(program, SUPER, KEY_D, 1);
	CHECK(!is_away(program, RED) && is(program, GREEN, 490, 260, 300, 200));
	CHECK(green->active && !red->active && program->typed == green->surface);
	// A window that comes meanwhile goes away with the others.
	super(program, KEY_D);
	struct sheet *white = window_open(program, 300, 200, WHITE, "White");
	CHECK(is_away(program, RED) && !is_away(program, WHITE));
	super(program, KEY_D);
	CHECK(is_away(program, WHITE));
	super(program, KEY_D);
	CHECK(!is_away(program, RED) && !is_away(program, WHITE) && white->active);
	sheet_close(white);
	sheet_close(green);
}

static void on_top(struct program *program, struct sheet *red) {
	// Both are in the middle, one of them larger.
	struct sheet *green = window_open(program, 300, 200, GREEN, "Green");
	keys_press(program, CTRL | SUPER, KEY_T, 0);
	struct sheet *white = window_open(program, 600, 400, WHITE, "White");
	CHECK(white->active && is(program, GREEN, 490, 260, 300, 200));
	keys_alt(program, KEY_TAB);
	keys_press(program, CTRL | SUPER, KEY_T, 0);
	keys_alt(program, KEY_TAB);
	CHECK(white->active && is_away(program, GREEN));
	sheet_close(white);
	sheet_close(green);
	CHECK(red->active);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	with_keys(program, red);
	with_pointer(program, red);
	gone_meanwhile(program, red);
	on_two_screens(program, red);
	desktop(program, red);
	on_top(program, red);
	program_end(program);
	return EXIT_SUCCESS;
}
