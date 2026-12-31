// What a person does with several screens: stage <plumora-wm>
#include <linux/input-event-codes.h>
#include <signal.h>
#include <unistd.h>

#include "program.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	WHITE = 0xffffffff,
	SHIFT = 1,
	SUPER = 64,
};

static bool is_seen(struct program *program, uint32_t color) {
	int box[4];
	struct shot shot = shot_screen(program);
	return shot_find(&shot, color, box);
}

static bool is_at(struct program *program, uint32_t color, int left, int top) {
	int box[4] = {0};
	struct shot shot = shot_screen(program);
	if (shot_find(&shot, color, box) && box[0] == left && box[1] == top) {
		return true;
	}
	fprintf(stderr, "it is at %d,%d\n", box[0], box[1]);
	return false;
}

static void super(struct program *program, uint32_t others, uint32_t key) {
	keys_press(program, SUPER | others, key, 0);
}

// All pictures are of the first screen.
static void go_and_take(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");
	super(program, 0, KEY_O);
	CHECK(green->active && !is_seen(program, GREEN) && is_seen(program, RED));
	// The pointer goes along with the keyboard, and back to where it was.
	hand_move(program, 230, 230);
	CHECK(program->pointed == red->surface);
	const int x = program->pointed_x, y = program->pointed_y;
	hand_press(program, true);
	hand_press(program, false);
	super(program, 0, KEY_GRAVE);
	CHECK(green->active && program->pointed == green->surface);
	super(program, 0, KEY_GRAVE);
	CHECK(red->active && program->pointed == red->surface && program->pointed_x == x && program->pointed_y == y);

	super(program, SHIFT, KEY_O);
	CHECK(is_seen(program, GREEN) && !is_seen(program, RED) && green->active);
	super(program, SHIFT, KEY_RIGHT);
	CHECK(!is_seen(program, GREEN) && green->active);
	super(program, SHIFT, KEY_LEFT);
	CHECK(is_seen(program, GREEN) && green->active);
	sheet_close(red);
	sheet_close(green);
}

static void stage(struct program *program) {
	hand_move(program, 100, 100);
	hand_press(program, true);
	hand_press(program, false);
	const uint32_t all = ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP | ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT |
		ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT;
	struct sheet *bar = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, all, 0, 40, 40, BLUE);
	struct sheet *ground = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BACKGROUND,
		all | ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM, 0, 0, -1, 0xff202020);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	xdg_toplevel_set_maximized(red->toplevel);
	program_settle(program);
	CHECK(red->height == 680 && is_at(program, RED, 0, 40));

	super(program, 0, KEY_P);
	CHECK(red->height == 720 && !is_seen(program, BLUE) && is_at(program, RED, 0, 0));
	xdg_toplevel_unset_maximized(red->toplevel);
	program_settle(program);
	CHECK(is_seen(program, 0xff202020));
	// Menus open on the screen that only its owner sees.
	struct sheet *menu = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, 0, 100, 100, 0, WHITE);
	CHECK(menu->width == 100 && !is_seen(program, WHITE));
	sheet_close(menu);

	// While the picture stands still, the programs go on.
	super(program, SHIFT, KEY_P);
	program_settle(program);
	CHECK(shot_waits(program));
	red->color = GREEN;
	sheet_paint(red);
	program_settle(program);
	CHECK(shot_waits(program));
	super(program, SHIFT, KEY_P);
	CHECK(is_seen(program, GREEN) && !is_seen(program, RED));

	super(program, 0, KEY_P);
	CHECK(is_at(program, BLUE, 0, 0));
	// The only screen is no stage, and one that was ends to be one.
	super(program, 0, KEY_P);
	super(program, SHIFT, KEY_P);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(is_at(program, BLUE, 0, 0));
	super(program, 0, KEY_P);
	CHECK(is_at(program, BLUE, 0, 0));
	super(program, SHIFT, KEY_P);
	super(program, 0, KEY_GRAVE);
	super(program, 0, KEY_O);
	super(program, SHIFT, KEY_O);
	CHECK(is_at(program, BLUE, 0, 0) && is_seen(program, GREEN));
	sheet_close(red);
	sheet_close(ground);
	sheet_close(bar);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	go_and_take(program);
	stage(program);
	program_end(program);
	return EXIT_SUCCESS;
}
