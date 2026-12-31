// The titles of windows, with a program that draws them in plain colors: titles <plumora-wm>
#include <linux/input-event-codes.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#include "plumora-shell-v1-client.h"
#include "program.h"
#include "wlr-virtual-pointer-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	WHITE = 0xffffffff,
	YELLOW = 0xffffff00,
	GROUND = 0xff00ffff,
	LINE = 0xffff00ff,
};

enum {
	HIGH = 36,
	// The pieces of the picture: blue, yellow and green, with the three buttons on the green one.
	LEFT = 30,
	NAME = 100,
	RIGHT = 96,
	BUTTON = 32,
	TAB = 80, // each of them instead of the name
};

struct told { // about a window
	struct plumora_frame_v1 *frame;
	char title[64], program[64];
	size_t title_length, tab_length; // in bytes
	uint32_t state, scale, button, down, tab;
	uint32_t tabs, own; // how many tabs, and which one is this
	uint32_t named; // of them
	uint32_t calling; // the number of the last one that calls
	char names[4][64];
	int width;
	unsigned done;
	bool gone;
};

struct drawer {
	struct program *program;
	struct program *other; // with the windows
	struct plumora_frames_v1 *frames;
	struct told all[8];
	int count;
};

static void on_title(void *data, struct plumora_frame_v1 *frame, const char *title) {
	((struct told *)data)->title_length = strlen(title);
	snprintf(((struct told *)data)->title, 64, "%s", title);
}
static void on_program(void *data, struct plumora_frame_v1 *frame, const char *program) {
	snprintf(((struct told *)data)->program, 64, "%s", program);
}
static void on_state(void *data, struct plumora_frame_v1 *frame, uint32_t state) {
	((struct told *)data)->state = state;
}
static void on_width(void *data, struct plumora_frame_v1 *frame, int32_t width) {
	((struct told *)data)->width = width;
}
static void on_scale(void *data, struct plumora_frame_v1 *frame, uint32_t scale) {
	((struct told *)data)->scale = scale;
}
static void on_pointer(void *data, struct plumora_frame_v1 *frame, uint32_t button, uint32_t down, uint32_t tab) {
	((struct told *)data)->tab = tab;
	((struct told *)data)->button = button;
	((struct told *)data)->down = down;
}
static void on_tabs(void *data, struct plumora_frame_v1 *frame, uint32_t tabs, uint32_t own) {
	struct told *told = data;
	told->tabs = tabs;
	told->own = own;
	told->named = 0;
	told->calling = 0;
}
static void on_tab(void *data, struct plumora_frame_v1 *frame, const char *title, const char *program,
		uint32_t calls) {
	struct told *told = data;
	CHECK(told->named < 4);
	told->tab_length = strlen(title);
	snprintf(told->names[told->named++], 64, "%s", title);
	told->calling = calls != 0 ? told->named : told->calling;
}
static void on_done(void *data, struct plumora_frame_v1 *frame) {
	((struct told *)data)->done++;
}
static void on_gone(void *data, struct plumora_frame_v1 *frame) {
	((struct told *)data)->gone = true;
}
static const struct plumora_frame_v1_listener frame_listener = {
	.title = on_title,
	.program = on_program,
	.state = on_state,
	.width = on_width,
	.scale = on_scale,
	.pointer = on_pointer,
	.tabs = on_tabs,
	.tab = on_tab,
	.done = on_done,
	.gone = on_gone,
};

static void on_frame(void *data, struct plumora_frames_v1 *frames, struct plumora_frame_v1 *frame) {
	struct drawer *drawer = data;
	CHECK(drawer->count < 8);
	struct told *told = &drawer->all[drawer->count++];
	*told = (struct told){.frame = frame};
	plumora_frame_v1_add_listener(frame, &frame_listener, told);
}
static const struct plumora_frames_v1_listener frames_listener = {.frame = on_frame};

static void settle(struct drawer *drawer) {
	program_settle(drawer->other);
	program_settle(drawer->program);
}

static struct drawer *start_drawer(struct program *other) {
	struct drawer *drawer = calloc(1, sizeof(*drawer));
	CHECK(drawer != NULL);
	drawer->program = program_join(other);
	drawer->other = other;
	drawer->frames =
		wl_registry_bind(drawer->program->registry, drawer->program->titles_name, &plumora_frames_v1_interface, 1);
	plumora_frames_v1_add_listener(drawer->frames, &frames_listener, drawer);
	plumora_frames_v1_set_style(drawer->frames, HIGH, GROUND & 0xffffff, LINE & 0xffffff);
	settle(drawer);
	return drawer;
}

static void draw(struct drawer *drawer, struct told *told) {
	const int width = LEFT + NAME + RIGHT;
	uint32_t *dots;
	struct wl_buffer *buffer = program_buffer(drawer->program, width, HIGH, WL_SHM_FORMAT_ARGB8888, &dots);
	for (int at = 0; at < width * HIGH; at++) {
		int x = at % width;
		dots[at] = x < LEFT ? BLUE : x < LEFT + NAME ? YELLOW : GREEN;
	}
	munmap(dots, (size_t)(width * HIGH) * 4);
	for (uint32_t button = PLUMORA_FRAME_V1_BUTTON_HIDE; button <= PLUMORA_FRAME_V1_BUTTON_CLOSE; button++) {
		plumora_frame_v1_set_button(told->frame, button, LEFT + NAME + ((int)button - 1) * BUTTON, BUTTON);
	}
	plumora_frame_v1_show(told->frame, buffer, LEFT, NAME, RIGHT);
	wl_buffer_destroy(buffer);
	settle(drawer);
}

// The first tab is yellow and the second one white.
static void draw_tabs(struct drawer *drawer, struct told *told) {
	const int width = LEFT + 2 * TAB + RIGHT;
	uint32_t *dots;
	struct wl_buffer *buffer = program_buffer(drawer->program, width, HIGH, WL_SHM_FORMAT_ARGB8888, &dots);
	for (int at = 0; at < width * HIGH; at++) {
		int x = at % width;
		dots[at] = x < LEFT ? BLUE : x < LEFT + TAB ? YELLOW : x < LEFT + 2 * TAB ? WHITE : GROUND;
	}
	munmap(dots, (size_t)(width * HIGH) * 4);
	for (uint32_t tab = 1; tab <= 2; tab++) {
		plumora_frame_v1_set_tab(told->frame, tab, LEFT + ((int)tab - 1) * TAB, TAB);
	}
	plumora_frame_v1_show(told->frame, buffer, LEFT, 2 * TAB, RIGHT);
	wl_buffer_destroy(buffer);
	settle(drawer);
}

static bool is(struct program *program, uint32_t color, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int box[4] = {0, 0, -1, -1};
	shot_find(&shot, color, box);
	if (box[0] == left && box[1] == top && box[2] - box[0] + 1 == width && box[3] - box[1] + 1 == height) {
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

static void click(struct program *program, int x, int y) {
	hand_move(program, x, y);
	hand_press(program, true);
	hand_press(program, false);
}

static struct drawer *put_together(struct program *program) {
	// Nobody draws titles yet, so there is only the window.
	struct sheet *red = window_open(program, 400, 300, RED, "First");
	CHECK(red->framed && is(program, RED, 440, 210, 400, 300));
	struct drawer *drawer = start_drawer(program);
	CHECK(is(program, RED, 440, 210, 400, 300));
	CHECK(is(program, GROUND, 440, 174, 400, 36) && is(program, LINE, 439, 173, 402, 338));
	struct told *told = &drawer->all[0];
	CHECK(drawer->count == 1 && told->done > 0 && strcmp(told->title, "First") == 0);
	CHECK(told->state == PLUMORA_FRAME_V1_STATE_ACTIVE && told->width == 400 && told->scale == 120);

	draw(drawer, told);
	CHECK(is(program, BLUE, 440, 174, 30, 36) && is(program, YELLOW, 470, 174, 100, 36));
	CHECK(is(program, GREEN, 744, 174, 96, 36));
	xdg_toplevel_set_title(red->toplevel, "Second");
	xdg_toplevel_set_app_id(red->toplevel, "org.test");
	settle(drawer);
	CHECK(strcmp(told->title, "Second") == 0 && strcmp(told->program, "org.test") == 0);

	// The next one lies in the middle together with its title. One that draws its frame itself has none.
	struct sheet *white = window_open(program, 400, 300, WHITE, "Other");
	settle(drawer);
	CHECK(is(program, WHITE, 440, 228, 400, 300) && drawer->count == 2 && told->state == 0);
	sheet_close(white);
	settle(drawer);
	CHECK(drawer->all[1].gone);
	plumora_frame_v1_destroy(drawer->all[1].frame);
	program->wants_frames = false;
	struct sheet *own = window_open(program, 400, 300, WHITE, "Own");
	CHECK(is(program, WHITE, 440, 210, 400, 300) && drawer->count == 2);
	sheet_close(own);
	program->wants_frames = true;
	sheet_close(red);
	settle(drawer);
	CHECK(told->gone && is_away(program, GROUND) && is_away(program, LINE) && is_away(program, GREEN));
	plumora_frame_v1_destroy(told->frame);
	drawer->count = 0;
	return drawer;
}

static void moved_and_resized(struct program *program, struct drawer *drawer) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	settle(drawer);
	struct told *told = &drawer->all[0];
	draw(drawer, told);
	CHECK(is(program, RED, 440, 228, 400, 300));
	hand_move(program, 640, 210);
	hand_press(program, true);
	hand_move(program, 540, 160);
	hand_press(program, false);
	CHECK(is(program, RED, 340, 178, 400, 300) && is(program, GREEN, 644, 142, 96, 36));
	// This click comes at once after it, but at another place, so both are not a double one.
	click(program, 540, 160);
	CHECK(!red->maximized && is(program, RED, 340, 178, 400, 300));

	// Some points outside of the line it can still be held.
	hand_move(program, 745, 300);
	hand_press(program, true);
	hand_move(program, 545, 300);
	hand_press(program, false);
	CHECK(is(program, RED, 340, 178, 200, 300));
	// The name gives way to the buttons.
	CHECK(is(program, GREEN, 444, 142, 96, 36) && is(program, YELLOW, 370, 142, 74, 36));
	settle(drawer);
	CHECK(told->width == 200);
	// The upper left corner. The right lower one stays.
	hand_move(program, 334, 136);
	hand_press(program, true);
	hand_move(program, 134, 86);
	hand_press(program, false);
	CHECK(is(program, RED, 140, 128, 400, 350));
	sheet_close(red);
	settle(drawer);
	plumora_frame_v1_destroy(told->frame);
	drawer->count = 0;
}

static void clicked(struct program *program, struct drawer *drawer) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	settle(drawer);
	struct told *told = &drawer->all[0];
	draw(drawer, told);

	// It fills the screen without a line, but keeps its title.
	click(program, 744 + 48, 200);
	CHECK(red->maximized && is(program, RED, 0, 36, 1280, 684) && is(program, GREEN, 1184, 0, 96, 36));
	CHECK(is_away(program, LINE));
	settle(drawer);
	CHECK(told->state == (PLUMORA_FRAME_V1_STATE_ACTIVE | PLUMORA_FRAME_V1_STATE_FILLED) && told->width == 1280);
	click(program, 1184 + 48, 0);
	CHECK(!red->maximized && is(program, RED, 440, 228, 400, 300));
	click(program, 640, 210);
	click(program, 640, 210);
	CHECK(red->maximized && is(program, RED, 0, 36, 1280, 684));
	click(program, 640, 10);
	click(program, 640, 10);
	CHECK(!red->maximized && is(program, RED, 440, 228, 400, 300));
	xdg_toplevel_set_fullscreen(red->toplevel, NULL);
	program_settle(program);
	CHECK(is(program, RED, 0, 0, 1280, 720));
	xdg_toplevel_unset_fullscreen(red->toplevel);
	program_settle(program);
	CHECK(is(program, RED, 440, 228, 400, 300));

	// The program hears of the pointer. A button that is left before the finger goes up does nothing.
	settle(drawer);
	draw(drawer, told);
	hand_move(program, 744 + 80, 200);
	settle(drawer);
	CHECK(told->button == PLUMORA_FRAME_V1_BUTTON_CLOSE && told->down == 0);
	hand_press(program, true);
	settle(drawer);
	CHECK(told->button == PLUMORA_FRAME_V1_BUTTON_CLOSE && told->down == 1);
	hand_move(program, 640, 400);
	settle(drawer);
	CHECK(told->button == PLUMORA_FRAME_V1_BUTTON_NONE && program->pointed == NULL);
	hand_press(program, false);
	CHECK(!red->closed && program->pointed == red->surface);
	click(program, 744 + 16, 200);
	CHECK(!red->active && is_away(program, RED) && is_away(program, GROUND));
	sheet_close(red);
	settle(drawer);
	plumora_frame_v1_destroy(told->frame);
	drawer->count = 0;
}

static void with_tabs(struct program *program, struct drawer *drawer) {
	const int SUPER = 64, first = 440 + LEFT + 10, second = first + TAB;
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	program->wants_frames = false;
	// One that draws its frame itself has a title of ours while it needs tabs.
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");
	program->wants_frames = true;
	settle(drawer);
	CHECK(drawer->count == 1 && drawer->all[0].tabs == 0);
	keys_press(program, SUPER, KEY_G, 0);
	settle(drawer);
	settle(drawer);
	struct told *one = &drawer->all[0], *other = &drawer->all[1];
	CHECK(drawer->count == 2 && one->tabs == 2 && one->own == 1 && other->tabs == 2 && other->own == 2);
	CHECK(strcmp(one->names[0], "Red") == 0 && strcmp(other->names[1], "Green") == 0 && other->width == 400);
	draw_tabs(drawer, one);
	draw_tabs(drawer, other);
	CHECK(is(program, GREEN, 440, 228, 400, 300) && is(program, YELLOW, 470, 192, 80, 36) && is_away(program, RED));
	xdg_toplevel_set_title(red->toplevel, "Another");
	settle(drawer);
	CHECK(strcmp(other->names[0], "Another") == 0);
	// A name that nobody can read to its end is cut between two letters. In Thai each one has three bytes.
	char long_name[3 * 200 + 1] = "";
	for (int letter = 0; letter < 200; letter++) {
		memcpy(long_name + letter * 3, "ก", 4);
	}
	xdg_toplevel_set_title(green->toplevel, long_name);
	settle(drawer);
	CHECK(other->title_length == 3 * 170 && other->tab_length == 3 * 170);

	hand_move(program, first, 210);
	settle(drawer);
	CHECK(other->tab == 1 && other->button == PLUMORA_FRAME_V1_BUTTON_NONE);
	click(program, first, 210);
	settle(drawer);
	CHECK(red->active && !green->active && is(program, RED, 440, 228, 400, 300) && is_away(program, GREEN));
	// Along the title it changes places, and further away it leaves.
	hand_press(program, true);
	hand_move(program, second, 215);
	settle(drawer);
	CHECK(one->own == 2 && other->own == 1 && is(program, RED, 440, 228, 400, 300));
	hand_move(program, second + 20, 410);
	hand_press(program, false);
	settle(drawer);
	settle(drawer);
	CHECK(red->active && is(program, RED, 440 + TAB + 20, 428, 400, 292) && one->tabs == 0);
	CHECK(other->gone && !is_away(program, GREEN));
	plumora_frame_v1_destroy(other->frame);

	// The middle button closes the one below it.
	keys_press(program, SUPER, KEY_G, 0);
	settle(drawer);
	settle(drawer);
	CHECK(drawer->count == 3 && drawer->all[2].own == 1 && one->own == 2 && one->tabs == 2);
	draw_tabs(drawer, one);
	struct shot shot = shot_screen(program);
	int box[4];
	CHECK(shot_find(&shot, YELLOW, box));
	hand_move(program, box[0] + 10, box[1] + 10);
	zwlr_virtual_pointer_v1_button(program->hand, 0, BTN_MIDDLE, WL_POINTER_BUTTON_STATE_PRESSED);
	zwlr_virtual_pointer_v1_frame(program->hand);
	zwlr_virtual_pointer_v1_button(program->hand, 0, BTN_MIDDLE, WL_POINTER_BUTTON_STATE_RELEASED);
	zwlr_virtual_pointer_v1_frame(program->hand);
	settle(drawer);
	CHECK(green->closed && !red->closed);
	sheet_close(green);
	sheet_close(red);
	settle(drawer);
	plumora_frame_v1_destroy(one->frame);
	plumora_frame_v1_destroy(drawer->all[2].frame);
	drawer->count = 0;
}

// What was drawn stays, and works, until another program goes on.
static void crashed(struct program *program, struct drawer *drawer) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	settle(drawer);
	draw(drawer, &drawer->all[0]);
	wl_display_disconnect(drawer->program->display);
	free(drawer->program);
	free(drawer);
	program_settle(program);
	CHECK(is(program, BLUE, 440, 192, 30, 36) && is(program, GREEN, 744, 192, 96, 36));
	hand_move(program, 640, 210);
	hand_press(program, true);
	hand_move(program, 540, 160);
	hand_press(program, false);
	CHECK(is(program, GREEN, 644, 142, 96, 36));
	click(program, 644 + 80, 150);
	CHECK(red->closed);
	struct sheet *white = window_open(program, 200, 200, WHITE, "White");
	CHECK(!is_away(program, GROUND));

	drawer = start_drawer(program);
	CHECK(drawer->count == 2 && drawer->all[0].width + drawer->all[1].width == 600);
	draw(drawer, &drawer->all[0]);
	draw(drawer, &drawer->all[1]);
	// Another height takes the old pictures away, which do not fit any more.
	plumora_frames_v1_set_style(drawer->frames, 20, GROUND & 0xffffff, LINE & 0xffffff);
	settle(drawer);
	CHECK(is_away(program, GREEN) && is_away(program, BLUE) && !is_away(program, GROUND));
	sheet_close(white);
	sheet_close(red);
	wl_display_disconnect(drawer->program->display);
	free(drawer->program);
	free(drawer);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	program->wants_frames = true;
	struct drawer *drawer = put_together(program);
	moved_and_resized(program, drawer);
	clicked(program, drawer);
	with_tabs(program, drawer);
	crashed(program, drawer);
	program_end(program);
	return EXIT_SUCCESS;
}
