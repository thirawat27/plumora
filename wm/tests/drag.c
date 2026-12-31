// Drags something from one window into another: drag <plumora-wm>
#include <string.h>
#include <unistd.h>

#include "finger.h"
#include "program.h"

#define RED 0xffff0000
#define GREEN 0xff00ff00
#define BLUE 0xff0000ff

static const char type[] = "text/plain";
static const char text[] = "carried";

static struct {
	struct wl_surface *over;
	struct wl_data_offer *offer;
	uint32_t serial;
	bool fits, dropped, sent, cancelled, finished;
} seen;

static void on_offer_type(void *data, struct wl_data_offer *offer, const char *name) {
	seen.fits = seen.fits || strcmp(name, type) == 0;
}
static void on_source_actions(void *data, struct wl_data_offer *offer, uint32_t actions) {
}
static void on_offer_action(void *data, struct wl_data_offer *offer, uint32_t action) {
}
static const struct wl_data_offer_listener offer_listener = {
	.offer = on_offer_type,
	.source_actions = on_source_actions,
	.action = on_offer_action,
};

static void on_offer(void *data, struct wl_data_device *device, struct wl_data_offer *offer) {
	wl_data_offer_add_listener(offer, &offer_listener, NULL);
}
static void on_enter(void *data, struct wl_data_device *device, uint32_t serial, struct wl_surface *surface,
		wl_fixed_t x, wl_fixed_t y, struct wl_data_offer *offer) {
	seen.over = surface;
	seen.offer = offer;
	seen.serial = serial;
}
static void on_leave(void *data, struct wl_data_device *device) {
	seen.over = NULL;
}
static void on_motion(void *data, struct wl_data_device *device, uint32_t time, wl_fixed_t x, wl_fixed_t y) {
}
static void on_drop(void *data, struct wl_data_device *device) {
	seen.dropped = true;
}
static void on_selection(void *data, struct wl_data_device *device, struct wl_data_offer *offer) {
}
static const struct wl_data_device_listener device_listener = {
	.data_offer = on_offer,
	.enter = on_enter,
	.leave = on_leave,
	.motion = on_motion,
	.drop = on_drop,
	.selection = on_selection,
};

static void on_target(void *data, struct wl_data_source *source, const char *name) {
}
static void on_send(void *data, struct wl_data_source *source, const char *name, int32_t file) {
	seen.sent = write(file, text, sizeof(text)) == sizeof(text);
	close(file);
}
static void on_cancelled(void *data, struct wl_data_source *source) {
	seen.cancelled = true;
}
static void on_drop_performed(void *data, struct wl_data_source *source) {
}
static void on_finished(void *data, struct wl_data_source *source) {
	seen.finished = true;
}
static void on_action(void *data, struct wl_data_source *source, uint32_t action) {
}
static const struct wl_data_source_listener source_listener = {
	.target = on_target,
	.send = on_send,
	.cancelled = on_cancelled,
	.dnd_drop_performed = on_drop_performed,
	.dnd_finished = on_finished,
	.action = on_action,
};

static void start_drag(struct program *program, struct wl_data_device *device, struct wl_surface *from,
		struct wl_surface *icon, uint32_t serial) {
	memset(&seen, 0, sizeof(seen));
	struct wl_data_source *source = wl_data_device_manager_create_data_source(program->data);
	wl_data_source_add_listener(source, &source_listener, NULL);
	wl_data_source_offer(source, type);
	wl_data_source_set_actions(source, WL_DATA_DEVICE_MANAGER_DND_ACTION_COPY);
	wl_data_device_start_drag(device, source, from, icon, serial);
	program_settle(program);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	CHECK(program->data != NULL);
	struct wl_data_device *device = wl_data_device_manager_get_data_device(program->data, program->seat);
	wl_data_device_add_listener(device, &device_listener, NULL);
	// The green window is wider, so it is seen on both sides of the red one.
	struct sheet *green = window_open(program, 800, 300, GREEN, "to");
	struct sheet *red = window_open(program, 200, 200, RED, "from");
	struct shot shot = shot_screen(program);
	CHECK(shot_dot(&shot, 640, 360) == RED && shot_dot(&shot, 300, 360) == GREEN);

	// Nobody holds the button down, so nothing may be dragged.
	hand_move(program, 640, 360);
	start_drag(program, device, red->surface, NULL, program->serial);
	CHECK(seen.cancelled && seen.over == NULL);

	// What is dragged hangs on the pointer, and the window below it hears of it.
	struct wl_surface *icon = wl_compositor_create_surface(program->compositor);
	hand_press(program, true);
	start_drag(program, device, red->surface, icon, program->serial);
	uint32_t *dots;
	struct wl_buffer *picture = program_buffer(program, 32, 32, WL_SHM_FORMAT_ARGB8888, &dots);
	for (int i = 0; i < 32 * 32; i++) {
		dots[i] = BLUE;
	}
	wl_surface_attach(icon, picture, 0, 0);
	wl_surface_damage(icon, 0, 0, 32, 32);
	wl_surface_commit(icon);
	hand_move(program, 300, 360);
	CHECK(seen.over == green->surface && seen.fits && !seen.cancelled);
	shot = shot_screen(program);
	int box[4];
	CHECK(shot_find(&shot, BLUE, box) && box[0] == 300 && box[1] == 360 && box[2] == 331 && box[3] == 391);

	// It is dropped there, and arrives.
	wl_data_offer_accept(seen.offer, seen.serial, type);
	wl_data_offer_set_actions(seen.offer, WL_DATA_DEVICE_MANAGER_DND_ACTION_COPY,
		WL_DATA_DEVICE_MANAGER_DND_ACTION_COPY);
	program_settle(program);
	hand_press(program, false);
	CHECK(seen.dropped);
	int ends[2];
	CHECK(pipe(ends) == 0);
	wl_data_offer_receive(seen.offer, type, ends[1]);
	close(ends[1]);
	program_settle(program);
	CHECK(seen.sent);
	char got[sizeof(text)];
	CHECK(read(ends[0], got, sizeof(got)) == sizeof(got) && memcmp(got, text, sizeof(got)) == 0);
	close(ends[0]);
	wl_data_offer_finish(seen.offer);
	program_settle(program);
	CHECK(seen.finished);
	shot = shot_screen(program);
	CHECK(!shot_find(&shot, BLUE, box));

	// Let go where nothing is, it goes nowhere, and the pointer works as before.
	hand_move(program, 640, 360);
	hand_press(program, true);
	start_drag(program, device, red->surface, NULL, program->serial);
	hand_move(program, 5, 5);
	CHECK(seen.over == NULL);
	hand_press(program, false);
	CHECK(seen.cancelled && !seen.dropped);
	hand_move(program, 300, 360);
	CHECK(program->pointed == green->surface);

	// While a button is held, all belongs to the window where it went down, also far outside of it.
	hand_move(program, 640, 360);
	hand_press(program, true);
	hand_move(program, 300, 360);
	CHECK(program->pointed == red->surface && program->pointed_x == -240 && program->pointed_y == 100);
	hand_move(program, 5, 5);
	CHECK(program->pointed == red->surface && program->pointed_x == -535 && program->pointed_y == -255);
	hand_press(program, false);
	CHECK(program->pointed == NULL);
	// But not when the window goes away meanwhile.
	hand_move(program, 640, 360);
	hand_press(program, true);
	sheet_close(red);
	hand_move(program, 300, 360);
	CHECK(program->pointed == green->surface);
	hand_press(program, false);

	// The same with a finger.
	struct fingers *fingers = fingers_start(program, true);
	red = window_open(program, 200, 200, RED, "from");
	finger_down(program, fingers, 1, 640, 360);
	start_drag(program, device, red->surface, NULL, fingers->serial);
	finger_move(program, fingers, 1, 300, 360);
	CHECK(seen.over == green->surface && seen.fits && !seen.cancelled);
	finger_move(program, fingers, 1, 5, 5);
	CHECK(seen.over == NULL);
	finger_move(program, fingers, 1, 300, 360);
	wl_data_offer_accept(seen.offer, seen.serial, type);
	wl_data_offer_set_actions(seen.offer, WL_DATA_DEVICE_MANAGER_DND_ACTION_COPY,
		WL_DATA_DEVICE_MANAGER_DND_ACTION_COPY);
	program_settle(program);
	finger_up(program, fingers, 1);
	CHECK(seen.dropped);
	program_end(program);
	return EXIT_SUCCESS;
}
