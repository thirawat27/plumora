// Buttons, wheels, corners, and fingers from the edge of a touchscreen: triggers <luminus>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

#include "finger.h"
#include "luminus-trial-v1-client.h"
#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "wlr-virtual-pointer-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	BLUE = 0xff0000ff,
	CTRL = 4,
	ALT = 8,
	SUPER = 64,
};

static char folder[] = "/tmp/luminus-triggers-XXXXXX";
static char path[64];

static void save(const char *text) {
	FILE *file = fopen(path, "w");
	CHECK(file != NULL && fprintf(file, "titles = no\n%s", text) > 0 && fclose(file) == 0);
}

static void change(struct program *program, const char *text) {
	save(text);
	usleep(150000);
	program_settle(program);
}

static bool finds(struct program *program, uint32_t color, int box[4]) {
	struct shot shot = shot_screen(program);
	const bool found = shot_find(&shot, color, box);
	munmap(shot.dots, (size_t)shot.width * (size_t)shot.height * 4);
	return found;
}

// It may still be on its way.
static bool is_at(struct program *program, uint32_t color, int x, int y) {
	int box[4] = {0};
	for (int times = 0; times < 40; times++) {
		if (finds(program, color, box) && box[0] == x && box[1] == y) {
			return true;
		}
		usleep(20000);
		program_settle(program);
	}
	fprintf(stderr, "it is at %d,%d\n", box[0], box[1]);
	return false;
}

static bool is_gone(struct program *program, uint32_t color) {
	int box[4];
	for (int times = 0; times < 40 && finds(program, color, box); times++) {
		usleep(20000);
	}
	return !finds(program, color, box);
}

static void hold(struct program *program, uint32_t keys) {
	zwp_virtual_keyboard_v1_modifiers(program->keys, keys, 0, 0, 0);
	program_settle(program);
}

static void button(struct program *program, uint32_t which, bool down) {
	zwlr_virtual_pointer_v1_button(program->hand, 0, which, down);
	zwlr_virtual_pointer_v1_frame(program->hand);
	program_settle(program);
}

static void click(struct program *program, uint32_t keys, uint32_t which) {
	hold(program, keys);
	button(program, which, true);
	button(program, which, false);
	hold(program, 0);
}

static void scroll(struct program *program, uint32_t keys, int steps) {
	hold(program, keys);
	zwlr_virtual_pointer_v1_axis_source(program->hand, WL_POINTER_AXIS_SOURCE_WHEEL);
	zwlr_virtual_pointer_v1_axis_discrete(program->hand, 0, WL_POINTER_AXIS_VERTICAL_SCROLL,
		wl_fixed_from_int(steps * 15), steps);
	zwlr_virtual_pointer_v1_frame(program->hand);
	program_settle(program);
	hold(program, 0);
}

// What the file may say

static void lines(const char *manager) {
	static const struct {
		const char *line, *wrong; // or NULL
	} all[] = {
		{"mouse super+left = move", NULL},
		{"MOUSE Super + Scroll Up = volume up", NULL},
		{"mouse back = workspace previous, maximize", NULL},
		{"mouse super+left = none", NULL},
		{"mouse speed = 10", NULL},
		{"swipe  4  up = windows next", NULL},
		{"pinch 3 out = run foot", NULL},
		{"corner top left = show-desktop", NULL},
		{"corner bottom-right = none", NULL},
		{"touch bottom = launcher", NULL},
		{"corner delay = 0", NULL},
		{"mouse super+lft = move", "\"mouse\" knows no \"lft\". Perhaps it is \"left\""},
		{"mouse supper+left = move", "There is no key \"supper\". Perhaps it is \"super\""},
		{"mouse sped = 3", "There is no setting \"mouse sped\". Perhaps it is \"mouse speed\""},
		{"mouse left = close", "Programs need this themselves"},
		{"mouse shift+scroll-up = close", "Programs need this themselves"},
		{"mouse = close", "\"mouse\" knows no \"\", only left, middle"},
		{"swipe left = close", "\"swipe\" needs 3 or 4 fingers and a direction, such as \"swipe 3 left\""},
		{"swipe 2 left = close", "\"swipe\" needs 3 or 4 fingers"},
		{"swipe 99999999999999999999 left = close", "\"swipe\" needs 3 or 4 fingers"},
		{"swipe 3 lefft = close", "\"swipe\" knows no \"lefft\". Perhaps it is \"left\""},
		{"swipe 3 = close", "\"swipe\" needs 3 or 4 fingers"},
		{"pinch 3 inside = close", "\"pinch\" knows no \"inside\", only in, out"},
		{"corner top-lift = close", "\"corner\" knows no \"top-lift\". Perhaps it is \"top-left\""},
		{"touch middle = close", "\"touch\" knows no \"middle\", only left, right, top, bottom"},
		{"touch left = clos", "Nothing is called \"clos\". Perhaps it is \"close\""},
		{"swip 3 left = close", "There is no setting \"swip 3 left\". Perhaps it is \"swipe\""},
		{"corner delay = 9999", "\"corner delay\" has to be a number from 0 to 5000"},
	};
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		char words[256], said[1024];
		save(all[at].line);
		snprintf(words, sizeof(words), "%s check %s", manager, path);
		FILE *pipe = popen(words, "r");
		CHECK(pipe != NULL);
		said[fread(said, 1, sizeof(said) - 1, pipe)] = '\0';
		const int state = pclose(pipe);
		const bool good = WIFEXITED(state) && WEXITSTATUS(state) == (all[at].wrong != NULL ? 1 : 0) &&
			strstr(said, all[at].wrong != NULL ? all[at].wrong : "Everything is right") != NULL;
		if (!good) {
			fprintf(stderr, "%s\n%s", all[at].line, said);
		}
		CHECK(good);
	}
}

// Mice

static void mouse(struct program *program) {
	int box[4];
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	hand_move(program, 650, 370);
	hold(program, SUPER);
	button(program, BTN_LEFT, true);
	hand_move(program, 710, 410);
	button(program, BTN_LEFT, false);
	hold(program, 0);
	CHECK(is_at(program, RED, 600, 300) && program->clicks == 0);
	// By its nearest corner, which is the lower right one.
	hold(program, SUPER);
	button(program, BTN_RIGHT, true);
	hand_move(program, 740, 430);
	button(program, BTN_RIGHT, false);
	hold(program, 0);
	CHECK(is_at(program, RED, 600, 300) && finds(program, RED, box) && box[2] == 829 && box[3] == 519);
	CHECK(program->clicks == 0);
	click(program, 0, BTN_LEFT);
	click(program, SUPER | CTRL, BTN_LEFT);
	CHECK(program->clicks == 2);
	scroll(program, SUPER, -1);
	CHECK(program->scrolls == 1 && !red->maximized);

	change(program, "mouse super+left = none\nmouse super+middle = maximize\nmouse super+scroll-up = maximize on\n"
		"mouse super+scroll-down = maximize off\nmouse back = workspace next\nmouse forward = workspace previous\n"
		"mouse alt+scroll-down = windows next\nmouse super+right = snap left, resize\n");
	click(program, SUPER, BTN_LEFT);
	CHECK(program->clicks == 3 && program->button == BTN_LEFT);
	click(program, SUPER, BTN_MIDDLE);
	CHECK(red->maximized && program->clicks == 3);
	scroll(program, SUPER, 1);
	CHECK(!red->maximized && program->scrolls == 1);
	scroll(program, SUPER, -1);
	CHECK(red->maximized && program->scrolls == 1);
	scroll(program, SUPER, 1);
	// Two fingers have to go some way for it, and that also counts from one event to the next.
	hold(program, SUPER);
	for (int step = 0; step < 4; step++) {
		CHECK(!red->maximized);
		zwlr_virtual_pointer_v1_axis_source(program->hand, WL_POINTER_AXIS_SOURCE_FINGER);
		zwlr_virtual_pointer_v1_axis(program->hand, 0, WL_POINTER_AXIS_VERTICAL_SCROLL, wl_fixed_from_int(-8));
		zwlr_virtual_pointer_v1_frame(program->hand);
		program_settle(program);
	}
	hold(program, 0);
	CHECK(red->maximized && program->scrolls == 1);
	scroll(program, SUPER, 1);
	scroll(program, 0, 1);
	CHECK(program->scrolls == 2);

	// The buttons at the side of most mice, and beside all windows.
	click(program, 0, BTN_SIDE);
	CHECK(is_gone(program, RED) && program->clicks == 3);
	click(program, 0, BTN_EXTRA);
	CHECK(is_at(program, RED, 600, 300) && red->active && program->clicks == 3);

	// Nobody has to let go of a key to take what a wheel has chosen, unless one is held.
	struct sheet *blue = window_open(program, 100, 100, BLUE, "blue");
	CHECK(blue->active);
	hold(program, ALT);
	scroll(program, ALT, 1);
	CHECK(red->active && !blue->active);
	sheet_close(blue);

	// A window that has been given all keys gets the buttons as well.
	change(program, "window title red = all-keys\nmouse super+left = maximize off\nmouse super+scroll-down = maximize off\n"
		"mouse super+middle = maximize\n");
	sheet_close(red);
	red = window_open(program, 200, 200, RED, "red");
	const unsigned clicks = program->clicks, scrolls = program->scrolls;
	hand_move(program, 650, 370);
	click(program, SUPER, BTN_MIDDLE);
	scroll(program, SUPER, 1);
	CHECK(!red->maximized && program->clicks == clicks + 1 && program->scrolls == scrolls + 1);
	change(program, "mouse super+middle = maximize\n");
	sheet_close(red);
	red = window_open(program, 200, 200, RED, "red");
	click(program, SUPER, BTN_MIDDLE);
	CHECK(red->maximized && program->clicks == clicks + 1);

	// What is for a window is not for one that the pointer is not on, and the keyboard stays where it was.
	hand_move(program, 20, 20);
	click(program, SUPER, BTN_MIDDLE);
	CHECK(!red->maximized && red->active && program->typed == red->surface);
	change(program, "usual keys = no\n");
	hand_move(program, 700, 400);
	click(program, SUPER, BTN_RIGHT);
	CHECK(program->clicks == clicks + 2 && program->button == BTN_RIGHT);
	sheet_close(red);
}

// Corners

static void corners(struct program *program) {
	change(program, "corner delay = 100\ncorner top-left = show-desktop\n");
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	int box[4];
	hand_move(program, 0, 0);
	hand_move(program, 300, 300); // It only came by.
	usleep(200000);
	CHECK(finds(program, RED, box));
	hand_move(program, 0, 0);
	usleep(200000);
	CHECK(is_gone(program, RED));
	hand_move(program, 1, 1); // It has not left.
	usleep(200000);
	CHECK(!finds(program, RED, box));
	hand_move(program, 300, 300);
	hand_move(program, 0, 0);
	usleep(200000);
	CHECK(is_at(program, RED, 540, 260));
	// Another corner, for which there is nothing.
	hand_move(program, 1279, 0);
	usleep(200000);
	CHECK(finds(program, RED, box));

	// Something is carried there, or the button is pressed there.
	hand_move(program, 640, 360);
	hand_press(program, true);
	hand_move(program, 0, 0);
	usleep(200000);
	hand_press(program, false);
	hand_move(program, 1, 0);
	usleep(200000);
	CHECK(finds(program, RED, box));
	hand_move(program, 300, 300);
	hand_move(program, 0, 0);
	hand_press(program, true);
	hand_press(program, false);
	usleep(200000);
	CHECK(finds(program, RED, box));

	hand_move(program, 300, 300);
	xdg_toplevel_set_fullscreen(red->toplevel, NULL);
	program_settle(program);
	CHECK(red->fullscreen);
	hand_move(program, 0, 0);
	usleep(200000);
	CHECK(finds(program, RED, box));
	hand_move(program, 300, 300);
	xdg_toplevel_unset_fullscreen(red->toplevel);
	program_settle(program);
	hand_move(program, 0, 0);
	usleep(200000);
	CHECK(is_gone(program, RED));
	hand_move(program, 300, 300);
	change(program, "corner delay = 0\ncorner top-left = none\n");
	keys_press(program, SUPER, KEY_D, 0);
	hand_move(program, 0, 0);
	usleep(100000);
	CHECK(finds(program, RED, box));
	sheet_close(red);
}

// From the edge of a touchscreen

static void edges(struct program *program, struct fingers *fingers) {
	change(program, "touch left = maximize\ntouch bottom = maximize off\n");
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	keys_press(program, SUPER, KEY_LEFT, 0);
	keys_press(program, SUPER, KEY_LEFT, 0);
	xdg_toplevel_set_fullscreen(red->toplevel, NULL); // so that it is below all edges
	program_settle(program);
	const unsigned downs = fingers->downs;
	finger_down(program, fingers, 1, 3, 300);
	finger_move(program, fingers, 1, 40, 305);
	CHECK(fingers->downs == downs && !red->maximized);
	finger_move(program, fingers, 1, 100, 310);
	CHECK(red->maximized);
	finger_move(program, fingers, 1, 300, 310);
	finger_up(program, fingers, 1);
	CHECK(red->maximized && fingers->downs == downs && fingers->ups == downs);
	finger_down(program, fingers, 1, 600, 718);
	finger_move(program, fingers, 1, 600, 500);
	finger_up(program, fingers, 1);
	CHECK(!red->maximized && fingers->downs == downs);

	// A tap, a finger that rests, one that goes along the edge or not far enough, and two of them are for the program.
	finger_down(program, fingers, 1, 3, 300);
	finger_up(program, fingers, 1);
	CHECK(fingers->downs == downs + 1 && fingers->ups == downs + 1 && fingers->x == 3 && fingers->y == 300);
	finger_down(program, fingers, 1, 3, 300);
	usleep(300000);
	program_settle(program);
	CHECK(fingers->downs == downs + 2);
	finger_move(program, fingers, 1, 200, 300);
	finger_up(program, fingers, 1);
	CHECK(!red->maximized && fingers->x == 200);
	finger_down(program, fingers, 1, 3, 300);
	finger_move(program, fingers, 1, 6, 340);
	CHECK(fingers->downs == downs + 3 && fingers->y == 340);
	finger_up(program, fingers, 1);
	finger_down(program, fingers, 1, 3, 300);
	finger_move(program, fingers, 1, 40, 300);
	finger_up(program, fingers, 1);
	CHECK(fingers->downs == downs + 4 && fingers->x == 40 && fingers->ups == downs + 4);
	finger_down(program, fingers, 1, 3, 300);
	finger_down(program, fingers, 2, 300, 300);
	CHECK(fingers->downs == downs + 6);
	finger_up(program, fingers, 1);
	finger_up(program, fingers, 2);
	finger_down(program, fingers, 1, 1277, 300); // Nothing is said about this edge.
	CHECK(fingers->downs == downs + 7);
	finger_up(program, fingers, 1);
	finger_down(program, fingers, 1, 3, 300);
	luminus_trial_v1_touch_cancel(fingers->trial, 1);
	program_settle(program);
	usleep(300000);
	program_settle(program);
	CHECK(fingers->downs == downs + 7 && !red->maximized);
	sheet_close(red);
}

int main(int count, char *words[]) {
	CHECK(count == 2 && mkdtemp(folder) != NULL);
	snprintf(path, sizeof(path), "%s/luminus.conf", folder);
	lines(words[1]);
	save("");
	struct program *program = program_start_with(words[1], path);
	mouse(program);
	corners(program);
	struct fingers *fingers = fingers_start(program, true);
	edges(program, fingers);
	program_end(program);
	return EXIT_SUCCESS;
}
