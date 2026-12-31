// Windows that share one place, with the keys and without anybody who draws titles: tabs <plumora-wm>
#include <linux/input-event-codes.h>
#include <signal.h>
#include <time.h>

#include "program.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	WHITE = 0xffffffff,
	SHIFT = 1,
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

// The right half. With tabs the window on the left has a title of ours, whose shadow lies on this one where there are
// effects.
static bool is_beside_tabs(struct program *program, uint32_t color) {
	const int shadow = 32;
	struct shot shot = shot_screen(program);
	int box[4] = {0, 0, -1, -1};
	shot_find(&shot, color, box);
	return box[0] >= 644 && box[0] <= 644 + shadow && box[1] == 8 && box[2] == 1271 && box[3] == 711;
}

static bool is_away(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	return !shot_find(&shot, color, box);
}

static void press(struct program *program, uint32_t others, uint32_t key) {
	keys_press(program, others, key, 0);
	program_settle(program);
	program_settle(program);
}

static void rest(struct program *program, int milliseconds) {
	const struct timespec time = {.tv_nsec = milliseconds * 1000000L};
	nanosleep(&time, NULL);
	program_settle(program);
}

static void move(struct program *program, struct sheet *sheet, int x, int y, int to_x, int to_y, int rests) {
	hand_move(program, x, y);
	hand_press(program, true);
	xdg_toplevel_move(sheet->toplevel, program->seat, program->serial);
	program_settle(program);
	// The first move takes it off, and the second one along.
	hand_move(program, to_x, to_y);
	hand_move(program, to_x, to_y);
	rest(program, rests);
	hand_press(program, false);
	program_settle(program);
	program_settle(program);
}

// They do together what one of them does.
static void share(struct program *program, struct sheet *red, struct sheet *green) {
	CHECK(green->active && !is_away(program, RED));
	press(program, SUPER, KEY_G);
	CHECK(green->active && is(program, GREEN, 440, 210, 400, 300) && is_away(program, RED));
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(red->active && !green->active && is(program, RED, 440, 210, 400, 300) && is_away(program, GREEN));
	CHECK(program->typed == red->surface);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(green->active && is(program, GREEN, 440, 210, 400, 300) && is_away(program, RED));

	press(program, SUPER, KEY_LEFT);
	CHECK(is(program, GREEN, 8, 8, 628, 704));
	press(program, SUPER, KEY_PAGEUP);
	CHECK(red->width == 628 && is(program, RED, 8, 8, 628, 704) && is_away(program, GREEN));
	xdg_toplevel_set_maximized(red->toplevel);
	program_settle(program);
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(green->maximized && is(program, GREEN, 0, 0, 1280, 720));
	xdg_toplevel_unset_maximized(green->toplevel);
	program_settle(program);
	CHECK(is(program, GREEN, 8, 8, 628, 704));
	move(program, green, 300, 300, 640, 300, 0);
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(is(program, RED, 454, 8, 400, 300) && is_away(program, GREEN));

	// Only the one in front fills the screen as a film does.
	xdg_toplevel_set_fullscreen(red->toplevel, NULL);
	program_settle(program);
	CHECK(is(program, RED, 0, 0, 1280, 720));
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(green->active && !green->fullscreen && is_away(program, RED) && green->width == 400);
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(is(program, RED, 0, 0, 1280, 720));
	xdg_toplevel_unset_fullscreen(red->toplevel);
	program_settle(program);

	// Away and back again, and to another workspace and another screen.
	xdg_toplevel_set_minimized(red->toplevel);
	program_settle(program);
	CHECK(is_away(program, RED) && is_away(program, GREEN) && !red->active && !green->active);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(is_away(program, RED) != is_away(program, GREEN));
	press(program, SUPER, KEY_D);
	CHECK(is_away(program, RED) && is_away(program, GREEN));
	press(program, SUPER, KEY_D);
	CHECK(is_away(program, RED) != is_away(program, GREEN));
	press(program, SUPER | SHIFT, KEY_2);
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(is_away(program, RED) != is_away(program, GREEN));
	press(program, SUPER, KEY_1);
	CHECK(is_away(program, RED) && is_away(program, GREEN));
	press(program, SUPER, KEY_2);
	press(program, SUPER | SHIFT, KEY_1);
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	press(program, SUPER, KEY_O);
	CHECK(is_away(program, RED) && is_away(program, GREEN));
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	program_settle(program);
	CHECK(is_away(program, RED) != is_away(program, GREEN));
	if (!green->active) {
		press(program, SUPER, KEY_PAGEDOWN);
	}
	CHECK(green->active && is_away(program, RED));
	press(program, SUPER, KEY_G);
	CHECK(green->active && !is_away(program, RED) && !is_away(program, GREEN));
}

// Among windows that arrange themselves they need the room of one.
static void arranged(struct program *program, struct sheet *red, struct sheet *green) {
	press(program, SUPER, KEY_T);
	CHECK(is(program, RED, 8, 8, 628, 704) && is(program, GREEN, 644, 8, 628, 704));
	struct sheet *blue = window_open(program, 400, 300, BLUE, "Blue");
	program_settle(program);
	CHECK(is(program, GREEN, 644, 8, 628, 348) && is(program, BLUE, 644, 364, 628, 348));
	press(program, SUPER, KEY_G);
	CHECK(blue->active && is_away(program, GREEN) && is(program, BLUE, 644, 8, 628, 704));
	press(program, SUPER, KEY_LEFT);
	CHECK(is(program, BLUE, 8, 8, 628, 704) && is_beside_tabs(program, RED));
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(green->active && is(program, GREEN, 8, 8, 628, 704) && is_away(program, BLUE));
	// The other one is there at once when one goes, and has the keyboard.
	sheet_close(green);
	program_settle(program);
	program_settle(program);
	CHECK(blue->active && is(program, BLUE, 8, 8, 628, 704) && is(program, RED, 644, 8, 628, 704));
	press(program, SUPER, KEY_G);
	CHECK(blue->active && is_away(program, RED) && is(program, BLUE, 8, 8, 1264, 704));
	press(program, SUPER, KEY_G);
	CHECK(!is_away(program, RED) && !is_away(program, BLUE));
	sheet_close(blue);
	program_settle(program);
	for (int way = 0; way < 4; way++) {
		press(program, SUPER, KEY_T);
	}
}

// Only a window that rests on the upper edge of another one joins it.
static void with_pointer(struct program *program, struct sheet *red) {
	struct sheet *white = window_open(program, 300, 200, WHITE, "White");
	program_settle(program);
	press(program, SUPER, KEY_RIGHT);
	CHECK(is(program, WHITE, 644, 8, 628, 704));
	keys_alt(program, KEY_TAB);
	program_settle(program);
	press(program, SUPER, KEY_LEFT);
	CHECK(red->active && is(program, RED, 8, 8, 628, 704));
	move(program, red, 300, 300, 900, 20, 0);
	CHECK(!is_away(program, WHITE));
	press(program, SUPER, KEY_LEFT);
	move(program, red, 300, 300, 900, 200, 600);
	CHECK(!is_away(program, WHITE));
	press(program, SUPER, KEY_LEFT);
	// It has to rest there, and not on the title that it came along.
	struct sheet *green = window_open(program, 300, 200, GREEN, "Green");
	program_settle(program);
	press(program, SUPER, KEY_LEFT);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(red->active);
	hand_move(program, 300, 300);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 200, 100);
	hand_move(program, 100, 20);
	rest(program, 600);
	hand_move(program, 900, 20);
	program_settle(program);
	hand_press(program, false);
	program_settle(program);
	press(program, SUPER, KEY_LEFT);
	CHECK(red->active && !is_away(program, WHITE) && is(program, RED, 8, 8, 628, 704));
	sheet_close(green);
	program_settle(program);
	move(program, red, 300, 300, 900, 20, 600);
	CHECK(red->active && is_away(program, WHITE) && is(program, RED, 644, 8, 628, 704));
	press(program, SUPER, KEY_PAGEDOWN);
	CHECK(white->active && is(program, WHITE, 644, 8, 628, 704));
	// A dialog cannot, and neither can a window that has only one size.
	struct sheet *dialog = window_open(program, 200, 100, BLUE, "Dialog");
	xdg_toplevel_set_parent(dialog->toplevel, white->toplevel);
	wl_surface_commit(dialog->surface);
	program_settle(program);
	press(program, SUPER, KEY_G);
	CHECK(is(program, BLUE, 540, 310, 200, 100) && !is_away(program, WHITE));
	// It belongs to its window, and is not seen without it.
	keys_alt(program, KEY_TAB);
	program_settle(program);
	sheet_close(dialog);
	sheet_close(white);
	program_settle(program);
	program_settle(program);
	CHECK(red->active && is(program, RED, 644, 8, 628, 704));
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct sheet *red = window_open(program, 400, 300, RED, "Red"), *green = window_open(program, 400, 300, GREEN, "Green");
	program_settle(program);
	share(program, red, green);
	arranged(program, red, green);
	with_pointer(program, red);
	program_end(program);
	return EXIT_SUCCESS;
}
