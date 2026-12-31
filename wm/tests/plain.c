// Titles without a program that draws them: plain <luminus>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <string.h>
#include <unistd.h>

#include "luminus-shell-v1-client.h"
#include "program.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	GROUND = 0xff203040,
	SIGNS = 0xff00ffff,
	LINE = 0xffff00ff,
	OTHER = 0xff404040,
	SUPER = 64,
};

static char path[] = "/tmp/luminus-plain-XXXXXX";

static void write_settings(const char *text) {
	FILE *file = fopen(path, "w");
	CHECK(file != NULL && fputs(text, file) >= 0 && fclose(file) == 0);
}

static bool is(struct program *program, uint32_t color, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int box[4] = {0, 0, -1, -1};
	if (shot_find(&shot, color, box) && box[0] == left && box[1] == top && box[2] - box[0] + 1 == width &&
			box[3] - box[1] + 1 == height) {
		return true;
	}
	fprintf(stderr, "%08x is %dx%d at %d,%d\n", color, box[2] - box[0] + 1, box[3] - box[1] + 1, box[0], box[1]);
	return false;
}

static bool is_away(struct program *program, uint32_t color) {
	struct shot shot = shot_screen(program);
	int box[4];
	return !shot_find(&shot, color, box);
}

// How many dots have another color than the ground, in this part of the screen.
static int drawn(struct program *program, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int count = 0;
	for (int y = top; y < top + height; y++) {
		for (int x = left; x < left + width; x++) {
			count += shot_dot(&shot, x, y) != GROUND;
		}
	}
	return count;
}

static void click(struct program *program, int x, int y) {
	hand_move(program, x, y);
	hand_press(program, true);
	hand_press(program, false);
}

// Until the settings count.
static bool becomes(struct program *program, uint32_t color, bool there) {
	for (int times = 0; times < 60 && is_away(program, color) == there; times++) {
		usleep(50000);
		program_settle(program);
	}
	return is_away(program, color) != there;
}

static const char usual[] = "title color = #203040\ntitle buttons = #00ffff\nline color = #ff00ff\ncorners = 0\n"
	"shadows = no\n";

static void buttons(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	// The window lies at 440,228 and its title above it, with the last button at the right end.
	CHECK(is(program, RED, 440, 228, 400, 300) && is(program, GROUND, 440, 192, 400, 36));
	CHECK(is(program, LINE, 439, 191, 402, 338));
	const int hide = 840 - 104 + 15, fill = hide + 32, close = fill + 32, middle = 210;
	for (int button = 0; button < 3; button++) {
		CHECK(drawn(program, hide - 6 + 32 * button, middle - 6, 12, 12) > 10);
	}
	CHECK(drawn(program, 440, 192, 290, 36) == 0);
	// One below the pointer is lit, and goes out again.
	const int before = drawn(program, hide - 15, 192, 30, 36);
	hand_move(program, hide, middle);
	CHECK(drawn(program, hide - 15, 192, 30, 36) > before + 400);
	hand_move(program, 500, middle);
	CHECK(drawn(program, hide - 15, 192, 30, 36) == before);

	click(program, fill, middle);
	CHECK(red->maximized && is(program, RED, 0, 36, 1280, 684));
	click(program, 1280 - 104 + 32 + 15, 18);
	CHECK(!red->maximized && is(program, RED, 440, 228, 400, 300));
	hand_move(program, 600, middle);
	hand_press(program, true);
	hand_move(program, 500, middle - 50);
	hand_press(program, false);
	CHECK(is(program, RED, 340, 178, 400, 300) && is(program, GROUND, 340, 142, 400, 36));
	click(program, hide - 100, middle - 50);
	CHECK(is_away(program, RED) && is_away(program, GROUND));
	keys_press(program, 8, KEY_TAB, 0);
	CHECK(is(program, RED, 340, 178, 400, 300));
	click(program, close - 100, middle - 50);
	CHECK(red->closed);
	sheet_close(red);
}

static void tabs(struct program *program) {
	struct sheet *red = window_open(program, 500, 300, RED, "Red");
	struct sheet *green = window_open(program, 500, 300, GREEN, "Green");
	keys_press(program, SUPER, KEY_G, 0);
	CHECK(green->active && is_away(program, RED));
	struct shot shot = shot_screen(program);
	int box[4];
	CHECK(shot_find(&shot, GREEN, box));
	const int left = box[0], top = box[1] - 18;
	CHECK(drawn(program, left + 8, top - 10, 300, 20) > 5000);
	click(program, left + 40, top);
	CHECK(red->active && is_away(program, GREEN));
	click(program, left + 200, top);
	CHECK(green->active && is_away(program, RED));
	// Beside them the window can be held.
	CHECK(box[2] + 1 - left == 500);
	hand_move(program, left + 370, top);
	hand_press(program, true);
	hand_move(program, left + 370, top - 60);
	hand_press(program, false);
	CHECK(is(program, GREEN, left, box[1] - 60, 500, 300));
	sheet_close(red);
	sheet_close(green);
	// So narrow that there is no room for anything.
	struct sheet *narrow = window_open(program, 60, 60, RED, "Narrow");
	struct sheet *other = window_open(program, 60, 60, GREEN, "Narrow");
	keys_press(program, SUPER, KEY_G, 0);
	CHECK(other->active && !is_away(program, GREEN));
	sheet_close(narrow);
	sheet_close(other);
}

static void on_frame(void *data, struct luminus_frames_v1 *frames, struct luminus_frame_v1 *frame) {
	luminus_frame_v1_destroy(frame);
}
static const struct luminus_frames_v1_listener listener = {.frame = on_frame};

static void changes(struct program *program) {
	char text[512];
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	CHECK(is(program, GROUND, 440, 192, 400, 36));
	snprintf(text, sizeof(text), "%stitle height = 24\ntitle color = #404040\n", usual);
	write_settings(text);
	CHECK(becomes(program, OTHER, true) && is_away(program, GROUND));
	struct shot shot = shot_screen(program);
	int box[4];
	CHECK(shot_find(&shot, OTHER, box) && box[3] - box[1] + 1 == 24 && box[2] - box[0] + 1 == 400);
	CHECK(shot_find(&shot, SIGNS, box) || !is_away(program, OTHER));
	write_settings("titles = no\n");
	CHECK(becomes(program, OTHER, false) && !is_away(program, RED));
	write_settings(usual);
	CHECK(becomes(program, GROUND, true));

	// A program that draws them goes first, and when it is gone ours come back.
	struct program *drawer = program_join(program);
	struct luminus_frames_v1 *frames =
		wl_registry_bind(drawer->registry, drawer->titles_name, &luminus_frames_v1_interface, 1);
	luminus_frames_v1_add_listener(frames, &listener, NULL);
	luminus_frames_v1_set_style(frames, 30, BLUE & 0xffffff, LINE & 0xffffff);
	program_settle(drawer);
	program_settle(program);
	CHECK(is_away(program, GROUND) && !is_away(program, BLUE));
	wl_display_disconnect(drawer->display);
	free(drawer);
	CHECK(becomes(program, GROUND, true) && is_away(program, BLUE));
	click(program, 0, 0);
	sheet_close(red);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	close(mkstemp(path));
	write_settings(usual);
	struct program *program = program_start_with(words[1], path);
	program->wants_frames = true;
	buttons(program);
	tabs(program);
	changes(program);
	program_end(program);
	unlink(path);
	return EXIT_SUCCESS;
}
