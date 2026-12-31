// Fingers on a touchscreen: touch <plumora-wm>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <unistd.h>

#include "finger.h"
#include "plumora-trial-v1-client.h"
#include "program.h"
#include "told.h"
#include "xdg-shell-client.h"

#define RED 0xffff0000
#define GREEN 0xff00ff00

static bool is_at(struct program *program, uint32_t color, int x, int y) {
	struct shot shot = shot_screen(program);
	int box[4];
	return shot_find(&shot, color, box) && box[0] == x && box[1] == y;
}

// A program that knows fingers gets them, and only that finger that went down on it.
static void known(struct program *program, struct fingers *fingers) {
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	finger_down(program, fingers, 1, 600, 300);
	CHECK(fingers->on == red->surface && fingers->x == 60 && fingers->y == 40 && fingers->downs == 1);
	CHECK(fingers->frames > 0 && program->pointed == NULL);
	finger_down(program, fingers, 2, 610, 310);
	finger_move(program, fingers, 2, 300, 300);
	CHECK(fingers->downs == 2 && fingers->x == -240 && fingers->y == 40);
	finger_up(program, fingers, 2);
	finger_up(program, fingers, 1);
	CHECK(fingers->ups == 2 && fingers->cancels == 0 && program->clicks == 0);

	// It may ask to be moved with a finger that is on it, and not later.
	xdg_toplevel_move(red->toplevel, program->seat, fingers->serial);
	finger_move(program, fingers, 1, 700, 400);
	CHECK(is_at(program, RED, 540, 260));
	finger_down(program, fingers, 1, 600, 300);
	xdg_toplevel_move(red->toplevel, program->seat, fingers->serial);
	program_settle(program);
	finger_move(program, fingers, 1, 700, 350);
	CHECK(fingers->cancels == 1 && is_at(program, RED, 640, 310));
	finger_up(program, fingers, 1);
	finger_move(program, fingers, 1, 300, 300);
	CHECK(fingers->ups == 2 && is_at(program, RED, 640, 310));

	// The screen takes the finger back.
	finger_down(program, fingers, 1, 700, 350);
	plumora_trial_v1_touch_cancel(fingers->trial, 1);
	program_settle(program);
	CHECK(fingers->cancels == 2);
	// The window goes while the finger is on it.
	finger_down(program, fingers, 1, 700, 350);
	sheet_close(red);
	finger_move(program, fingers, 1, 710, 350);
	finger_up(program, fingers, 1);
}

// For a program that knows nothing of fingers one of them is a mouse.
static void unknown(struct program *program, struct fingers *fingers, struct program *other) {
	struct sheet *green = window_open(other, 200, 200, GREEN, "green");
	const unsigned downs = fingers->downs;
	finger_down(program, fingers, 1, 600, 300);
	program_settle(other);
	CHECK(other->pointed == green->surface && other->clicks == 0);
	finger_up(program, fingers, 1);
	program_settle(other);
	CHECK(other->clicks == 1 && other->button == BTN_LEFT && other->pointed == NULL && fingers->downs == downs);

	// It rests, and that is the right button.
	finger_down(program, fingers, 1, 600, 300);
	usleep(600000);
	program_settle(other);
	CHECK(other->clicks == 2 && other->button == BTN_RIGHT);
	finger_up(program, fingers, 1);
	program_settle(other);
	CHECK(other->clicks == 2);

	// It moves with the button held down.
	finger_down(program, fingers, 1, 600, 300);
	finger_move(program, fingers, 1, 602, 300);
	program_settle(other);
	CHECK(other->clicks == 2);
	finger_move(program, fingers, 1, 650, 340);
	program_settle(other);
	CHECK(other->clicks == 3 && other->button == BTN_LEFT && other->pointed_x == 110 && other->pointed_y == 80);
	finger_up(program, fingers, 1);
	sheet_close(green);
}

// A window is moved by its title, and a mouse still works afterwards.
static void titled(struct program *program, struct fingers *fingers) {
	told_start(program);
	program->wants_frames = true;
	struct sheet *red = window_open(program, 300, 200, RED, "red");
	struct shot shot = shot_screen(program);
	int box[4];
	CHECK(shot_find(&shot, RED, box));
	finger_down(program, fingers, 1, box[0] + 100, box[1] - 18);
	finger_move(program, fingers, 1, box[0] + 160, box[1] + 22);
	CHECK(is_at(program, RED, box[0] + 60, box[1] + 40));
	// Another finger does not disturb it.
	finger_down(program, fingers, 2, box[0] + 150, box[1] + 100);
	finger_move(program, fingers, 2, 20, 20);
	finger_up(program, fingers, 2);
	finger_move(program, fingers, 1, box[0] + 100, box[1] - 18);
	finger_up(program, fingers, 1);
	CHECK(is_at(program, RED, box[0], box[1]));
	const unsigned clicks = program->clicks;
	hand_move(program, box[0] + 10, box[1] + 10);
	hand_press(program, true);
	hand_press(program, false);
	CHECK(program->pointed == red->surface && program->pointed_x == 10 && program->clicks == clicks + 1);
	sheet_close(red);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct fingers *fingers = fingers_start(program, true);
	struct program *other = program_join(program);
	known(program, fingers);
	unknown(program, fingers, other);
	titled(program, fingers);
	program_end(other);
	program_end(program);
	return EXIT_SUCCESS;
}
