// Screens as the settings arrange them: setup <plumora-wm>
#include <signal.h>
#include <string.h>

#include "program.h"
#include "wlr-output-management-unstable-v1-client.h"
#include "xdg-shell-client.h"

#define RED 0xffff0000
#define GREEN 0xff00ff00
#define MOST 8

struct head {
	struct zwlr_output_head_v1 *head; // NULL when it is gone
	char name[32];
	bool on;
	int x, y, turned;
	double scale;
};

static struct {
	struct zwlr_output_manager_v1 *manager;
	uint32_t serial;
	struct head all[MOST];
	int answer; // 1 when it was done, and -1 when it was not
} known;

static void on_name(void *data, struct zwlr_output_head_v1 *head, const char *name) {
	struct head *own = data;
	snprintf(own->name, sizeof(own->name), "%s", name);
}
static void on_text(void *data, struct zwlr_output_head_v1 *head, const char *text) {
}
static void on_size(void *data, struct zwlr_output_head_v1 *head, int32_t width, int32_t height) {
}
static void on_mode(void *data, struct zwlr_output_head_v1 *head, struct zwlr_output_mode_v1 *mode) {
}
static void on_enabled(void *data, struct zwlr_output_head_v1 *head, int32_t on) {
	((struct head *)data)->on = on != 0;
}
static void on_position(void *data, struct zwlr_output_head_v1 *head, int32_t x, int32_t y) {
	((struct head *)data)->x = x;
	((struct head *)data)->y = y;
}
static void on_transform(void *data, struct zwlr_output_head_v1 *head, int32_t transform) {
	((struct head *)data)->turned = transform;
}
static void on_scale(void *data, struct zwlr_output_head_v1 *head, wl_fixed_t scale) {
	((struct head *)data)->scale = wl_fixed_to_double(scale);
}
static void on_head_finished(void *data, struct zwlr_output_head_v1 *head) {
	zwlr_output_head_v1_destroy(head);
	*(struct head *)data = (struct head){0};
}
static void on_adaptive(void *data, struct zwlr_output_head_v1 *head, uint32_t state) {
}
static const struct zwlr_output_head_v1_listener head_listener = {
	.name = on_name,
	.description = on_text,
	.physical_size = on_size,
	.mode = on_mode,
	.enabled = on_enabled,
	.current_mode = on_mode,
	.position = on_position,
	.transform = on_transform,
	.scale = on_scale,
	.finished = on_head_finished,
	.make = on_text,
	.model = on_text,
	.serial_number = on_text,
	.adaptive_sync = on_adaptive,
};

static void on_head(void *data, struct zwlr_output_manager_v1 *manager, struct zwlr_output_head_v1 *head) {
	int at = 0;
	while (known.all[at].head != NULL) {
		CHECK(++at < MOST);
	}
	known.all[at].head = head;
	zwlr_output_head_v1_add_listener(head, &head_listener, &known.all[at]);
}
static void on_done(void *data, struct zwlr_output_manager_v1 *manager, uint32_t serial) {
	known.serial = serial;
}
static void on_finished(void *data, struct zwlr_output_manager_v1 *manager) {
}
static const struct zwlr_output_manager_v1_listener manager_listener = {
	.head = on_head,
	.done = on_done,
	.finished = on_finished,
};

static void on_succeeded(void *data, struct zwlr_output_configuration_v1 *all) {
	known.answer = 1;
}
static void on_failed(void *data, struct zwlr_output_configuration_v1 *all) {
	known.answer = -1;
}
static const struct zwlr_output_configuration_v1_listener answer_listener = {
	.succeeded = on_succeeded,
	.failed = on_failed,
	.cancelled = on_failed,
};

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *kind, uint32_t version) {
	if (strcmp(kind, zwlr_output_manager_v1_interface.name) == 0) {
		known.manager = wl_registry_bind(registry, name, &zwlr_output_manager_v1_interface, 4);
		zwlr_output_manager_v1_add_listener(known.manager, &manager_listener, NULL);
	}
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}
static const struct wl_registry_listener registry_listener = {
	.global = on_global,
	.global_remove = on_global_remove,
};

static struct head *named(const char *name) {
	for (int at = 0; at < MOST; at++) {
		if (known.all[at].head != NULL && strcmp(known.all[at].name, name) == 0) {
			return &known.all[at];
		}
	}
	return NULL;
}

struct wish {
	const char *name;
	bool on;
	int x, y, width, height, turned;
	double scale;
};

static bool ask(struct program *program, const struct wish *wishes, int count, bool only_test) {
	struct zwlr_output_configuration_v1 *all = zwlr_output_manager_v1_create_configuration(known.manager, known.serial);
	zwlr_output_configuration_v1_add_listener(all, &answer_listener, NULL);
	for (int at = 0; at < count; at++) {
		const struct wish *wish = &wishes[at];
		if (!wish->on) {
			zwlr_output_configuration_v1_disable_head(all, named(wish->name)->head);
			continue;
		}
		struct zwlr_output_configuration_head_v1 *head =
			zwlr_output_configuration_v1_enable_head(all, named(wish->name)->head);
		zwlr_output_configuration_head_v1_set_position(head, wish->x, wish->y);
		zwlr_output_configuration_head_v1_set_custom_mode(head, wish->width, wish->height, 0);
		zwlr_output_configuration_head_v1_set_scale(head, wl_fixed_from_double(wish->scale));
		zwlr_output_configuration_head_v1_set_transform(head, wish->turned);
		zwlr_output_configuration_head_v1_destroy(head);
	}
	known.answer = 0;
	if (only_test) {
		zwlr_output_configuration_v1_test(all);
	} else {
		zwlr_output_configuration_v1_apply(all);
	}
	program_settle(program);
	CHECK(known.answer != 0);
	zwlr_output_configuration_v1_destroy(all);
	return known.answer == 1;
}

static bool is_at(struct program *program, int left, int top, int width, int height) {
	struct shot shot = shot_screen(program);
	int box[4] = {0, 0, -1, -1};
	shot_find(&shot, RED, box);
	if (box[0] == left && box[1] == top && box[2] - box[0] + 1 == width && box[3] - box[1] + 1 == height) {
		return true;
	}
	fprintf(stderr, "it is %dx%d at %d,%d\n", box[2] - box[0] + 1, box[3] - box[1] + 1, box[0], box[1]);
	return false;
}

static void one_screen(struct program *program, struct sheet *red) {
	const struct head *first = named("HEADLESS-1");
	CHECK(first != NULL && first->on && first->x == 0 && first->y == 0 && first->scale == 1 && first->turned == 0);

	// A test changes nothing.
	struct wish wish = {"HEADLESS-1", true, 0, 0, 1600, 1000, 0, 2};
	CHECK(ask(program, &wish, 1, true) && first->scale == 1);
	CHECK(ask(program, &wish, 1, false) && first->scale == 2);
	CHECK(red->width == 800 && red->height == 500 && is_at(program, 0, 0, 1600, 1000));
	wish = (struct wish){"HEADLESS-1", true, 0, 0, 1280, 720, 1, 1};
	CHECK(ask(program, &wish, 1, false) && first->turned == 1);
	CHECK(red->width == 720 && red->height == 1280);
	// Nobody could see how to turn it on again, or read anything.
	wish.on = false;
	CHECK(!ask(program, &wish, 1, true) && !ask(program, &wish, 1, false) && first->on);
	wish = (struct wish){"HEADLESS-1", true, 0, 0, 1280, 720, 0, 0.1};
	CHECK(!ask(program, &wish, 1, false) && first->scale == 1 && first->turned == 1);
	wish.scale = 1;
	CHECK(ask(program, &wish, 1, false) && first->turned == 0 && is_at(program, 0, 0, 1280, 720));
}

// The corners of a window are round on every screen, in dots of the screen.
static void corners(struct program *program) {
	program->wants_frames = true;
	struct sheet *green = NULL;
	const struct {
		int turned, radius;
		double scale;
	} tries[] = {{0, 12, 1}, {0, 24, 2}, {1, 12, 1}, {3, 24, 2}, {0, 18, 1.5}, {0, 15, 1.25}};
	for (size_t at = 0; at < sizeof(tries) / sizeof(tries[0]); at++) {
		struct wish wish = {"HEADLESS-1", true, 0, 0, 1280, 800, tries[at].turned, tries[at].scale};
		CHECK(ask(program, &wish, 1, false));
		if (green != NULL) {
			sheet_close(green);
		}
		green = window_open(program, 400, 300, GREEN, "Green");
		struct shot shot = shot_screen(program);
		int box[4];
		CHECK(green->framed && shot_find(&shot, GREEN, box) && shot_is_round(&shot, GREEN, box, tries[at].radius));
	}
	// One that fills the screen has none.
	xdg_toplevel_set_maximized(green->toplevel);
	struct wish wish = {"HEADLESS-1", true, 0, 0, 1280, 720, 0, 1};
	CHECK(ask(program, &wish, 1, false));
	struct shot shot = shot_screen(program);
	CHECK(shot_is_round(&shot, GREEN, (int[]){0, 0, 1279, 719}, 0));
	sheet_close(green);
	program->wants_frames = false;
}

static void two_screens(struct program *program, struct sheet *red) {
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(named("HEADLESS-2") != NULL && named("HEADLESS-2")->x == 1280);
	// The second one goes to the left.
	const struct wish left[] = {
		{"HEADLESS-1", true, 1000, 0, 1280, 720, 0, 1},
		{"HEADLESS-2", true, 0, 0, 1000, 600, 0, 1},
	};
	CHECK(ask(program, left, 2, false));
	CHECK(named("HEADLESS-1")->x == 1000 && named("HEADLESS-2")->x == 0 && is_at(program, 0, 0, 1280, 720));

	// The window goes to the other one while its own one is off.
	struct wish off[] = {left[0], left[1]};
	off[0].on = false;
	CHECK(ask(program, off, 2, false));
	CHECK(!named("HEADLESS-1")->on && red->width == 1000 && red->height == 600);
	CHECK(ask(program, left, 2, false));
	CHECK(named("HEADLESS-1")->on && red->width == 1280 && red->height == 720 && is_at(program, 0, 0, 1280, 720));

	// One that was pulled out comes back as it was.
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(named("HEADLESS-1") != NULL && named("HEADLESS-2") == NULL);
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(named("HEADLESS-2")->x == 0 && named("HEADLESS-2")->on && named("HEADLESS-1")->x == 1000);

	// The last one that is on is pulled out, and the one that was off goes on.
	CHECK(ask(program, off, 2, false) && !named("HEADLESS-1")->on);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(named("HEADLESS-2") == NULL && named("HEADLESS-1")->on && red->width == 1280 && red->height == 720);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct wl_registry *registry = wl_display_get_registry(program->display);
	wl_registry_add_listener(registry, &registry_listener, NULL);
	program_settle(program);
	CHECK(known.manager != NULL);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	xdg_toplevel_set_maximized(red->toplevel);
	program_settle(program);
	one_screen(program, red);
	corners(program);
	two_screens(program, red);
	program_end(program);
	return EXIT_SUCCESS;
}
