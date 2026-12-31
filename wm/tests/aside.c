// Windows that are put aside and called from any workspace: aside <plumora-wm>
#include <linux/input-event-codes.h>
#include <signal.h>

#include "program.h"
#include "wlr-foreign-toplevel-management-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	SHIFT = 1,
	ALT = 8,
	SUPER = 64,
};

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

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	// Nothing is there yet.
	press(program, SUPER, KEY_S);
	press(program, SUPER | ALT, KEY_S);

	struct sheet *red = window_open(program, 500, 400, RED, "Red"), *green = window_open(program, 400, 300, GREEN, "Green");
	struct zwlr_foreign_toplevel_handle_v1 *handle = program->last_handle;
	struct sheet *blue = window_open(program, 200, 100, BLUE, "Dialog");
	xdg_toplevel_set_parent(blue->toplevel, green->toplevel);
	wl_surface_commit(blue->surface);
	program_settle(program);

	// It goes with its dialog, and Alt+Tab does not find it.
	press(program, SUPER | ALT, KEY_S);
	CHECK(red->active && is_away(program, GREEN) && is_away(program, BLUE));
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(red->active && is_away(program, GREEN));
	press(program, SUPER, KEY_S);
	CHECK(!red->active && !is_away(program, GREEN) && !is_away(program, BLUE));
	press(program, SUPER, KEY_S);
	CHECK(red->active && is_away(program, GREEN) && is_away(program, BLUE));

	// On another workspace, and there it stays when somebody goes on.
	press(program, SUPER, KEY_2);
	CHECK(is_away(program, RED) && is_away(program, GREEN));
	press(program, SUPER, KEY_S);
	CHECK((green->active || blue->active) && !is_away(program, GREEN) && !is_away(program, BLUE));
	press(program, SUPER, KEY_1);
	CHECK(red->active && is_away(program, GREEN));
	press(program, SUPER, KEY_S);
	CHECK(!is_away(program, GREEN) && !is_away(program, RED));

	// The one that calls it from the bar gets it here as well.
	press(program, SUPER, KEY_S);
	press(program, SUPER, KEY_2);
	zwlr_foreign_toplevel_handle_v1_activate(handle, program->seat);
	program_settle(program);
	CHECK(green->active && !is_away(program, GREEN) && is_away(program, RED));
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	press(program, SUPER, KEY_S);
	press(program, SUPER, KEY_S);
	CHECK(!is_away(program, GREEN));
	press(program, SUPER, KEY_1);
	press(program, SUPER, KEY_S);
	CHECK(!is_away(program, GREEN) && !is_away(program, RED));

	// Among windows that arrange themselves it lies on top, until it belongs to them again.
	press(program, SUPER, KEY_T);
	CHECK(red->width == 1264 && green->width == 400 && !is_away(program, GREEN));
	press(program, SUPER | ALT, KEY_S);
	CHECK(red->width == 628 && green->width == 628);
	press(program, SUPER, KEY_S);
	CHECK(!is_away(program, GREEN) && !is_away(program, RED));

	// Those that share a place go together.
	press(program, SUPER, KEY_G);
	press(program, SUPER | ALT, KEY_S);
	CHECK(is_away(program, GREEN) && is_away(program, RED));
	press(program, SUPER, KEY_S);
	CHECK(is_away(program, GREEN) != is_away(program, RED));
	sheet_close(green);
	sheet_close(red);
	press(program, SUPER, KEY_S);
	program_end(program);
	return EXIT_SUCCESS;
}
