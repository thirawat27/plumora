// Screens that are plugged in and pulled out: screens <plumora-wm>
#include <signal.h>
#include "program.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "xdg-shell-client.h"

#define RED 0xffff0000
#define WHITE 0xffffffff

static bool is_seen(struct program *program, uint32_t color) {
	int box[4];
	struct shot shot = shot_screen(program);
	return shot_find(&shot, color, box);
}

static void plug_in(struct program *program) {
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
}

static void pull_out(struct program *program) {
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
}

// Until now it is the only window, and it lies in the middle of the first screen.
static void to_second_screen(struct program *program, struct sheet *red) {
	// Both screens together are as wide as the hand reaches.
	hand_move(program, 640 / 2, 300);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, (1280 + 640) / 2, 300);
	hand_press(program, false);
	CHECK(!is_seen(program, RED));
}

// What was on a screen that goes comes to the one that stays, and layers go with their screen.
static void one_of_two(struct program *program) {
	struct sheet *bar = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP |
		ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT | ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT, 0, 40, 40, 0xff00ff00);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	plug_in(program);
	to_second_screen(program, red);
	// It opens where the window is that is used.
	struct sheet *menu = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, 0, 100, 100, 0, WHITE);
	CHECK(!is_seen(program, WHITE));

	pull_out(program);
	CHECK(menu->closed && !bar->closed);
	int box[4];
	struct shot shot = shot_screen(program);
	// It keeps its place, which was 230 below the upper edge there and is that far below the bar here.
	CHECK(shot_find(&shot, RED, box) && box[0] == 440 && box[1] == 40 + 230 && box[2] - box[0] == 399 && box[3] - box[1] == 299);
	sheet_close(menu);

	// The same for one that fills its screen.
	plug_in(program);
	hand_move(program, 640 / 2, 100);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, (1280 + 640) / 2, 300);
	hand_press(program, false);
	xdg_toplevel_set_fullscreen(red->toplevel, NULL);
	program_settle(program);
	CHECK(red->fullscreen && !is_seen(program, RED));
	pull_out(program);
	shot = shot_screen(program);
	CHECK(shot_find(&shot, RED, box) && box[0] == 0 && box[1] == 0 && box[2] == 1279 && box[3] == 719);
	sheet_close(red);
	sheet_close(bar);
}

// Without any screen programs live on, and see the next one.
static void the_last_one(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	pull_out(program);
	CHECK(program->output == NULL && !red->closed);
	hand_move(program, 300, 300);
	struct sheet *late = window_open(program, 200, 200, WHITE, "Opened in the dark");
	plug_in(program);
	CHECK(program->output != NULL);
	CHECK(is_seen(program, RED) && is_seen(program, WHITE));
	sheet_close(late);

	xdg_toplevel_set_maximized(red->toplevel);
	for (int times = 0; times < 100; times++) {
		CHECK(kill(program->manager, times % 2 == 0 ? SIGUSR2 : SIGUSR1) == 0);
		// Now and then nobody has heard of the one before.
		if (times % 5 != 0) {
			CHECK(wl_display_roundtrip(program->display) >= 0);
		}
		if (times % 7 == 0) {
			program_settle(program);
		}
	}
	// Signals of one kind that come at once count only once, so there may be more or fewer than one screen.
	for (int times = 0; times < 110; times++) {
		pull_out(program);
	}
	CHECK(program->output == NULL);
	plug_in(program);
	CHECK(red->maximized && is_seen(program, RED));
	sheet_close(red);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	one_of_two(program);
	the_last_one(program);
	program_end(program);
	return EXIT_SUCCESS;
}
