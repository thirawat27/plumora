// Workspaces, with the keys and as a bar sees them: spaces <plumora-wm>
#include <linux/input-event-codes.h>
#include <signal.h>
#include <string.h>

#include "ext-workspace-v1-client.h"
#include "program.h"
#include "xdg-shell-client.h"

#define MOST 64

enum {
	RED = 0xffff0000,
	BLUE = 0xff0000ff,
	GREEN = 0xff00ff00,
	WHITE = 0xffffffff,
	SHIFT = 1,
	CTRL = 4,
	SUPER = 64,
};

static bool is_seen(struct program *program, uint32_t color) {
	int box[4];
	struct shot shot = shot_screen(program);
	return shot_find(&shot, color, box);
}

static bool is_at(struct program *program, uint32_t color, int left, int top) {
	int box[4] = {0};
	struct shot shot = shot_screen(program);
	if (shot_find(&shot, color, box) && box[0] == left && box[1] == top) {
		return true;
	}
	fprintf(stderr, "it is at %d,%d\n", box[0], box[1]);
	return false;
}

static void super(struct program *program, uint32_t others, uint32_t key) {
	keys_press(program, SUPER | others, key, 0);
}

// What a bar knows

struct seen {
	struct ext_workspace_handle_v1 *handle; // NULL when it is gone
	struct ext_workspace_group_handle_v1 *group;
	char name[32];
	uint32_t state;
	uint32_t at;
};

static struct {
	struct ext_workspace_manager_v1 *manager;
	struct ext_workspace_group_handle_v1 *groups[MOST];
	struct seen all[MOST];
	int count, group_count;
	unsigned done;
} bar;

static struct seen *find(struct ext_workspace_handle_v1 *handle) {
	for (int at = 0; at < bar.count; at++) {
		if (bar.all[at].handle == handle) {
			return &bar.all[at];
		}
	}
	CHECK(false);
	return NULL;
}

static void on_id(void *data, struct ext_workspace_handle_v1 *handle, const char *id) {
}
static void on_name(void *data, struct ext_workspace_handle_v1 *handle, const char *name) {
	snprintf(find(handle)->name, sizeof(find(handle)->name), "%s", name);
}
static void on_coordinates(void *data, struct ext_workspace_handle_v1 *handle, struct wl_array *numbers) {
	CHECK(numbers->size == sizeof(uint32_t));
	memcpy(&find(handle)->at, numbers->data, sizeof(uint32_t));
}
static void on_state(void *data, struct ext_workspace_handle_v1 *handle, uint32_t state) {
	find(handle)->state = state;
}
static void on_can(void *data, struct ext_workspace_handle_v1 *handle, uint32_t can) {
}
static void on_removed(void *data, struct ext_workspace_handle_v1 *handle) {
	struct seen *gone = find(handle);
	*gone = bar.all[--bar.count];
	ext_workspace_handle_v1_destroy(handle);
}
static const struct ext_workspace_handle_v1_listener space_listener = {
	.id = on_id,
	.name = on_name,
	.coordinates = on_coordinates,
	.state = on_state,
	.capabilities = on_can,
	.removed = on_removed,
};

static void on_group_can(void *data, struct ext_workspace_group_handle_v1 *group, uint32_t can) {
}
static void on_group_output(void *data, struct ext_workspace_group_handle_v1 *group, struct wl_output *output) {
}
static void on_enter(void *data, struct ext_workspace_group_handle_v1 *group, struct ext_workspace_handle_v1 *space) {
	find(space)->group = group;
}
static void on_leave(void *data, struct ext_workspace_group_handle_v1 *group, struct ext_workspace_handle_v1 *space) {
	find(space)->group = NULL;
}
static void on_group_removed(void *data, struct ext_workspace_group_handle_v1 *group) {
	for (int at = 0; at < bar.group_count; at++) {
		if (bar.groups[at] == group) {
			bar.groups[at] = bar.groups[--bar.group_count];
		}
	}
	ext_workspace_group_handle_v1_destroy(group);
}
static const struct ext_workspace_group_handle_v1_listener group_listener = {
	.capabilities = on_group_can,
	.output_enter = on_group_output,
	.output_leave = on_group_output,
	.workspace_enter = on_enter,
	.workspace_leave = on_leave,
	.removed = on_group_removed,
};

static void on_group(void *data, struct ext_workspace_manager_v1 *manager, struct ext_workspace_group_handle_v1 *group) {
	CHECK(bar.group_count < MOST);
	bar.groups[bar.group_count++] = group;
	ext_workspace_group_handle_v1_add_listener(group, &group_listener, NULL);
}
static void on_space(void *data, struct ext_workspace_manager_v1 *manager, struct ext_workspace_handle_v1 *space) {
	CHECK(bar.count < MOST);
	bar.all[bar.count++] = (struct seen){.handle = space};
	ext_workspace_handle_v1_add_listener(space, &space_listener, NULL);
}
static void on_done(void *data, struct ext_workspace_manager_v1 *manager) {
	bar.done++;
}
static void on_finished(void *data, struct ext_workspace_manager_v1 *manager) {
}
static const struct ext_workspace_manager_v1_listener manager_listener = {
	.workspace_group = on_group,
	.workspace = on_space,
	.done = on_done,
	.finished = on_finished,
};

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *kind, uint32_t version) {
	if (strcmp(kind, ext_workspace_manager_v1_interface.name) == 0) {
		bar.manager = wl_registry_bind(registry, name, &ext_workspace_manager_v1_interface, 1);
		ext_workspace_manager_v1_add_listener(bar.manager, &manager_listener, NULL);
	}
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}
static const struct wl_registry_listener registry_listener = {
	.global = on_global,
	.global_remove = on_global_remove,
};

static struct seen *numbered(int group, uint32_t number) {
	for (int at = 0; at < bar.count; at++) {
		if (bar.all[at].group == bar.groups[group] && bar.all[at].at == number - 1) {
			return &bar.all[at];
		}
	}
	return NULL;
}

// Which one the first screen shows, or 0 when it is not exactly one.
static uint32_t shown(int group) {
	uint32_t number = 0;
	for (int at = 0; at < bar.count; at++) {
		if (bar.all[at].group == bar.groups[group] && bar.all[at].state == EXT_WORKSPACE_HANDLE_V1_STATE_ACTIVE) {
			if (number != 0) {
				return 0;
			}
			number = bar.all[at].at + 1;
		}
	}
	return number;
}

static void commit(struct program *program) {
	ext_workspace_manager_v1_commit(bar.manager);
	program_settle(program);
}

static void with_keys(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");
	super(program, 0, KEY_2);
	CHECK(shown(0) == 2 && !is_seen(program, RED) && !is_seen(program, GREEN));
	CHECK(program->typed == NULL && !red->active && !green->active);
	// Alt+Tab stays here.
	keys_alt(program, KEY_TAB);
	CHECK(shown(0) == 2 && program->typed == NULL);
	struct sheet *white = window_open(program, 400, 300, WHITE, "White");
	CHECK(white->active && is_at(program, WHITE, 440, 210));
	super(program, 0, KEY_1);
	CHECK(green->active && !white->active && is_seen(program, RED) && !is_seen(program, WHITE));

	// The window comes along, and the other one stays.
	super(program, SHIFT, KEY_2);
	CHECK(shown(0) == 2 && green->active && is_seen(program, GREEN) && !is_seen(program, RED));
	super(program, CTRL, KEY_LEFT);
	CHECK(shown(0) == 1 && red->active);
	super(program, CTRL, KEY_LEFT);
	CHECK(shown(0) == 4 && program->typed == NULL);
	super(program, CTRL, KEY_RIGHT);
	CHECK(shown(0) == 1);
	super(program, CTRL | SHIFT, KEY_RIGHT);
	CHECK(shown(0) == 2 && red->active);
	super(program, CTRL | SHIFT, KEY_LEFT);
	CHECK(shown(0) == 1 && red->active && !is_seen(program, GREEN));
	// There is no such workspace.
	super(program, 0, KEY_9);
	CHECK(shown(0) == 1);

	// The desktop is only shown here.
	super(program, 0, KEY_D);
	CHECK(!is_seen(program, RED));
	super(program, 0, KEY_2);
	CHECK(is_seen(program, GREEN) && is_seen(program, WHITE));
	super(program, 0, KEY_1);
	super(program, 0, KEY_D);
	CHECK(is_seen(program, RED) && red->active);

	// A window that is dragged comes along.
	hand_move(program, 640, 400);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	super(program, 0, KEY_3);
	CHECK(shown(0) == 3 && red->active && is_seen(program, RED));
	hand_press(program, false);
	super(program, 0, KEY_1);
	CHECK(!is_seen(program, RED));
	sheet_close(red);
	sheet_close(green);
	sheet_close(white);
}

static void more_and_fewer(struct program *program) {
	CHECK(bar.count == 4 && bar.group_count == 1 && strcmp(numbered(0, 3)->name, "3") == 0);
	super(program, CTRL, KEY_D);
	CHECK(bar.count == 5 && shown(0) == 5);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	super(program, CTRL, KEY_F4);
	CHECK(bar.count == 4 && shown(0) == 4 && red->active && is_seen(program, RED));
	sheet_close(red);
	super(program, CTRL, KEY_F4);
	super(program, CTRL, KEY_F4);
	super(program, CTRL, KEY_F4);
	CHECK(bar.count == 1 && shown(0) == 1);
	super(program, CTRL, KEY_F4);
	CHECK(bar.count == 1 && shown(0) == 1);

	ext_workspace_group_handle_v1_create_workspace(bar.groups[0], "งาน");
	ext_workspace_group_handle_v1_create_workspace(bar.groups[0], "Home");
	CHECK(bar.count == 1);
	commit(program);
	CHECK(bar.count == 3 && shown(0) == 1 && strcmp(numbered(0, 2)->name, "งาน") == 0);
	ext_workspace_handle_v1_activate(numbered(0, 3)->handle);
	commit(program);
	CHECK(shown(0) == 3);
	// The others close up. A name stays, and a number changes.
	ext_workspace_handle_v1_remove(numbered(0, 1)->handle);
	commit(program);
	CHECK(bar.count == 2 && shown(0) == 2 && strcmp(numbered(0, 1)->name, "งาน") == 0);
	ext_workspace_handle_v1_remove(numbered(0, 1)->handle);
	ext_workspace_handle_v1_remove(numbered(0, 2)->handle);
	commit(program);
	CHECK(bar.count == 1 && shown(0) == 1);
	for (int times = 0; times < 100; times++) {
		ext_workspace_group_handle_v1_create_workspace(bar.groups[0], "One of many");
	}
	commit(program);
	CHECK(bar.count == 32);
	while (bar.count > 4) {
		ext_workspace_handle_v1_remove(numbered(0, 4)->handle);
		commit(program);
	}
}

// Each screen has its own ones, and a window comes back to its screen and its workspace.
static void on_two_screens(struct program *program) {
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(bar.group_count == 2 && bar.count == 8);
	super(program, 0, KEY_2);
	super(program, 0, KEY_1);
	// Both screens together are as wide as the hand reaches.
	hand_move(program, 320, 300);
	hand_press(program, true);
	xdg_toplevel_move(red->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 960, 300);
	hand_press(program, false);
	CHECK(!is_seen(program, RED) && red->active);
	// Now the other screen is the one that is used.
	super(program, SHIFT, KEY_3);
	CHECK(shown(0) == 1 && shown(1) == 3 && red->active);
	struct sheet *green = window_open(program, 400, 300, GREEN, "Green");
	super(program, 0, KEY_2);
	CHECK(shown(1) == 2 && !green->active);
	super(program, 0, KEY_3);
	CHECK(green->active);

	// The number stays the same when the screen goes. The window that is used can be seen.
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	program_settle(program);
	CHECK(bar.group_count == 1 && bar.count == 4 && shown(0) == 3);
	CHECK(green->active && is_seen(program, GREEN) && is_seen(program, RED));
	super(program, 0, KEY_1);
	CHECK(!is_seen(program, RED));

	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(bar.group_count == 2 && shown(0) == 1 && shown(1) == 3);
	super(program, 0, KEY_3);
	CHECK(!is_seen(program, RED) && !is_seen(program, GREEN));
	super(program, 0, KEY_1);

	// All screens go for a while, as when they save power. Whatever was seen is seen again, where it was.
	struct sheet *white = window_open(program, 300, 200, WHITE, "White");
	hand_move(program, 320, 300);
	hand_press(program, true);
	xdg_toplevel_move(white->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 370, 340);
	hand_press(program, false);
	CHECK(is_at(program, WHITE, 590, 300));
	super(program, SHIFT, KEY_4);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(program->output == NULL && bar.group_count == 0 && bar.count == 0);
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(shown(0) == 4 && is_at(program, WHITE, 590, 300) && white->active);
	CHECK(!is_seen(program, RED));
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(shown(0) == 4 && shown(1) == 3);
	super(program, 0, KEY_3);
	CHECK(!is_seen(program, RED) && !is_seen(program, GREEN));

	// A screen keeps its workspaces and their names.
	ext_workspace_group_handle_v1_create_workspace(bar.groups[1], "Kept");
	commit(program);
	CHECK(bar.count == 9);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(bar.count == 4);
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	CHECK(bar.count == 9 && strcmp(numbered(1, 5)->name, "Kept") == 0);

	// A window that was hidden is shown when its screen goes, because its number is seen on the other one. There it still
	// reaches over the edge to where the screen that goes was.
	struct sheet *blue = window_open(program, 400, 300, BLUE, "Blue");
	super(program, 0, KEY_O);
	CHECK(!is_seen(program, BLUE) && blue->active);
	hand_move(program, 900, 300);
	hand_press(program, true);
	xdg_toplevel_move(blue->toplevel, program->seat, program->serial);
	program_settle(program);
	hand_move(program, 1180, 300);
	hand_press(program, false);
	super(program, 0, KEY_1);
	CHECK(shown(0) == 3 && shown(1) == 1);
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	CHECK(shown(0) == 3 && is_at(program, BLUE, 1000, 210));
	sheet_close(blue);
	sheet_close(white);
	sheet_close(green);
	sheet_close(red);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct wl_registry *registry = wl_display_get_registry(program->display);
	wl_registry_add_listener(registry, &registry_listener, NULL);
	program_settle(program);
	CHECK(bar.manager != NULL && bar.done > 0);
	CHECK(bar.count == 4 && bar.group_count == 1 && shown(0) == 1);
	with_keys(program);
	more_and_fewer(program);
	on_two_screens(program);
	program_end(program);
	return EXIT_SUCCESS;
}
