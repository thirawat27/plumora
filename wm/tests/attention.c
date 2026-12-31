// Programs that want somebody to look at one of their windows: attention <plumora-wm>
#include <linux/input-event-codes.h>

#include "program.h"
#include "told.h"
#include "xdg-activation-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	SUPER = 64,
};

static void on_token(void *data, struct xdg_activation_token_v1 *token, const char *name) {
	snprintf(data, 64, "%s", name);
}
static const struct xdg_activation_token_v1_listener token_listener = {.done = on_token};

// What lets a program bring a window to the front. With a sheet it says that somebody has clicked there.
static void ask(struct program *program, const struct sheet *clicked, char name[64]) {
	struct xdg_activation_token_v1 *token = xdg_activation_v1_get_activation_token(program->activation);
	xdg_activation_token_v1_add_listener(token, &token_listener, name);
	if (clicked != NULL) {
		xdg_activation_token_v1_set_serial(token, program->serial, program->seat);
		xdg_activation_token_v1_set_surface(token, clicked->surface);
	}
	xdg_activation_token_v1_commit(token);
	program_settle(program);
	xdg_activation_token_v1_destroy(token);
	CHECK(name[0] != '\0');
}

static void click(struct program *program, int x, int y) {
	hand_move(program, x, y);
	hand_press(program, true);
	hand_press(program, false);
	program_settle(program);
}

static bool is_away(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	return !shot_find(&shot, color, box);
}

int main(int words_count, char *words[]) {
	CHECK(words_count == 2);
	struct program *program = program_start(words[1]);
	CHECK(program->activation != NULL);
	told_start(program);
	program->wants_frames = true;
	struct sheet *red = window_open(program, 400, 300, RED, "Red"), *green = window_open(program, 400, 300, GREEN, "Green");
	program_settle(program);
	CHECK(green->active && !told_calls("Red") && !told_calls("Green"));

	// Nobody has done anything for it, so it may only call.
	char name[64] = "";
	ask(program, NULL, name);
	xdg_activation_v1_activate(program->activation, name, red->surface);
	program_settle(program);
	CHECK(green->active && !red->active && told_calls("Red") && program->typed == green->surface);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(red->active && !told_calls("Red"));

	// The one that is used does not have to.
	ask(program, NULL, name);
	xdg_activation_v1_activate(program->activation, name, red->surface);
	program_settle(program);
	CHECK(red->active && !told_calls("Red"));

	// A click leads to the other one, such as from a message to the web.
	click(program, 450, 300);
	CHECK(red->active);
	ask(program, red, name);
	xdg_activation_v1_activate(program->activation, name, green->surface);
	program_settle(program);
	CHECK(green->active && !told_calls("Green") && program->typed == green->surface);

	// It took so long that something else is used by now.
	click(program, 800, 500);
	CHECK(green->active);
	ask(program, green, name);
	struct sheet *blue = window_open(program, 200, 100, BLUE, "Blue");
	xdg_activation_v1_activate(program->activation, name, red->surface);
	program_settle(program);
	CHECK(blue->active && told_calls("Red"));

	// Also from where it was put away, and there it stays until somebody wants it.
	sheet_close(blue);
	keys_press(program, SUPER, KEY_D, 0);
	program_settle(program);
	CHECK(is_away(program, RED) && is_away(program, GREEN));
	ask(program, NULL, name);
	xdg_activation_v1_activate(program->activation, name, green->surface);
	program_settle(program);
	CHECK(told_calls("Green") && is_away(program, GREEN) && !green->active);
	keys_press(program, SUPER, KEY_D, 0);
	program_settle(program);
	CHECK(!is_away(program, GREEN));
	program_end(program);
	return EXIT_SUCCESS;
}
