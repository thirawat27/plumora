// Opens, moves, resizes and closes windows as a person and as programs do: windows <plumora-wm>
#include <linux/input-event-codes.h>
#include <string.h>

#include "program.h"
#include "wlr-foreign-toplevel-management-unstable-v1-client.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	WHITE = 0xffffffff,
};

struct box {
	int left, top, width, height;
};

// Where a color is on the screen. Without it the width is 0.
static struct box find(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	if (!shot_find(&shot, color, box)) {
		return (struct box){0};
	}
	return (struct box){box[0], box[1], box[2] - box[0] + 1, box[3] - box[1] + 1};
}

static bool is(struct box box, int left, int top, int width, int height) {
	if (box.left == left && box.top == top && box.width == width && box.height == height) {
		return true;
	}
	fprintf(stderr, "it is %dx%d at %d,%d\n", box.width, box.height, box.left, box.top);
	return false;
}

static void one_after_the_other(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	CHECK(is(find(program, RED), 440, 210, 400, 300));
	CHECK(red->active && program->typed == red->surface);

	// A second one of the same size does not hide the first one.
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");
	CHECK(is(find(program, GREEN), 472, 242, 400, 300));
	CHECK(green->active && !red->active && program->typed == green->surface);

	// A click brings the first one to the front.
	hand_move(program, 450, 220);
	CHECK(program->pointed == red->surface);
	hand_press(program, true);
	hand_press(program, false);
	CHECK(red->active && !green->active && program->typed == red->surface);
	CHECK(is(find(program, RED), 440, 210, 400, 300));

	keys_alt(program, KEY_TAB);
	CHECK(green->active && program->typed == green->surface);
	keys_alt(program, KEY_TAB);
	CHECK(red->active && program->typed == red->surface);
	keys_alt(program, KEY_F4);
	CHECK(red->closed && !green->closed);

	// Without it the other one is used again.
	sheet_close(red);
	CHECK(green->active && program->typed == green->surface);
	sheet_close(green);
	CHECK(program->typed == NULL && find(program, GREEN).width == 0);
}

static void moved_and_resized(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	xdg_toplevel_set_min_size(red->toplevel, 200, 100);

	// Nobody holds the pointer down, so the program may not take it.
	hand_move(program, 500, 300);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 600, 400);
	CHECK(is(find(program, RED), 440, 210, 400, 300));

	hand_move(program, 500, 300);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 400, 250);
	hand_press(program, false);
	CHECK(is(find(program, RED), 340, 160, 400, 300));
	hand_move(program, 600, 300);
	CHECK(is(find(program, RED), 340, 160, 400, 300));

	// At its left upper corner, so the right lower one stays.
	hand_move(program, 345, 165);
	hand_press(program, true);
	xdg_toplevel_resize(red->toplevel, program->seat, program->serial, XDG_TOPLEVEL_RESIZE_EDGE_TOP_LEFT);
	program_settle(program);
	hand_move(program, 305, 135);
	CHECK(is(find(program, RED), 300, 130, 440, 330));
	hand_move(program, 1000, 600);
	hand_press(program, false);
	CHECK(is(find(program, RED), 540, 360, 200, 100));
	sheet_close(red);

	// It may also be gone while it is held.
	red = window_open(program, 400, 300, RED, "Red");
	hand_move(program, 500, 300);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	sheet_close(red);
	hand_move(program, 100, 100);
	hand_press(program, false);
}

static void filled(struct program *program) {
	struct sheet *bar = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM |
		ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT | ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT, 0, 40, 40, WHITE);
	CHECK(is(find(program, WHITE), 0, 680, 1280, 40));

	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	CHECK(is(find(program, RED), 440, 190, 400, 300));
	xdg_toplevel_set_maximized(red->toplevel);
	program_settle(program);
	CHECK(red->maximized && is(find(program, RED), 0, 0, 1280, 680));

	xdg_toplevel_set_fullscreen(red->toplevel, NULL);
	program_settle(program);
	CHECK(red->fullscreen && is(find(program, RED), 0, 0, 1280, 720));
	xdg_toplevel_unset_fullscreen(red->toplevel);
	program_settle(program);
	CHECK(is(find(program, RED), 0, 0, 1280, 680));

	// The bar goes away and leaves its place.
	sheet_close(bar);
	CHECK(is(find(program, RED), 0, 0, 1280, 720));
	xdg_toplevel_unset_maximized(red->toplevel);
	program_settle(program);
	CHECK(is(find(program, RED), 440, 190, 400, 300));

	// Pulled off the edge the pointer keeps its part of the window.
	xdg_toplevel_set_maximized(red->toplevel);
	program_settle(program);
	hand_move(program, 640, 10);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 640, 50);
	hand_move(program, 640, 110);
	hand_press(program, false);
	CHECK(!red->maximized && is(find(program, RED), 440, 100, 400, 300));
	sheet_close(red);
}

static void put_away(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	struct zwlr_foreign_toplevel_handle_v1 *handle = program->last_handle;
	struct ext_foreign_toplevel_handle_v1 *name = program->last_name;
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");

	zwlr_foreign_toplevel_handle_v1_set_minimized(handle);
	program_settle(program);
	CHECK(find(program, RED).width == 0 && green->active);

	// Its picture still shows it, and what it draws then.
	struct shot shot = shot_window(program, name);
	CHECK(shot.width == 400 && shot.height == 300);
	CHECK(shot_dot(&shot, 0, 0) == RED && shot_dot(&shot, 399, 299) == RED);
	red->color = BLUE;
	sheet_paint(red);
	shot = shot_window(program, name);
	CHECK(shot_dot(&shot, 200, 150) == BLUE);

	zwlr_foreign_toplevel_handle_v1_activate(handle, program->seat);
	program_settle(program);
	CHECK(red->active && is(find(program, BLUE), 440, 210, 400, 300));
	zwlr_foreign_toplevel_handle_v1_close(handle);
	program_settle(program);
	CHECK(red->closed && !green->closed);
	sheet_close(red);
	sheet_close(green);
}

// A window goes together with its dialogs, whichever of them is put away.
static void dialogs_go_along(struct program *program) {
	struct sheet *green = window_open(program, 300, 200, GREEN, "Green"), *red = window_open(program, 400, 300, RED, "Red");
	struct zwlr_foreign_toplevel_handle_v1 *of_window = program->last_handle;
	struct sheet *blue = window_open(program, 200, 100, BLUE, "Dialog");
	struct zwlr_foreign_toplevel_handle_v1 *of_dialog = program->last_handle;
	xdg_toplevel_set_parent(blue->toplevel, red->toplevel);
	wl_surface_commit(blue->surface);
	program_settle(program);
	struct zwlr_foreign_toplevel_handle_v1 *all[] = {of_window, of_dialog};
	for (int at = 0; at < 2; at++) {
		CHECK(blue->active);
		zwlr_foreign_toplevel_handle_v1_set_minimized(all[at]);
		program_settle(program);
		CHECK(find(program, RED).width == 0 && find(program, BLUE).width == 0 && green->active);
		zwlr_foreign_toplevel_handle_v1_activate(all[1], program->seat);
		program_settle(program);
		CHECK(find(program, RED).width == 400 && find(program, BLUE).width == 200);
	}
	// And to show the desktop.
	for (int times = 0; times < 2; times++) {
		keys_press(program, 64, KEY_D, 0);
		program_settle(program);
		CHECK((find(program, RED).width == 0) == (times == 0) && (find(program, BLUE).width == 0) == (times == 0));
	}
	CHECK(blue->active);
	sheet_close(blue);
	sheet_close(red);
	sheet_close(green);
}

static void keyboard_of_layers(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	struct sheet *menu = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, 0, 200, 200, 0, WHITE);
	CHECK(program->typed == red->surface);
	zwlr_layer_surface_v1_set_keyboard_interactivity(menu->layer, ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_EXCLUSIVE);
	wl_surface_commit(menu->surface);
	program_settle(program);
	CHECK(program->typed == menu->surface);
	// A new window does not take it from there.
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");
	CHECK(program->typed == menu->surface && green->active);
	sheet_close(menu);
	CHECK(program->typed == green->surface);

	menu = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP, 200, 40, 40, WHITE);
	zwlr_layer_surface_v1_set_keyboard_interactivity(menu->layer, ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_ON_DEMAND);
	wl_surface_commit(menu->surface);
	program_settle(program);
	CHECK(program->typed == green->surface);
	hand_move(program, 640, 20);
	hand_press(program, true);
	hand_press(program, false);
	CHECK(program->typed == menu->surface);
	hand_move(program, 500, 400);
	hand_press(program, true);
	hand_press(program, false);
	CHECK(program->typed == green->surface || program->typed == red->surface);
	sheet_close(menu);
	sheet_close(green);
	sheet_close(red);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	one_after_the_other(program);
	moved_and_resized(program);
	filled(program);
	put_away(program);
	dialogs_go_along(program);
	keyboard_of_layers(program);
	// A program that ends without closing anything.
	struct program *second = program_join(program);
	window_open(second, 300, 200, BLUE, "Blue");
	program_end(second);
	program_settle(program);
	CHECK(find(program, BLUE).width == 0);
	window_open(program, 300, 200, GREEN, "Green");
	program_end(program);
	return EXIT_SUCCESS;
}
