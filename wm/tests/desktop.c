// What the menu of a window and the picture of Alt+Tab get to know and can ask for: desktop <plumora-wm>
#include <linux/input-event-codes.h>
#include <string.h>

#include "plumora-shell-v1-client.h"
#include "program.h"
#include "told.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "wlr-virtual-pointer-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	ALT = 8,
	SUPER = 64,
};

struct known {
	struct plumora_window_v1 *window;
	char identifier[40], output[40];
	uint32_t state, can, space;
	unsigned news;
	bool gone;
};
static struct {
	struct known windows[8];
	int count;
	const struct known *menu, *chosen;
	const struct known *choice[8];
	int x, y, choices;
	bool told_choice; // the next one that can be chosen begins a new list
} all;

static void on_identifier(void *data, struct plumora_window_v1 *window, const char *identifier) {
	snprintf(((struct known *)data)->identifier, 40, "%s", identifier);
}
static void on_state(void *data, struct plumora_window_v1 *window, uint32_t state, uint32_t can) {
	((struct known *)data)->state = state;
	((struct known *)data)->can = can;
}
static void on_place(void *data, struct plumora_window_v1 *window, const char *output, uint32_t space) {
	snprintf(((struct known *)data)->output, 40, "%s", output);
	((struct known *)data)->space = space;
}
static void on_done(void *data, struct plumora_window_v1 *window) {
	((struct known *)data)->news++;
}
static void on_gone(void *data, struct plumora_window_v1 *window) {
	((struct known *)data)->gone = true;
}
static const struct plumora_window_v1_listener window_listener = {
	.identifier = on_identifier,
	.state = on_state,
	.place = on_place,
	.done = on_done,
	.gone = on_gone,
};

static void on_window(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window) {
	CHECK(all.count < 8);
	struct known *known = &all.windows[all.count++];
	*known = (struct known){.window = window};
	plumora_window_v1_add_listener(window, &window_listener, known);
}
static void on_menu(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window,
		const char *output, int32_t x, int32_t y) {
	all.menu = plumora_window_v1_get_user_data(window);
	CHECK(strcmp(output, all.menu->output) == 0);
	all.x = x;
	all.y = y;
}
static void on_can_choose(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window) {
	all.choices = all.told_choice ? 0 : all.choices;
	all.told_choice = false;
	CHECK(all.choices < 8);
	all.choice[all.choices++] = plumora_window_v1_get_user_data(window);
}
static void on_chosen(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window) {
	all.chosen = plumora_window_v1_get_user_data(window);
	all.told_choice = true;
}
static void on_choice_end(void *data, struct plumora_desktop_v1 *desktop) {
	all.chosen = NULL;
	all.choices = 0;
}
static const struct plumora_desktop_v1_listener desktop_listener = {
	.window = on_window,
	.menu = on_menu,
	.can_choose = on_can_choose,
	.chosen = on_chosen,
	.choice_end = on_choice_end,
};

static bool has(const struct known *known, uint32_t state) {
	return (known->state & state) != 0;
}

static bool set(struct program *program, const struct known *known, uint32_t state, bool on) {
	plumora_window_v1_set(known->window, state, on);
	program_settle(program);
	program_settle(program);
	return has(known, state) == on;
}

static bool is_away(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	return !shot_find(&shot, color, box);
}

static void press(struct program *program, uint32_t key) {
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 0);
	program_settle(program);
}

static void hold(struct program *program, uint32_t modifiers) {
	zwp_virtual_keyboard_v1_modifiers(program->keys, modifiers, 0, 0, 0);
	program_settle(program);
}

static void states(struct program *program, const struct known *red, const struct known *green) {
	const struct {
		uint32_t state;
		bool hides;
	} each[] = {
		{PLUMORA_WINDOW_V1_STATE_FILLED, false},
		{PLUMORA_WINDOW_V1_STATE_FULLSCREEN, false},
		{PLUMORA_WINDOW_V1_STATE_ON_TOP, false},
		{PLUMORA_WINDOW_V1_STATE_EVERYWHERE, false},
		{PLUMORA_WINDOW_V1_STATE_ROLLED, true},
		{PLUMORA_WINDOW_V1_STATE_HIDDEN, true},
	};
	for (size_t at = 0; at < sizeof(each) / sizeof(each[0]); at++) {
		CHECK(set(program, red, each[at].state, true) && is_away(program, RED) == each[at].hides);
		CHECK(set(program, red, each[at].state, false));
		plumora_window_v1_use(red->window);
		program_settle(program);
		CHECK(!is_away(program, RED) && has(red, PLUMORA_WINDOW_V1_STATE_ACTIVE));
	}
	CHECK(set(program, red, PLUMORA_WINDOW_V1_STATE_ASIDE, true) && has(red, PLUMORA_WINDOW_V1_STATE_HIDDEN));
	plumora_window_v1_use(red->window);
	program_settle(program);
	CHECK(!has(red, PLUMORA_WINDOW_V1_STATE_HIDDEN) && set(program, red, PLUMORA_WINDOW_V1_STATE_ASIDE, false));

	// Letting one loose needs others that arrange themselves.
	CHECK((red->can & PLUMORA_WINDOW_V1_CAN_LOOSEN) == 0 && !set(program, red, PLUMORA_WINDOW_V1_STATE_LOOSE, true));
	keys_press(program, SUPER, KEY_T, 0);
	program_settle(program);
	program_settle(program);
	CHECK((red->can & PLUMORA_WINDOW_V1_CAN_LOOSEN) != 0 && (red->can & PLUMORA_WINDOW_V1_CAN_ROLL) == 0);
	CHECK(!set(program, red, PLUMORA_WINDOW_V1_STATE_ROLLED, true));
	CHECK(set(program, red, PLUMORA_WINDOW_V1_STATE_LOOSE, true));
	CHECK((red->can & PLUMORA_WINDOW_V1_CAN_ROLL) != 0 && set(program, red, PLUMORA_WINDOW_V1_STATE_LOOSE, false));
	for (int ways = 10; ways > 0 && (green->can & PLUMORA_WINDOW_V1_CAN_LOOSEN) != 0; ways--) {
		keys_press(program, SUPER, KEY_T, 0);
		program_settle(program);
		program_settle(program);
	}
	CHECK((red->can & PLUMORA_WINDOW_V1_CAN_LOOSEN) == 0);
}

static void places(struct program *program, const struct known *red, const struct sheet *sheet) {
	plumora_window_v1_use(red->window);
	plumora_window_v1_take_side(red->window, 4);
	program_settle(program);
	program_settle(program);
	CHECK(sheet->width == (1280 - 3 * 8) / 2 - 2); // between the gaps, and in its line
	plumora_window_v1_move(red->window);
	press(program, KEY_RIGHT);
	press(program, KEY_ENTER);
	CHECK(sheet->width == 400);
	plumora_window_v1_resize(red->window);
	press(program, KEY_RIGHT);
	press(program, KEY_ENTER);
	CHECK(sheet->width == 416);

	plumora_window_v1_go_to_space(red->window, 2);
	program_settle(program);
	CHECK(red->space == 2 && is_away(program, RED) && !has(red, PLUMORA_WINDOW_V1_STATE_ACTIVE));
	plumora_window_v1_go_to_space(red->window, 0);
	plumora_window_v1_go_to_space(red->window, 99);
	plumora_window_v1_go_to_output(red->window, "nowhere");
	program_settle(program);
	CHECK(red->space == 2);
	plumora_window_v1_go_to_space(red->window, 1);
	program_settle(program);
	CHECK(red->space == 1 && !is_away(program, RED));
	// One that is everywhere is told where it is now, and stays where it is sent to.
	CHECK(set(program, red, PLUMORA_WINDOW_V1_STATE_EVERYWHERE, true));
	keys_press(program, SUPER, KEY_2, 0);
	program_settle(program);
	CHECK(red->space == 2);
	plumora_window_v1_go_to_space(red->window, 1);
	program_settle(program);
	CHECK(red->space == 1 && !has(red, PLUMORA_WINDOW_V1_STATE_EVERYWHERE));
	keys_press(program, SUPER, KEY_1, 0);
	program_settle(program);
}

static void menus(struct program *program, const struct known *red, const struct known *green, struct sheet *sheet) {
	int box[4];
	plumora_window_v1_use(red->window);
	program_settle(program);
	struct shot shot = shot_screen(program);
	CHECK(shot_find(&shot, RED, box) && all.menu == NULL);
	keys_alt(program, KEY_SPACE);
	CHECK(all.menu == red && all.x == box[0] && all.y == box[1]);
	all.menu = NULL;
	hand_move(program, box[0] + 100, box[1] - 10);
	zwlr_virtual_pointer_v1_button(program->hand, 0, BTN_RIGHT, 1);
	zwlr_virtual_pointer_v1_button(program->hand, 0, BTN_RIGHT, 0);
	zwlr_virtual_pointer_v1_frame(program->hand);
	program_settle(program);
	CHECK(all.menu == red && all.x == box[0] + 100 && all.y == box[1] - 10);
	// A program that draws its title itself asks, but only the one that is used.
	all.menu = NULL;
	xdg_toplevel_show_window_menu(sheet->toplevel, program->seat, program->serial, 7, 9);
	program_settle(program);
	CHECK(all.menu == red && all.x == box[0] + 7 && all.y == box[1] + 9);
	all.menu = NULL;
	plumora_window_v1_use(green->window);
	program_settle(program);
	xdg_toplevel_show_window_menu(sheet->toplevel, program->seat, program->serial, 7, 9);
	program_settle(program);
	CHECK(all.menu == NULL);
}

static void choosing(struct program *program, const struct known *red, const struct known *green) {
	CHECK(all.chosen == NULL && has(green, PLUMORA_WINDOW_V1_STATE_ACTIVE));
	hold(program, ALT);
	press(program, KEY_TAB);
	CHECK(all.choices == 2 && all.choice[0] == green && all.choice[1] == red && all.chosen == red);
	press(program, KEY_TAB);
	CHECK(all.choices == 2 && all.chosen == green);
	press(program, KEY_ESC);
	CHECK(all.chosen == NULL && all.choices == 0);
	press(program, KEY_TAB);
	// One that comes and goes meanwhile is there as well.
	struct sheet *blue = window_open(program, 100, 100, BLUE, "Blue");
	const struct known *third = &all.windows[all.count - 1];
	CHECK(all.choices == 3 && all.choice[0] == third && all.chosen == red);
	press(program, KEY_LEFT);
	press(program, KEY_LEFT);
	CHECK(all.chosen == third);
	sheet_close(blue);
	program_settle(program);
	CHECK(third->gone && all.choices == 2 && all.chosen == green);
	// Somebody takes one with the pointer.
	plumora_window_v1_use(red->window);
	program_settle(program);
	CHECK(all.chosen == NULL && has(red, PLUMORA_WINDOW_V1_STATE_ACTIVE));
	hold(program, 0);
	CHECK(has(red, PLUMORA_WINDOW_V1_STATE_ACTIVE));
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	told_start(program);
	program->wants_frames = true;
	struct sheet *sheet = window_open(program, 400, 300, RED, "Red");
	program_settle(program);
	keys_alt(program, KEY_SPACE); // Nobody shows a menu.

	// It hears of those that are there, and of those that come.
	struct plumora_desktop_v1 *desktop =
		wl_registry_bind(program->registry, program->desktop_name, &plumora_desktop_v1_interface, 1);
	plumora_desktop_v1_add_listener(desktop, &desktop_listener, NULL);
	program_settle(program);
	CHECK(all.count == 1);
	struct sheet *other = window_open(program, 300, 200, GREEN, "Green");
	CHECK(all.count == 2);
	const struct known *red = &all.windows[0], *green = &all.windows[1];
	CHECK(red->identifier[0] != '\0' && strcmp(red->identifier, green->identifier) != 0 && red->news > 0);
	CHECK(red->space == 1 && red->output[0] != '\0' && has(green, PLUMORA_WINDOW_V1_STATE_ACTIVE));
	CHECK(red->can == (PLUMORA_WINDOW_V1_CAN_RESIZE | PLUMORA_WINDOW_V1_CAN_ROLL));

	states(program, red, green);
	places(program, red, sheet);
	menus(program, red, green, sheet);
	choosing(program, red, green);

	plumora_window_v1_close(red->window);
	program_settle(program);
	CHECK(sheet->closed);
	sheet_close(sheet);
	program_settle(program);
	CHECK(red->gone && !green->gone);
	// Asking a window that is gone does nothing, and neither does one that nobody shows any more.
	plumora_window_v1_use(red->window);
	plumora_window_v1_set(red->window, PLUMORA_WINDOW_V1_STATE_ON_TOP, 1);
	plumora_window_v1_destroy(green->window);
	plumora_desktop_v1_destroy(desktop);
	program_settle(program);
	keys_alt(program, KEY_SPACE);
	keys_alt(program, KEY_TAB);
	program_settle(program);
	CHECK(other->active);
	program_end(program);
	return EXIT_SUCCESS;
}
