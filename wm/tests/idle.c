// Nobody is there, a film plays, and the screens are switched off: idle <luminus>
#include <linux/input-event-codes.h>
#include <string.h>
#include <time.h>

#include "ext-idle-notify-v1-client.h"
#include "idle-inhibit-unstable-v1-client.h"
#include "program.h"
#include "wlr-output-power-management-unstable-v1-client.h"
#include "xdg-shell-client.h"

#define RED 0xffff0000

static struct ext_idle_notifier_v1 *notifier;
static struct zwp_idle_inhibit_manager_v1 *films;
static struct zwlr_output_power_manager_v1 *powers;
static bool idle;
static enum zwlr_output_power_v1_mode mode = ZWLR_OUTPUT_POWER_V1_MODE_ON;

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
	if (strcmp(interface, ext_idle_notifier_v1_interface.name) == 0) {
		notifier = wl_registry_bind(registry, name, &ext_idle_notifier_v1_interface, 1);
	} else if (strcmp(interface, zwp_idle_inhibit_manager_v1_interface.name) == 0) {
		films = wl_registry_bind(registry, name, &zwp_idle_inhibit_manager_v1_interface, 1);
	} else if (strcmp(interface, zwlr_output_power_manager_v1_interface.name) == 0) {
		powers = wl_registry_bind(registry, name, &zwlr_output_power_manager_v1_interface, 1);
	}
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}
static const struct wl_registry_listener registry_listener = {.global = on_global, .global_remove = on_global_remove};

static void on_idled(void *data, struct ext_idle_notification_v1 *notification) {
	idle = true;
}
static void on_resumed(void *data, struct ext_idle_notification_v1 *notification) {
	idle = false;
}
static const struct ext_idle_notification_v1_listener idle_listener = {.idled = on_idled, .resumed = on_resumed};

static void on_mode(void *data, struct zwlr_output_power_v1 *power, uint32_t value) {
	mode = value;
}
static void on_failed(void *data, struct zwlr_output_power_v1 *power) {
	CHECK(!"the screen can be switched off");
}
static const struct zwlr_output_power_v1_listener power_listener = {.mode = on_mode, .failed = on_failed};

static void rest(struct program *program, long milliseconds) {
	program_settle(program); // What it asked for is on its way now.
	const struct timespec time = {.tv_sec = milliseconds / 1000, .tv_nsec = milliseconds % 1000 * 1000000};
	nanosleep(&time, NULL);
	program_settle(program);
}

static bool is_there(struct program *program, int left) {
	int box[4];
	const struct shot shot = shot_screen(program);
	return shot_find(&shot, RED, box) && box[0] == left && box[2] == left + 399;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	wl_registry_add_listener(wl_display_get_registry(program->display), &registry_listener, NULL);
	program_settle(program);
	CHECK(notifier != NULL && films != NULL && powers != NULL);
	struct sheet *red = window_open(program, 400, 300, RED, "Red");
	ext_idle_notification_v1_add_listener(ext_idle_notifier_v1_get_idle_notification(notifier, 200, program->seat),
		&idle_listener, NULL);
	rest(program, 400);
	CHECK(idle);
	keys_press(program, 0, KEY_A, 0);
	program_settle(program);
	CHECK(!idle);
	rest(program, 400);
	CHECK(idle);
	hand_move(program, 300, 300);
	program_settle(program);
	CHECK(!idle);

	// A film keeps the screens awake, but not when nobody sees it.
	struct zwp_idle_inhibitor_v1 *film = zwp_idle_inhibit_manager_v1_create_inhibitor(films, red->surface);
	rest(program, 600);
	CHECK(!idle);
	xdg_toplevel_set_minimized(red->toplevel);
	rest(program, 2500);
	CHECK(idle);
	keys_alt(program, KEY_TAB);
	rest(program, 2500);
	CHECK(!idle && red->active);
	zwp_idle_inhibitor_v1_destroy(film);
	rest(program, 2500);
	CHECK(idle);

	// All is where it was once the screens are on again.
	struct zwlr_output_power_v1 *power = zwlr_output_power_manager_v1_get_output_power(powers, program->output);
	zwlr_output_power_v1_add_listener(power, &power_listener, NULL);
	program_settle(program);
	CHECK(mode == ZWLR_OUTPUT_POWER_V1_MODE_ON && is_there(program, 440));
	zwlr_output_power_v1_set_mode(power, ZWLR_OUTPUT_POWER_V1_MODE_OFF);
	program_settle(program);
	CHECK(mode == ZWLR_OUTPUT_POWER_V1_MODE_OFF && !red->closed);
	// The key that did it goes up.
	keys_press(program, 0, KEY_A, 0);
	program_settle(program);
	CHECK(mode == ZWLR_OUTPUT_POWER_V1_MODE_OFF);
	rest(program, 600);
	keys_press(program, 0, KEY_A, 0);
	program_settle(program);
	program_settle(program);
	CHECK(mode == ZWLR_OUTPUT_POWER_V1_MODE_ON && is_there(program, 440));
	zwlr_output_power_v1_set_mode(power, ZWLR_OUTPUT_POWER_V1_MODE_OFF);
	zwlr_output_power_v1_set_mode(power, ZWLR_OUTPUT_POWER_V1_MODE_ON);
	program_settle(program);
	CHECK(mode == ZWLR_OUTPUT_POWER_V1_MODE_ON && is_there(program, 440));
	zwlr_output_power_v1_set_mode(power, ZWLR_OUTPUT_POWER_V1_MODE_OFF);
	program_settle(program);
	program_end(program);
	return EXIT_SUCCESS;
}
