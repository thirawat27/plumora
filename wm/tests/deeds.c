// What an action does with windows, the pointer and the screens: deeds <luminus>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <signal.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "wlr-foreign-toplevel-management-unstable-v1-client.h"
#include "xdg-activation-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	ALT = 8,
	SUPER = 64,
};

static const char *manager;
static char said[1 << 16];

static int ask(struct program *program, const char *words) {
	char line[512];
	snprintf(line, sizeof(line), "%s %s 2>&1", manager, words);
	FILE *pipe = popen(line, "r");
	CHECK(pipe != NULL);
	said[fread(said, 1, sizeof(said) - 1, pipe)] = '\0';
	const int state = pclose(pipe);
	CHECK(WIFEXITED(state));
	program_settle(program);
	return WEXITSTATUS(state);
}

static void act(struct program *program, const char *what) {
	char words[256];
	snprintf(words, sizeof(words), "do \"%s\"", what);
	if (ask(program, words) != 0) {
		fprintf(stderr, "%s: %s", what, said);
		exit(EXIT_FAILURE);
	}
}

static bool is(struct program *program, uint32_t color, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int box[4] = {0, 0, -1, -1};
	if (shot_find(&shot, color, box) && box[0] == left && box[1] == top && box[2] - box[0] + 1 == width &&
			box[3] - box[1] + 1 == height) {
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

static void hold(struct program *program, uint32_t others) {
	zwp_virtual_keyboard_v1_modifiers(program->keys, others, 0, 0, 0);
	program_settle(program);
}

static void click(struct program *program, int x, int y) {
	hand_move(program, x, y);
	hand_press(program, true);
	hand_press(program, false);
}

// The screen has 1280x720 points, and the gap is 8.
static void edges(struct program *program) {
	struct sheet *green = window_open(program, 200, 200, GREEN, "green");
	act(program, "place 600 260");
	CHECK(is(program, GREEN, 600, 260, 200, 200));
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	act(program, "place 100 300");
	act(program, "go right");
	CHECK(is(program, RED, 600 - 8 - 300, 300, 300, 200));
	// The next one is the other edge of the green one, and then that of the screen.
	act(program, "go right");
	CHECK(is(program, RED, 800 - 300, 300, 300, 200));
	act(program, "go right");
	CHECK(is(program, RED, 1280 - 8 - 300, 300, 300, 200));
	act(program, "go right");
	CHECK(is(program, RED, 1280 - 8 - 300, 300, 300, 200));
	act(program, "go left far, go up");
	CHECK(is(program, RED, 8, 8, 300, 200));
	act(program, "go right 20, go down 10%");
	CHECK(is(program, RED, 28, 8 + 72, 300, 200));

	// Nothing is beside it that far up, so it grows to the edge of the screen.
	act(program, "place 100 20, grow right");
	CHECK(is(program, RED, 100, 20, 1280 - 8 - 100, 200));
	act(program, "size 300x200, place 100 300, grow right, grow left, grow down 5");
	CHECK(is(program, RED, 8, 300, 600 - 8 - 8, 205));
	act(program, "size 400x200, place 100 300, shrink left 50, shrink down 10%");
	CHECK(is(program, RED, 150, 300, 350, 200 - 72));
	// Never more than half.
	act(program, "shrink right");
	CHECK(is(program, RED, 150, 300, 175, 128));
	act(program, "grow right -25");
	CHECK(is(program, RED, 150, 300, 150, 128));

	act(program, "size 3000x100, place 0 0, fit");
	CHECK(is(program, RED, 0, 0, 1280, 100));
	act(program, "size 300x200, place free");
	CHECK(is(program, RED, 8, 8, 300, 200));
	act(program, "place usual");
	CHECK(is(program, RED, 490, 260, 300, 200));
	hand_move(program, 200, 700);
	act(program, "place pointer");
	CHECK(is(program, RED, 50, 520, 300, 200));

	act(program, "fill up-right");
	CHECK(is(program, RED, 644, 8, 628, 348));
	act(program, "fill left");
	CHECK(is(program, RED, 8, 8, 628, 704));
	act(program, "maximize across");
	CHECK(is(program, RED, 0, 520, 1280, 200) && !red->maximized);
	act(program, "maximize across on, maximize down");
	CHECK(is(program, RED, 50, 0, 300, 720));
	act(program, "maximize down");
	CHECK(is(program, RED, 50, 520, 300, 200));
	act(program, "maximize, back, back");
	CHECK(is(program, RED, 50, 520, 300, 200) && !red->maximized);
	// An arrow takes one that goes from the left to the right as one that fills nothing.
	act(program, "maximize across, snap left");
	CHECK(is(program, RED, 8, 8, 628, 704));
	act(program, "back");
	CHECK(is(program, RED, 50, 520, 300, 200));
	sheet_close(red);
	sheet_close(green);
}

static void order(struct program *program) {
	struct sheet *green = window_open_as(program, "green", 300, 300, GREEN, "green");
	act(program, "place 100 100");
	struct sheet *red = window_open_as(program, "red", 300, 300, RED, "red");
	act(program, "place 200 100");
	CHECK(is(program, GREEN, 100, 100, 100, 300));
	act(program, "lower");
	CHECK(red->active && is(program, RED, 400, 100, 100, 300));
	act(program, "raise");
	CHECK(is(program, RED, 200, 100, 300, 300));
	// Also while it is used.
	act(program, "on-bottom");
	CHECK(red->active && is(program, RED, 400, 100, 100, 300));
	act(program, "use red, on-top");
	CHECK(is(program, RED, 200, 100, 300, 300));
	act(program, "on-top off");

	hand_move(program, 150, 150);
	act(program, "look pointer");
	CHECK(green->active);
	act(program, "look previous");
	CHECK(red->active && !green->active);
	struct sheet *blue = window_open_as(program, "blue", 100, 100, BLUE, "blue");
	act(program, "look next");
	CHECK(green->active);
	act(program, "look next");
	CHECK(red->active);
	act(program, "look next");
	CHECK(blue->active);
	act(program, "look nowhere");
	CHECK(!blue->active && !red->active && !green->active && program->typed == NULL);
	act(program, "use red, choosable off, use green");

	// Alt+Tab goes past the red one, which was used before.
	keys_alt(program, KEY_TAB);
	CHECK(blue->active);

	// Only where they are asked about themselves windows are chosen from other workspaces.
	act(program, "use blue, workspace send 2");
	CHECK(green->active && is_away(program, BLUE));
	hold(program, ALT);
	act(program, "windows all next");
	hold(program, 0);
	CHECK(blue->active && !is_away(program, BLUE));
	sheet_close(blue);
	sheet_close(red);
	sheet_close(green);
}

static void spaces(struct program *program) {
	act(program, "workspace 1");
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	act(program, "workspace 3, workspace last");
	CHECK(!is_away(program, RED));
	act(program, "workspace last, workspace next used");
	CHECK(!is_away(program, RED));
	act(program, "workspace 4, workspace previous used");
	CHECK(!is_away(program, RED));
	act(program, "workspace send next");
	CHECK(is_away(program, RED));
	act(program, "if workspace 1 then workspace 2 else workspace 1");
	CHECK(!is_away(program, RED) && red->active);
	act(program, "workspace take last");
	CHECK(!is_away(program, RED));
	act(program, "if workspace 1 then workspace 2 else workspace 1");
	CHECK(is_away(program, RED));
	// The one that was shown before is gone.
	act(program, "workspace 4, workspace 3, workspace 4, workspace remove, workspace last, workspace 1");
	CHECK(!is_away(program, RED));
	sheet_close(red);
}

static void conditions(struct program *program) {
	struct sheet *red = window_open_as(program, "Red", 300, 200, RED, "one or two");
	struct sheet *green = window_open_as(program, "green", 300, 200, GREEN, "green");
	act(program, "if maximized then back else maximize");
	CHECK(green->maximized);
	act(program, "if maximized then back else maximize");
	CHECK(!green->maximized);
	act(program, "if maximized then none else if program gr* and not on-top then fullscreen, on-top else close");
	CHECK(green->fullscreen && !green->closed);
	act(program, "if fullscreen and on-top then fullscreen off, on-top off");
	CHECK(!green->fullscreen);
	act(program, "if program nobody or title GREEN then fill left");
	CHECK(is(program, GREEN, 8, 8, 628, 704));
	act(program, "if filling left then fill right else none");
	CHECK(is(program, GREEN, 644, 8, 628, 704));
	act(program, "back, each program * and not used do maximize");
	CHECK(red->maximized && !green->maximized && green->active);
	act(program, "each window do maximize off, size 200x200");
	CHECK(!red->maximized && red->width == 200 && green->width == 200);
	act(program, "each program nobody do close else maximize");
	CHECK(green->maximized && !red->maximized && !red->closed);
	act(program, "each window do hide");
	CHECK(is_away(program, RED) && is_away(program, GREEN) && !green->active);
	act(program, "each window do hide off");
	CHECK(!is_away(program, GREEN));
	act(program, "each window do close");
	CHECK(red->closed && green->closed);

	static const char *const wrong[][2] = {
		{"if maximised then close", "No window can be \\\"maximised\\\""},
		{"if maximized", "makes no sense"},
		{"if maximized then maximise", "Perhaps it is \\\"maximize\\\""},
		{"if maximized then close else", "Nothing is called"},
		{"if filling in then close", "No window can be"},
		{"each close", "makes no sense"},
		{"if a then if", "No window can be"},
		{"go sideways", "makes no sense"},
		{"grow left far", "makes no sense"},
		{"grow left 10x", "makes no sense"},
		{"place nowhere", "makes no sense"},
		{"pointer 10", "makes no sense"},
		{"screen add 10x10", "makes no sense"},
		{"screen add 99999x99999", "makes no sense"},
	};
	for (size_t at = 0; at < sizeof(wrong) / sizeof(wrong[0]); at++) {
		char words[256], expected[256];
		size_t to = 0;
		for (const char *from = wrong[at][1]; *from != '\0'; from++) {
			if (*from != '\\') {
				expected[to++] = *from;
			}
		}
		expected[to] = '\0';
		snprintf(words, sizeof(words), "do \"%s\"", wrong[at][0]);
		const int code = ask(program, words);
		if (code == 0 || strstr(said, expected) == NULL) {
			fprintf(stderr, "%s: %s\n", wrong[at][0], said);
			exit(EXIT_FAILURE);
		}
	}
	// So many inside of each other end with an error, and not with the window manager.
	char deep[4096] = "do \"";
	for (int at = 0; at < 200; at++) {
		strcat(deep, "if window then ");
	}
	strcat(deep, "close\" 2>&1");
	char line[8192];
	snprintf(line, sizeof(line), "%s %s | grep -q 'inside of each other'", manager, deep);
	CHECK(system(line) == 0);
	sheet_close(red);
	sheet_close(green);
}

static uint32_t dot(struct program *program, int x, int y) {
	struct shot shot = shot_screen(program);
	return shot_dot(&shot, x, y);
}

static void pointer(struct program *program) {
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	act(program, "place 100 100, pointer window");
	CHECK(program->pointed == red->surface && program->pointed_x == 150 && program->pointed_y == 100);
	act(program, "pointer window -10 20");
	CHECK(program->pointed_x == 290 && program->pointed_y == 20);
	act(program, "pointer screen 110 120");
	CHECK(program->pointed_x == 10 && program->pointed_y == 20);
	act(program, "pointer screen");
	CHECK(program->pointed == NULL);

	// A step nearer, around the pointer: it stays where it is, and everything else goes away from it.
	act(program, "pointer screen 0 0, zoom in");
	CHECK(dot(program, 124, 124) != RED && dot(program, 126, 126) == RED && dot(program, 498, 370) == RED &&
		dot(program, 502, 370) != RED);
	act(program, "zoom in, zoom in, zoom out, zoom out, zoom out");
	CHECK(is(program, RED, 100, 100, 300, 200));
	act(program, "place 1080 520, zoom");
	CHECK(is_away(program, RED));
	// The pointer moves the glass along, into the last corner.
	hand_move(program, 1279, 719);
	CHECK(dot(program, 1270, 700) == RED && dot(program, 1034, 474) == RED && dot(program, 1026, 474) != RED &&
		dot(program, 1034, 466) != RED);
	act(program, "zoom off, place 0 0");
	CHECK(is(program, RED, 0, 0, 300, 200));

	hand_move(program, 50, 50);
	act(program, "pointer hide, pointer scroll");
	hand_move(program, 60, 60);
	act(program, "pointer scroll off");
	sheet_close(red);
}

static void on_result(void *data, struct xdg_activation_token_v1 *token, const char *text) {
	snprintf(data, 128, "%s", text);
}

static const struct xdg_activation_token_v1_listener token_listener = {.done = on_result};

// The program wants this window to be used, with the last click as its reason.
static void want(struct program *program, const struct sheet *from, const struct sheet *to) {
	char text[128] = "";
	struct xdg_activation_token_v1 *token = xdg_activation_v1_get_activation_token(program->activation);
	xdg_activation_token_v1_add_listener(token, &token_listener, text);
	xdg_activation_token_v1_set_serial(token, program->serial, program->seat);
	xdg_activation_token_v1_set_surface(token, from->surface);
	xdg_activation_token_v1_commit(token);
	program_settle(program);
	xdg_activation_v1_activate(program->activation, text, to->surface);
	program_settle(program);
	xdg_activation_token_v1_destroy(token);
}

static bool handle_gone;

static void on_text(void *data, struct zwlr_foreign_toplevel_handle_v1 *handle, const char *text) {
}

static void on_output(void *data, struct zwlr_foreign_toplevel_handle_v1 *handle, struct wl_output *output) {
}

static void on_state(void *data, struct zwlr_foreign_toplevel_handle_v1 *handle, struct wl_array *state) {
}

static void on_done(void *data, struct zwlr_foreign_toplevel_handle_v1 *handle) {
}

static void on_closed(void *data, struct zwlr_foreign_toplevel_handle_v1 *handle) {
	handle_gone = true;
}

static void on_parent(void *data, struct zwlr_foreign_toplevel_handle_v1 *handle,
		struct zwlr_foreign_toplevel_handle_v1 *parent) {
}

static const struct zwlr_foreign_toplevel_handle_v1_listener handle_listener = {
	.title = on_text,
	.app_id = on_text,
	.output_enter = on_output,
	.output_leave = on_output,
	.state = on_state,
	.done = on_done,
	.closed = on_closed,
	.parent = on_parent,
};

static void wishes(struct program *program) {
	struct sheet *red = window_open_as(program, "red", 300, 200, RED, "red");
	act(program, "place 0 0");
	struct sheet *green = window_open(program, 300, 200, GREEN, "green");
	act(program, "place 400 400");
	click(program, 500, 500);
	want(program, green, red);
	CHECK(red->active);
	act(program, "wishes off");
	click(program, 500, 500);
	want(program, green, red);
	CHECK(green->active && !red->active);
	CHECK(ask(program, "get windows") == 0 && strstr(said, "\"calls\":true") != NULL);

	// The hand cannot move it, and a bar neither.
	act(program, "fixed");
	click(program, 500, 500);
	hand_press(program, true);
	xdg_toplevel_move(green->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 600, 500);
	hand_press(program, false);
	CHECK(is(program, GREEN, 400, 400, 300, 200));
	act(program, "fixed off, all-keys");

	// Its keys are its own now, but for the one that takes them back.
	keys_press(program, SUPER, KEY_M, 0);
	CHECK(!green->maximized);
	keys_press(program, SUPER, KEY_K, 0);
	keys_press(program, SUPER, KEY_M, 0);
	CHECK(green->maximized);
	sheet_close(green);

	green = window_open(program, 300, 200, GREEN, "green");
	struct zwlr_foreign_toplevel_handle_v1 *handle = program->last_handle;
	zwlr_foreign_toplevel_handle_v1_add_listener(handle, &handle_listener, NULL);
	act(program, "listed off, maximize, maximize off");
	CHECK(handle_gone && program->last_handle == handle);
	CHECK(ask(program, "get windows") == 0 && strstr(said, "\"id\":\"\"") == NULL);
	act(program, "listed on");
	CHECK(program->last_handle != handle);
	sheet_close(green);
	sheet_close(red);
}

static void screens(struct program *program) {
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	act(program, "screen add 800x600");
	CHECK(ask(program, "get screens") == 0 && strstr(said, "\"name\":\"HEADLESS-2\"") != NULL &&
		strstr(said, "\"width\":800,\"height\":600") != NULL);
	act(program, "screen take right");
	CHECK(is_away(program, RED) && red->active);
	act(program, "maximize");
	CHECK(red->maximized && red->width == 800 && red->height == 600);
	act(program, "maximize off, screen take HEADLESS-1");
	CHECK(!is_away(program, RED));
	act(program, "screen go right, zoom on");
	CHECK(ask(program, "do if screen HEADLESS-2 then none else end") == 0);
	CHECK(ask(program, "do screen take left, screen go nowhere, screen go up") == 0);
	// The glass is on the screen that goes.
	act(program, "screen remove, screen remove, zoom off");
	CHECK(ask(program, "get screens") == 0 && strstr(said, "HEADLESS-2") == NULL);
	CHECK(!is_away(program, RED));
	act(program, "screen add 640x480");
	sheet_close(red);
}

static volatile sig_atomic_t asked_to_end;

static void on_end(int number) {
	asked_to_end = 1;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	manager = words[1];
	unsetenv("LUMINUS_SOCKET");
	char path[] = "/tmp/luminus-deeds-XXXXXX";
	FILE *file = fdopen(mkstemp(path), "w");
	CHECK(file != NULL);
	fputs("titles = no\ncorners = 0\nshadows = no\nkey super+m = maximize\nkey super+k = all-keys\n", file);
	fclose(file);
	struct program *program = program_start_with(manager, path);
	edges(program);
	order(program);
	spaces(program);
	conditions(program);
	pointer(program);
	wishes(program);
	screens(program);

	// This is its program.
	signal(SIGTERM, on_end);
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	act(program, "kill");
	CHECK(asked_to_end && !red->closed);
	program_end(program);
	unlink(path);
	return EXIT_SUCCESS;
}
