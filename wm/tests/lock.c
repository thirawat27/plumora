// A program locks the screens, and nothing else is seen or typed into until it unlocks them: lock <luminus>
#include <linux/input-event-codes.h>
#include <signal.h>
#include <string.h>

#include "ext-session-lock-v1-client.h"
#include "finger.h"
#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
	BLUE = 0xff0000ff,
	WHITE = 0xffffffff,
	SUPER = 64,
};

struct locker {
	struct program *program;
	struct ext_session_lock_manager_v1 *manager;
	struct wl_output *outputs[2];
	int count;
	struct ext_session_lock_v1 *lock;
	bool locked, finished;
};

// One screen of it
struct cover {
	struct sheet sheet;
	struct ext_session_lock_surface_v1 *role;
};

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
	struct locker *locker = data;
	if (strcmp(interface, ext_session_lock_manager_v1_interface.name) == 0) {
		locker->manager = wl_registry_bind(registry, name, &ext_session_lock_manager_v1_interface, 1);
	} else if (strcmp(interface, wl_output_interface.name) == 0 && locker->count < 2) {
		locker->outputs[locker->count++] = wl_registry_bind(registry, name, &wl_output_interface, 1);
	}
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}
static const struct wl_registry_listener registry_listener = {.global = on_global, .global_remove = on_global_remove};

static void on_locked(void *data, struct ext_session_lock_v1 *lock) {
	((struct locker *)data)->locked = true;
}
static void on_finished(void *data, struct ext_session_lock_v1 *lock) {
	((struct locker *)data)->finished = true;
}
static const struct ext_session_lock_v1_listener lock_listener = {.locked = on_locked, .finished = on_finished};

static void on_configure(void *data, struct ext_session_lock_surface_v1 *role, uint32_t serial, uint32_t width,
		uint32_t height) {
	struct cover *cover = data;
	ext_session_lock_surface_v1_ack_configure(role, serial);
	cover->sheet.width = (int)width;
	cover->sheet.height = (int)height;
	sheet_paint(&cover->sheet);
}
static const struct ext_session_lock_surface_v1_listener cover_listener = {.configure = on_configure};

static struct locker lock(struct program *first) {
	struct locker locker = {.program = program_join(first)};
	struct locker *kept = malloc(sizeof(*kept)); // What it hears comes later, too.
	CHECK(kept != NULL);
	*kept = locker;
	wl_registry_add_listener(wl_display_get_registry(kept->program->display), &registry_listener, kept);
	program_settle(kept->program);
	CHECK(kept->manager != NULL && kept->count > 0);
	kept->lock = ext_session_lock_manager_v1_lock(kept->manager);
	ext_session_lock_v1_add_listener(kept->lock, &lock_listener, kept);
	for (int turn = 0; turn < 20 && !kept->locked && !kept->finished; turn++) {
		program_settle(kept->program);
	}
	return *kept;
}

static struct cover *cover(struct locker *locker, int output, uint32_t color) {
	struct cover *cover = calloc(1, sizeof(*cover));
	CHECK(cover != NULL);
	cover->sheet.program = locker->program;
	cover->sheet.color = color;
	cover->sheet.surface = wl_compositor_create_surface(locker->program->compositor);
	cover->role = ext_session_lock_v1_get_lock_surface(locker->lock, cover->sheet.surface, locker->outputs[output]);
	ext_session_lock_surface_v1_add_listener(cover->role, &cover_listener, cover);
	program_settle(locker->program);
	program_settle(locker->program);
	return cover;
}

static void unlock(struct locker *locker) {
	ext_session_lock_v1_unlock_and_destroy(locker->lock);
	program_settle(locker->program);
}

// The whole screen has this one color.
static bool is_all(struct program *program, uint32_t color) {
	const struct shot shot = shot_screen(program);
	for (int y = 0; y < shot.height; y += 5) {
		for (int x = 0; x < shot.width; x += 5) {
			if ((shot_dot(&shot, x, y) & 0xffffff) != (color & 0xffffff)) {
				fprintf(stderr, "%08x at %d,%d\n", shot_dot(&shot, x, y), x, y);
				return false;
			}
		}
	}
	return true;
}

static bool is_seen(struct program *program, uint32_t color) {
	int box[4];
	const struct shot shot = shot_screen(program);
	return shot_find(&shot, color, box);
}

// Whether this program hears nothing of what somebody types and clicks.
static bool is_deaf(struct program *program) {
	const unsigned keys = program->keys_heard, clicks = program->clicks;
	keys_press(program, 0, KEY_A, 0);
	hand_move(program, 600, 340);
	hand_move(program, 640, 360);
	hand_press(program, true);
	hand_press(program, false);
	program_settle(program);
	return program->keys_heard == keys && program->clicks == clicks && program->typed == NULL &&
		program->pointed == NULL;
}

static void popup_opens(struct sheet *window) {
	struct program *program = window->program;
	struct xdg_positioner *place = xdg_wm_base_create_positioner(program->shell);
	xdg_positioner_set_size(place, 50, 50);
	xdg_positioner_set_anchor_rect(place, 0, 0, 1, 1);
	struct wl_surface *surface = wl_compositor_create_surface(program->compositor);
	struct xdg_popup *popup = xdg_surface_get_popup(xdg_wm_base_get_xdg_surface(program->shell, surface), window->xdg, place);
	xdg_popup_grab(popup, program->seat, program->serial);
	wl_surface_commit(surface);
	program_settle(program);
}

// Neither does a button that moves windows, nor a swipe that began before.
static void nothing_moves(struct program *program) {
	struct fingers *fingers = fingers_start(program, false);
	int before[4], after[4];
	struct shot shot = shot_screen(program);
	CHECK(shot_find(&shot, RED, before));
	hand_move(program, 640, 360);
	fingers_begin(program, fingers, 3);
	fingers_go(program, fingers, -200, 0);
	struct locker locker = lock(program);
	CHECK(locker.locked);
	fingers_go(program, fingers, -200, 0);
	CHECK(is_all(program, 0));
	fingers_end(program, fingers, false);
	fingers_swipe(program, fingers, 3, -300, 0);
	zwp_virtual_keyboard_v1_modifiers(program->keys, SUPER, 0, 0, 0);
	hand_press(program, true);
	hand_move(program, 700, 400);
	hand_press(program, false);
	zwp_virtual_keyboard_v1_modifiers(program->keys, 0, 0, 0, 0);
	unlock(&locker);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(shot_find(&shot, RED, after) && memcmp(before, after, sizeof(before)) == 0);
}

static void nothing_gets_through(struct program *program, struct sheet *red) {
	struct locker locker = lock(program);
	CHECK(locker.locked && !locker.finished);
	// Before it shows anything there is only black.
	CHECK(is_all(program, 0) && is_deaf(program));
	struct cover *green = cover(&locker, 0, GREEN);
	CHECK(is_all(program, GREEN) && is_deaf(program));
	program_settle(locker.program);
	CHECK(locker.program->typed == green->sheet.surface && locker.program->pointed == green->sheet.surface);
	CHECK(locker.program->keys_heard > 0 && locker.program->clicks > 0);

	// What opens meanwhile waits, whatever it wants.
	struct sheet *blue = window_open(program, 400, 300, BLUE, "Blue");
	struct sheet *white = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, 0, 100, 100, 0, WHITE);
	zwlr_layer_surface_v1_set_keyboard_interactivity(white->layer, 1);
	wl_surface_commit(white->surface);
	popup_opens(blue);
	program_settle(program);
	CHECK(is_all(program, GREEN) && is_deaf(program));
	program_settle(locker.program);
	CHECK(locker.program->typed == green->sheet.surface);
	// No shortcut does anything.
	keys_press(program, 8, KEY_F4, 0);
	keys_press(program, SUPER, KEY_D, 0);
	program_settle(program);
	CHECK(!blue->closed && !red->closed);

	// A second program hears that it is not the one.
	struct locker other = lock(program);
	CHECK(other.finished && !other.locked && is_all(program, GREEN));

	unlock(&locker);
	program_settle(program);
	CHECK(is_seen(program, BLUE) && is_seen(program, WHITE) && !is_seen(program, GREEN));
	CHECK(program->typed == white->surface);
	sheet_close(white);
	CHECK(program->typed == blue->surface);
	sheet_close(blue);
	CHECK(program->typed == red->surface && is_seen(program, RED));
}

// Somebody could look at everything if a mistake in this program were enough.
static void it_breaks(struct program *program, struct sheet *red) {
	struct locker locker = lock(program);
	cover(&locker, 0, GREEN);
	CHECK(is_all(program, GREEN));
	wl_display_disconnect(locker.program->display);
	program_settle(program);
	program_settle(program);
	CHECK(is_all(program, 0) && is_deaf(program));
	struct locker next = lock(program);
	CHECK(next.locked);
	// A menu that opens before anything is shown would keep the keyboard for its program.
	popup_opens(red);
	const struct cover *blue = cover(&next, 0, BLUE);
	CHECK(next.program->typed == blue->sheet.surface);
	CHECK(is_all(program, BLUE) && is_deaf(program));
	unlock(&next);
	program_settle(program);
	CHECK(is_seen(program, RED) && program->typed == red->surface);
}

static void screens_come_and_go(struct program *program, struct sheet *red) {
	CHECK(kill(program->manager, SIGUSR1) == 0);
	program_settle(program);
	struct locker locker = lock(program);
	CHECK(locker.locked && locker.count == 2);
	struct cover *covers[] = {cover(&locker, 0, GREEN), cover(&locker, 1, GREEN)};
	CHECK(covers[0]->sheet.width == 1280 && covers[1]->sheet.width == 1280 && is_all(program, GREEN));
	CHECK(kill(program->manager, SIGUSR2) == 0);
	program_settle(program);
	program_settle(locker.program);
	CHECK(is_all(program, GREEN) && is_deaf(program));
	program_settle(locker.program);
	CHECK(locker.program->typed == covers[0]->sheet.surface || locker.program->typed == covers[1]->sheet.surface);
	unlock(&locker);
	program_settle(program);
	CHECK(is_seen(program, RED) && program->typed == red->surface);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	nothing_gets_through(program, red);
	nothing_moves(program);
	it_breaks(program, red);
	screens_come_and_go(program, red);
	// It also ends while the screens are locked.
	lock(program);
	program_end(program);
	return EXIT_SUCCESS;
}
