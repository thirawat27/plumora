// A program for X11 has windows and menus: x11 <plumora-wm>
#include <linux/input-event-codes.h>
#include <string.h>
#include <time.h>
#include <xcb/xcb.h>

#include "program.h"
#include "told.h"

#define RED 0xffff0000
#define GREEN 0xff00ff00
#define BLUE 0xff0000ff

// Several programs are at work here, and none tells the others when it is done.
#define UNTIL(what) \
	do { \
		int tries = 200; \
		while (!(what) && --tries > 0) { \
			nanosleep(&(struct timespec){.tv_nsec = 50 * 1000 * 1000}, NULL); \
		} \
		CHECK(tries > 0 && #what); \
	} while (0)

static xcb_connection_t *x;
static xcb_window_t root;

static xcb_atom_t atom(const char *name) {
	xcb_intern_atom_reply_t *reply =
		xcb_intern_atom_reply(x, xcb_intern_atom(x, 0, (uint16_t)strlen(name), name), NULL);
	CHECK(reply != NULL);
	xcb_atom_t found = reply->atom;
	free(reply);
	return found;
}

static xcb_window_t open_window(int left, int top, int width, int height, uint32_t color, bool menu) {
	xcb_window_t window = xcb_generate_id(x);
	const uint32_t values[] = {color & 0xffffff, menu ? 1 : 0, XCB_EVENT_MASK_STRUCTURE_NOTIFY};
	xcb_create_window(x, XCB_COPY_FROM_PARENT, window, root, (int16_t)left, (int16_t)top, (uint16_t)width,
		(uint16_t)height, 0, XCB_WINDOW_CLASS_INPUT_OUTPUT, XCB_COPY_FROM_PARENT,
		XCB_CW_BACK_PIXEL | XCB_CW_OVERRIDE_REDIRECT | XCB_CW_EVENT_MASK, values);
	xcb_atom_t closes = atom("WM_DELETE_WINDOW");
	xcb_change_property(x, XCB_PROP_MODE_REPLACE, window, atom("WM_PROTOCOLS"), XCB_ATOM_ATOM, 32, 1, &closes);
	xcb_map_window(x, window);
	xcb_flush(x);
	return window;
}

static bool is_seen(struct program *program, uint32_t color, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int box[4];
	bool found = shot_find(&shot, color, box);
	return found && box[0] == left && box[1] == top && box[2] == left + width - 1 && box[3] == top + height - 1;
}

static bool is_gone(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	return !shot_find(&shot, color, box);
}

// Where the program itself believes to be.
static bool knows_place(xcb_window_t window, int left, int top) {
	xcb_translate_coordinates_reply_t *reply =
		xcb_translate_coordinates_reply(x, xcb_translate_coordinates(x, window, root, 0, 0), NULL);
	CHECK(reply != NULL);
	bool right = reply->dst_x == left && reply->dst_y == top;
	free(reply);
	return right;
}

static bool has_keyboard(xcb_window_t window) {
	xcb_get_input_focus_reply_t *reply = xcb_get_input_focus_reply(x, xcb_get_input_focus(x), NULL);
	CHECK(reply != NULL);
	bool has = reply->focus == window;
	free(reply);
	return has;
}

static void ask_state(xcb_window_t window, uint32_t action, const char *one, const char *other) {
	xcb_client_message_event_t event = {
		.response_type = XCB_CLIENT_MESSAGE,
		.format = 32,
		.window = window,
		.type = atom("_NET_WM_STATE"),
		.data.data32 = {action, atom(one), other != NULL ? atom(other) : 0, 1},
	};
	xcb_send_event(x, 0, root, XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY | XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT,
		(const char *)&event);
	xcb_flush(x);
}

static bool was_asked_to_close(void) {
	xcb_generic_event_t *event;
	bool asked = false;
	while ((event = xcb_poll_for_event(x)) != NULL) {
		if ((event->response_type & 0x7f) == XCB_CLIENT_MESSAGE) {
			const xcb_client_message_event_t *message = (const xcb_client_message_event_t *)event;
			asked = asked || message->data.data32[0] == atom("WM_DELETE_WINDOW");
		}
		free(event);
	}
	return asked;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	x = xcb_connect(NULL, NULL);
	CHECK(xcb_connection_has_error(x) == 0);
	root = xcb_setup_roots_iterator(xcb_get_setup(x)).data->root;

	// It lies in the middle, knows that, and has the keyboard. It has a frame, so its corners are round.
	xcb_window_t red = open_window(0, 0, 400, 300, RED, false);
	UNTIL(is_seen(program, RED, 440, 210, 400, 300));
	UNTIL(knows_place(red, 440, 210) && has_keyboard(red));
	CHECK(program->last_name != NULL);
	struct shot picture = shot_window(program, program->last_name);
	CHECK(picture.width == 400 && picture.height == 300 && shot_dot(&picture, 200, 150) == RED);

	// A menu lies where it says, and is not a window.
	struct ext_foreign_toplevel_handle_v1 *name = program->last_name;
	xcb_window_t menu = open_window(500, 480, 120, 60, GREEN, true);
	UNTIL(is_seen(program, GREEN, 500, 480, 120, 60));
	CHECK(program->last_name == name && is_seen(program, RED, 440, 210, 400, 300));
	const uint32_t right[] = {520};
	xcb_configure_window(x, menu, XCB_CONFIG_WINDOW_X, right);
	xcb_flush(x);
	UNTIL(is_seen(program, GREEN, 520, 480, 120, 60));
	xcb_destroy_window(x, menu);
	xcb_flush(x);
	UNTIL(is_gone(program, GREEN));

	// It chooses another size, and fills the screen and comes back.
	const uint32_t larger[] = {500, 320};
	xcb_configure_window(x, red, XCB_CONFIG_WINDOW_WIDTH | XCB_CONFIG_WINDOW_HEIGHT, larger);
	xcb_flush(x);
	UNTIL(is_seen(program, RED, 440, 210, 500, 320));
	ask_state(red, 1, "_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ");
	UNTIL(is_seen(program, RED, 0, 0, 1280, 720));
	UNTIL(knows_place(red, 0, 0));
	ask_state(red, 0, "_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ");
	UNTIL(is_seen(program, RED, 440, 210, 500, 320));
	UNTIL(knows_place(red, 440, 210));

	// The keyboard goes from a Wayland window to this one and back.
	struct sheet *blue = window_open(program, 200, 100, BLUE, "blue");
	CHECK(blue->active && program->typed == blue->surface);
	UNTIL(!has_keyboard(red));
	keys_alt(program, KEY_TAB);
	CHECK(program->typed == NULL);
	UNTIL(has_keyboard(red));
	keys_alt(program, KEY_F4);
	UNTIL(was_asked_to_close());

	// Once windows have titles, a program that wants to be in the corner of the screen gets one that can be reached.
	const uint32_t corner[] = {0, 0};
	xcb_change_property(x, XCB_PROP_MODE_REPLACE, red, XCB_ATOM_WM_NAME, XCB_ATOM_STRING, 8, 3, "Red");
	told_start(program);
	xcb_configure_window(x, red, XCB_CONFIG_WINDOW_X | XCB_CONFIG_WINDOW_Y, corner);
	xcb_flush(x);
	UNTIL(is_seen(program, RED, 0, 37, 500, 320));

	// It calls in both ways, and somebody looks at it.
	const uint32_t urgent[9] = {256}, calm[9] = {0};
	for (int way = 0; way < 2; way++) {
		keys_alt(program, KEY_TAB);
		UNTIL(blue->active && !has_keyboard(red) && !told_calls("Red"));
		if (way == 0) {
			ask_state(red, 1, "_NET_WM_STATE_DEMANDS_ATTENTION", NULL);
		} else {
			xcb_change_property(x, XCB_PROP_MODE_REPLACE, red, XCB_ATOM_WM_HINTS, XCB_ATOM_WM_HINTS, 32, 9, urgent);
			xcb_flush(x);
		}
		UNTIL((program_settle(program), told_calls("Red")));
		CHECK(blue->active && !has_keyboard(red));
		keys_alt(program, KEY_TAB);
		UNTIL(has_keyboard(red) && (program_settle(program), !told_calls("Red")));
	}
	xcb_change_property(x, XCB_PROP_MODE_REPLACE, red, XCB_ATOM_WM_HINTS, XCB_ATOM_WM_HINTS, 32, 9, calm);
	keys_alt(program, KEY_TAB);

	// All its windows go with a program that ends.
	open_window(0, 0, 100, 100, GREEN, true);
	UNTIL(is_seen(program, GREEN, 0, 0, 100, 100));
	xcb_disconnect(x);
	UNTIL(is_gone(program, RED) && is_gone(program, GREEN));
	program_settle(program);
	CHECK(program->typed == blue->surface);
	program_end(program);
	return EXIT_SUCCESS;
}
