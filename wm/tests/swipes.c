// Fingers that swipe and pinch on a touchpad: swipes <luminus>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <signal.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#include "finger.h"
#include "luminus-trial-v1-client.h"
#include "pointer-gestures-unstable-v1-client.h"
#include "program.h"

enum {
	RED = 0xffff0000,
	BLUE = 0xff0000ff,
	CTRL = 4,
	SUPER = 64,
};

static char folder[] = "/tmp/luminus-swipes-XXXXXX";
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

// What a program hears

static struct {
	struct wl_surface *on;
	unsigned begins, ends, cancels, fingers;
	double x, y, scale;
} heard;

static void on_swipe_begin(void *data, struct zwp_pointer_gesture_swipe_v1 *swipe, uint32_t serial, uint32_t time,
		struct wl_surface *surface, uint32_t fingers) {
	heard.on = surface;
	heard.begins++;
	heard.fingers = fingers;
	heard.x = heard.y = 0;
}
static void on_swipe_update(void *data, struct zwp_pointer_gesture_swipe_v1 *swipe, uint32_t time, wl_fixed_t x,
		wl_fixed_t y) {
	heard.x += wl_fixed_to_double(x);
	heard.y += wl_fixed_to_double(y);
}
static void on_swipe_end(void *data, struct zwp_pointer_gesture_swipe_v1 *swipe, uint32_t serial, uint32_t time,
		int32_t cancelled) {
	heard.ends++;
	heard.cancels += cancelled != 0;
}
static const struct zwp_pointer_gesture_swipe_v1_listener swipe_listener = {
	.begin = on_swipe_begin,
	.update = on_swipe_update,
	.end = on_swipe_end,
};
static void on_pinch_begin(void *data, struct zwp_pointer_gesture_pinch_v1 *pinch, uint32_t serial, uint32_t time,
		struct wl_surface *surface, uint32_t fingers) {
	heard.on = surface;
	heard.begins++;
	heard.fingers = fingers;
}
static void on_pinch_update(void *data, struct zwp_pointer_gesture_pinch_v1 *pinch, uint32_t time, wl_fixed_t x,
		wl_fixed_t y, wl_fixed_t scale, wl_fixed_t turn) {
	heard.scale = wl_fixed_to_double(scale);
}
static void on_pinch_end(void *data, struct zwp_pointer_gesture_pinch_v1 *pinch, uint32_t serial, uint32_t time,
		int32_t cancelled) {
	heard.ends++;
}
static const struct zwp_pointer_gesture_pinch_v1_listener pinch_listener = {
	.begin = on_pinch_begin,
	.update = on_pinch_update,
	.end = on_pinch_end,
};
static void on_hold_begin(void *data, struct zwp_pointer_gesture_hold_v1 *rest, uint32_t serial, uint32_t time,
		struct wl_surface *surface, uint32_t fingers) {
	heard.begins++;
}
static void on_hold_end(void *data, struct zwp_pointer_gesture_hold_v1 *rest, uint32_t serial, uint32_t time,
		int32_t cancelled) {
	heard.ends++;
}
static const struct zwp_pointer_gesture_hold_v1_listener hold_listener = {.begin = on_hold_begin, .end = on_hold_end};

static struct zwp_pointer_gestures_v1 *gestures;

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface,
		uint32_t version) {
	if (strcmp(interface, zwp_pointer_gestures_v1_interface.name) == 0) {
		gestures = wl_registry_bind(registry, name, &zwp_pointer_gestures_v1_interface, 3);
	}
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}
static const struct wl_registry_listener registry_listener = {.global = on_global, .global_remove = on_global_remove};

static void listen(struct program *program) {
	wl_registry_add_listener(wl_display_get_registry(program->display), &registry_listener, NULL);
	program_settle(program);
	CHECK(gestures != NULL);
	zwp_pointer_gesture_swipe_v1_add_listener(zwp_pointer_gestures_v1_get_swipe_gesture(gestures, program->pointer),
		&swipe_listener, NULL);
	zwp_pointer_gesture_pinch_v1_add_listener(zwp_pointer_gestures_v1_get_pinch_gesture(gestures, program->pointer),
		&pinch_listener, NULL);
	zwp_pointer_gesture_hold_v1_add_listener(zwp_pointer_gestures_v1_get_hold_gesture(gestures, program->pointer),
		&hold_listener, NULL);
}

static void swipes(struct program *program, struct fingers *fingers) {
	change(program, "swipe 3 up = maximize on\nswipe 3 down = maximize off\nswipe 4 left = maximize\n"
		"pinch 4 in = maximize\n");
	listen(program);
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	hand_move(program, 640, 360);
	fingers_swipe(program, fingers, 3, 5, -150);
	CHECK(red->maximized && heard.begins == 0);
	fingers_swipe(program, fingers, 3, 5, 100); // not far enough, and still nothing for the program
	CHECK(red->maximized && heard.begins == 0);
	fingers_swipe(program, fingers, 3, 5, 150);
	CHECK(!red->maximized);
	fingers_swipe(program, fingers, 4, -400, 0); // only once
	CHECK(red->maximized);
	fingers_swipe(program, fingers, 4, -150, 0);
	CHECK(!red->maximized && heard.begins == 0);

	// A direction that means nothing belongs to the program from its first point on.
	fingers_swipe(program, fingers, 4, 150, 0);
	CHECK(!red->maximized && heard.begins == 1 && heard.ends == 1 && heard.fingers == 4 && heard.on == red->surface);
	CHECK(heard.x > 149 && heard.x < 151);
	fingers_swipe(program, fingers, 4, 3, 3); // It ends before anybody knows.
	CHECK(heard.begins == 2 && heard.ends == 2 && heard.x > 2.5 && heard.cancels == 0);
	fingers_begin(program, fingers, 4);
	fingers_go(program, fingers, 100, 0);
	fingers_end(program, fingers, true);
	CHECK(heard.begins == 3 && heard.ends == 3 && heard.cancels == 1);

	fingers_pinch(program, fingers, 4, 0.5);
	CHECK(red->maximized && heard.begins == 3);
	fingers_pinch(program, fingers, 4, 2);
	CHECK(red->maximized && heard.begins == 4 && heard.ends == 4 && heard.scale == 2);
	fingers_pinch(program, fingers, 2, 0.5);
	CHECK(red->maximized && heard.begins == 5 && heard.ends == 5 && heard.fingers == 2 && heard.scale == 0.5);
	luminus_trial_v1_hold_begin(fingers->trial, 2);
	luminus_trial_v1_hold_end(fingers->trial, 0);
	program_settle(program);
	CHECK(heard.begins == 6 && heard.ends == 6);

	// One on another touchpad begins meanwhile, and one that nobody has begun ends.
	fingers_begin(program, fingers, 4);
	fingers_go(program, fingers, 100, 0);
	fingers_pinch(program, fingers, 2, 0.5);
	fingers_go(program, fingers, 100, 0);
	fingers_end(program, fingers, false);
	CHECK(heard.begins == 8 && heard.ends == 8);
	keys_press(program, SUPER, KEY_DOWN, 0);

	// Taken away, it goes to the program as well.
	change(program, "swipe 3 left = none\n");
	fingers_swipe(program, fingers, 3, -200, 0);
	CHECK(heard.begins == 9 && heard.ends == 9 && heard.x < -199 && is_at(program, RED, 540, 260));
	fingers_swipe(program, fingers, 3, 200, 0);
	CHECK(heard.begins == 9);
	sheet_close(red);
}

// The workspaces follow three fingers

static void follow(struct program *program, struct fingers *fingers) {
	change(program, "");
	int box[4];
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	keys_press(program, SUPER | CTRL, KEY_RIGHT, 0);
	struct sheet *blue = window_open(program, 200, 200, BLUE, "blue");
	keys_press(program, SUPER | CTRL, KEY_LEFT, 0);
	CHECK(is_at(program, RED, 540, 260) && !finds(program, BLUE, box) && red->active);

	// 200 of 400 points are half of the screen.
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -100, 0);
	CHECK(is_at(program, RED, 220, 260) && !finds(program, BLUE, box));
	fingers_go(program, fingers, -100, 0);
	CHECK(finds(program, RED, box) && box[0] == 0 && box[2] == 99 && finds(program, BLUE, box) && box[0] == 1180);
	fingers_go(program, fingers, 100, 0);
	CHECK(is_at(program, RED, 220, 260));
	// Not far enough: it goes back, and nothing was used.
	fingers_end(program, fingers, false);
	CHECK(is_at(program, RED, 540, 260) && !finds(program, BLUE, box) && red->active && !blue->active);
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -300, 0);
	fingers_end(program, fingers, true); // something else came
	CHECK(is_at(program, RED, 540, 260) && !finds(program, BLUE, box) && red->active);

	// Far enough. The keyboard is there at once.
	fingers_swipe(program, fingers, 3, -130, 0);
	CHECK(blue->active && !red->active && program->typed == blue->surface);
	CHECK(is_at(program, BLUE, 540, 260) && is_gone(program, RED));
	fingers_swipe(program, fingers, 3, 600, 0);
	CHECK(is_at(program, RED, 540, 260) && !finds(program, BLUE, box) && red->active);

	// There is nothing before the first one.
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, 400, 0);
	CHECK(is_at(program, RED, 668, 260));
	fingers_end(program, fingers, false);
	CHECK(is_at(program, RED, 540, 260) && red->active);

	// A window that is on all of them stays where it is.
	keys_press(program, SUPER | CTRL, KEY_A, 0);
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -200, 0);
	CHECK(is_at(program, RED, 540, 260) && finds(program, BLUE, box) && box[0] == 1180);
	fingers_end(program, fingers, true);
	keys_press(program, SUPER | CTRL, KEY_A, 0);
	CHECK(is_gone(program, BLUE));

	// Something else happens on the way: a key, a window that goes and one that comes, a workspace that goes, a screen.
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -200, 0);
	keys_press(program, SUPER | CTRL, KEY_RIGHT, 0);
	CHECK(is_at(program, BLUE, 540, 260) && !finds(program, RED, box));
	fingers_go(program, fingers, -200, 0);
	fingers_end(program, fingers, false);
	CHECK(is_at(program, BLUE, 540, 260) && !finds(program, RED, box));
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, 200, 0);
	sheet_close(red);
	red = window_open(program, 200, 200, RED, "red");
	CHECK(is_at(program, RED, 1212, 292));
	fingers_end(program, fingers, true);
	CHECK(is_at(program, RED, 572, 292));
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, 200, 0);
	keys_press(program, SUPER | CTRL, KEY_F4, 0);
	fingers_go(program, fingers, 50, 0);
	fingers_end(program, fingers, false);
	CHECK(is_at(program, RED, 572, 292));

	// The settings are read again on the way back.
	for (int times = 0; times < 10; times++) {
		save("");
		fingers_swipe(program, fingers, 3, 100, 0);
		usleep(60000);
		program_settle(program);
	}
	CHECK(is_at(program, RED, 572, 292));

	// Beside another screen nothing is seen of it, but it works.
	keys_press(program, SUPER | CTRL, KEY_1, 0);
	CHECK(kill(program->manager, SIGUSR1) == 0);
	usleep(100000);
	program_settle(program);
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -200, 0);
	CHECK(is_at(program, RED, 572, 292));
	fingers_end(program, fingers, false);
	CHECK(is_gone(program, RED));
	fingers_swipe(program, fingers, 3, 200, 0);
	CHECK(is_at(program, RED, 572, 292));
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -200, 0);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	usleep(100000);
	fingers_end(program, fingers, false);
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -200, 0);
	sheet_close(blue);
	sheet_close(red);
	fingers_end(program, fingers, false);
}

int main(int count, char *words[]) {
	CHECK(count == 2 && mkdtemp(folder) != NULL);
	snprintf(path, sizeof(path), "%s/luminus.conf", folder);
	save("");
	struct program *program = program_start_with(words[1], path);
	struct fingers *fingers = fingers_start(program, true);
	swipes(program, fingers);
	follow(program, fingers);
	program_end(program);
	return EXIT_SUCCESS;
}
