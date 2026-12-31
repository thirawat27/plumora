// Windows of which only the title is seen, and those that are on all workspaces: roll <plumora-wm>
#include <linux/input-event-codes.h>

#include "program.h"
#include "told.h"
#include "wlr-foreign-toplevel-management-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	GROUND = 0xfff0f0f3,
	CTRL = 4,
	SUPER = 64,
};

static struct shot shot;

static bool is_away(struct program *program, uint32_t color) {
	int box[4];
	program_settle(program);
	shot = shot_screen(program);
	return !shot_find(&shot, color, box);
}

static bool lies(struct program *program, uint32_t color, int x, int y, int width, int height) {
	int box[4] = {0};
	program_settle(program);
	shot = shot_screen(program);
	return shot_find(&shot, color, box) && box[0] == x && box[1] == y && box[2] - box[0] + 1 == width &&
		box[3] - box[1] + 1 == height;
}

static void press(struct program *program, uint32_t others, uint32_t key) {
	keys_press(program, others, key, 0);
	program_settle(program);
}

static void click(struct program *program, int x, int y) {
	hand_move(program, x, y);
	hand_press(program, true);
	hand_press(program, false);
	program_settle(program);
}

static void rolled_up(struct program *program) {
	struct sheet *green = window_open(program, 600, 400, GREEN, "Green"), *red = window_open(program, 400, 300, RED, "Red");
	struct zwlr_foreign_toplevel_handle_v1 *handle = program->last_handle;
	int box[4];
	shot = shot_screen(program);
	CHECK(shot_find(&shot, RED, box));
	const int x = box[0], y = box[1];

	// What was behind it is seen, and its title stays where it is.
	press(program, CTRL | SUPER, KEY_UP);
	CHECK(is_away(program, RED) && shot_dot(&shot, x + 200, y - 18) == GROUND && shot_dot(&shot, x + 200, y + 150) == GREEN);
	// It is used, but nobody can type into it.
	CHECK(red->active && program->typed == NULL);
	// Its title still moves it.
	hand_move(program, x + 200, y - 18);
	hand_press(program, true);
	hand_move(program, x + 230, y + 22);
	hand_press(program, false);
	program_settle(program);
	CHECK(red->active && is_away(program, RED) && shot_dot(&shot, x + 230, y + 22) == GROUND);
	// The pointer gets to what is behind it, and whoever goes back to it sees all of it.
	click(program, x + 200, y + 150);
	CHECK(green->active && program->typed == green->surface);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(lies(program, RED, x + 30, y + 40, 400, 300) && program->typed == red->surface);
	press(program, CTRL | SUPER, KEY_UP);
	CHECK(is_away(program, RED));

	press(program, CTRL | SUPER, KEY_DOWN);
	CHECK(lies(program, RED, x + 30, y + 40, 400, 300) && program->typed == red->surface);

	// A double click on the title, the list of windows, and filling the screen show it again as well.
	press(program, CTRL | SUPER, KEY_UP);
	CHECK(is_away(program, RED));
	click(program, x + 230, y + 22);
	click(program, x + 230, y + 22);
	CHECK(lies(program, RED, x + 30, y + 40, 400, 300) && !red->maximized);
	press(program, CTRL | SUPER, KEY_UP);
	zwlr_foreign_toplevel_handle_v1_activate(handle, program->seat);
	program_settle(program);
	CHECK(lies(program, RED, x + 30, y + 40, 400, 300) && program->typed == red->surface);
	press(program, CTRL | SUPER, KEY_UP);
	press(program, SUPER, KEY_UP);
	CHECK(red->maximized && !is_away(program, RED) && program->typed == red->surface);
	press(program, CTRL | SUPER, KEY_UP);
	CHECK(!is_away(program, RED));
	press(program, SUPER, KEY_DOWN);
	CHECK(lies(program, RED, x + 30, y + 40, 400, 300));

	// Among windows that arrange themselves it is a whole one.
	press(program, CTRL | SUPER, KEY_UP);
	press(program, SUPER, KEY_T);
	CHECK(!is_away(program, RED) && !is_away(program, GREEN) && program->typed == red->surface);
	for (int ways = 10; ways > 0 && red->width != 400; ways--) {
		press(program, SUPER, KEY_T);
	}
	CHECK(red->width == 400);

	// Without a title it would be gone.
	program->wants_frames = false;
	struct sheet *blue = window_open(program, 100, 80, BLUE, "Blue");
	press(program, CTRL | SUPER, KEY_UP);
	CHECK(!is_away(program, BLUE) && program->typed == blue->surface);
	program->wants_frames = true;

	// But together with another one it has one, and loses it again.
	press(program, SUPER, KEY_G);
	press(program, CTRL | SUPER, KEY_UP);
	CHECK(is_away(program, BLUE) && is_away(program, RED) && program->typed == NULL);
	press(program, SUPER, KEY_G);
	CHECK(!is_away(program, BLUE) && program->typed == blue->surface);
	sheet_close(blue);
	sheet_close(red);
	sheet_close(green);
	program_settle(program);
}

static void on_all_workspaces(struct program *program) {
	struct sheet *green = window_open(program, 600, 400, GREEN, "Green"), *red = window_open(program, 400, 300, RED, "Red");
	struct sheet *blue = window_open(program, 100, 80, BLUE, "Dialog");
	xdg_toplevel_set_parent(blue->toplevel, red->toplevel);
	wl_surface_commit(blue->surface);
	program_settle(program);

	press(program, CTRL | SUPER, KEY_A);
	press(program, SUPER, KEY_2);
	CHECK(is_away(program, GREEN) && !is_away(program, RED) && !is_away(program, BLUE) && blue->active);
	// It is not sent away, but goes along.
	keys_press(program, SUPER | 1, KEY_3, 0);
	CHECK(!is_away(program, RED) && blue->active);
	press(program, SUPER, KEY_1);
	CHECK(!is_away(program, GREEN) && !is_away(program, RED));

	// From now on it stays here.
	press(program, CTRL | SUPER, KEY_A);
	press(program, SUPER, KEY_2);
	CHECK(is_away(program, GREEN) && is_away(program, RED) && is_away(program, BLUE));
	press(program, SUPER, KEY_1);
	CHECK(!is_away(program, RED) && !green->active);

	// It lies above those that arrange themselves.
	press(program, CTRL | SUPER, KEY_A);
	press(program, SUPER, KEY_T);
	CHECK(green->width > 1200 && red->width == 400 && !is_away(program, RED));
	press(program, CTRL | SUPER, KEY_A);
	CHECK(green->width < 700 && red->width != 400);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	// Nothing is there yet.
	press(program, CTRL | SUPER, KEY_UP);
	press(program, CTRL | SUPER, KEY_DOWN);
	press(program, CTRL | SUPER, KEY_A);
	told_start(program);
	program->wants_frames = true;
	rolled_up(program);
	on_all_workspaces(program);
	program_end(program);
	return EXIT_SUCCESS;
}
