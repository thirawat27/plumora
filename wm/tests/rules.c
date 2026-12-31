// What happens to windows as they come: rules <luminus>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <string.h>
#include <unistd.h>

#include "program.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	SUPER = 64,
};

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

int main(int count, char *words[]) {
	CHECK(count == 2);
	char path[] = "/tmp/luminus-rules-XXXXXX";
	FILE *file = fdopen(mkstemp(path), "w");
	CHECK(file != NULL);
	fputs("titles = no\n"
		"window Web = workspace 2, maximize\n"
		"window * title *Small* = size 200x100, place 100% 0%\n"
		"window title half = size 50%x50%, center\n"
		"window quiet = behind\n"
		"window both = maximize off\n"
		"window both title *Small* = on-top\n"
		"window far = workspace 7\n"
		"window loud = run touch /tmp/luminus-rule-ran, maximize\n"
		"key super+x = size 640x360, place 0 0\n"
		"key super+m = maximize on\n"
		"key super+n = maximize off\n", file);
	fclose(file);
	struct program *program = program_start_with(words[1], path);

	// It goes to its workspace, fills that, and the person stays here.
	struct sheet *web = window_open_as(program, "web", 300, 200, RED, "a page");
	CHECK(web->maximized && !web->active && is_away(program, RED));
	keys_press(program, SUPER, KEY_2, 0);
	CHECK(is(program, RED, 0, 0, 1280, 720));
	sheet_close(web);
	keys_press(program, SUPER, KEY_1, 0);

	// By its title, whatever its program is.
	struct sheet *small = window_open_as(program, "notes", 300, 200, RED, "a small one");
	CHECK(is(program, RED, 1080, 0, 200, 100) && small->active);
	sheet_close(small);
	struct sheet *half = window_open_as(program, "notes", 300, 200, RED, "half");
	CHECK(is(program, RED, 320, 180, 640, 360));

	// One that comes behind does not take the keyboard away.
	struct sheet *quiet = window_open_as(program, "quiet", 100, 100, GREEN, "a mail");
	CHECK(half->active && !quiet->active && program->typed == half->surface);
	sheet_close(quiet);

	// All rules that fit: this one stays in front of the other.
	struct sheet *both = window_open_as(program, "both", 300, 200, GREEN, "Smallest");
	hand_move(program, 400, 400);
	hand_press(program, true);
	hand_press(program, false);
	CHECK(half->active && is(program, GREEN, 1080, 0, 200, 100));
	sheet_close(both);

	// The workspaces up to that one come with it.
	struct sheet *away = window_open_as(program, "far", 300, 200, GREEN, "far");
	CHECK(is_away(program, GREEN));
	keys_press(program, SUPER, KEY_7, 0);
	CHECK(!is_away(program, GREEN));
	sheet_close(away);
	keys_press(program, SUPER, KEY_1, 0);

	// What a rule can do a key can do as well, and twice the same changes nothing.
	keys_press(program, SUPER, KEY_X, 0);
	CHECK(is(program, RED, 0, 0, 640, 360));
	keys_press(program, SUPER, KEY_M, 0);
	keys_press(program, SUPER, KEY_M, 0);
	CHECK(half->maximized);
	keys_press(program, SUPER, KEY_N, 0);
	keys_press(program, SUPER, KEY_N, 0);
	CHECK(!half->maximized && is(program, RED, 0, 0, 640, 360));
	program_end(program);
	unlink(path);
	return EXIT_SUCCESS;
}
