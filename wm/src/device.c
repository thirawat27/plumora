#include "device.h"

#include <stdlib.h>
#include <string.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_touch.h>
#include <wlr/util/log.h>

#include "screen.h"
#include "server.h"

struct device {
	struct wl_list link; // parts.devices
	struct wlr_input_device *device;
	struct wl_listener destroy;
};

static struct {
	struct server *server;
	struct wl_list devices;
	struct wl_listener screens_change;
} parts;

// Whether a screen is a part of the computer.
static bool is_inner(const struct wlr_output *output) {
	return strncmp(output->name, "eDP", 3) == 0 || strncmp(output->name, "LVDS", 4) == 0 ||
		strncmp(output->name, "DSI", 3) == 0;
}

// The screen of a touchscreen: the one that the system knows, else that of the computer, else the only one. With this the
// finger also hits when the screen is turned.
static struct wlr_output *output_of(const struct wlr_input_device *device) {
	if (device->type != WLR_INPUT_DEVICE_TOUCH) {
		return NULL;
	}
	const struct wlr_touch *touch = wl_container_of(device, touch, base);
	struct wlr_output *inner = NULL, *only = NULL;
	const struct screen *screen;
	wl_list_for_each(screen, &parts.server->screens, link) {
		if (touch->output_name != NULL && strcmp(touch->output_name, screen->output->name) == 0) {
			return screen->output;
		}
		inner = inner == NULL && is_inner(screen->output) ? screen->output : inner;
		only = wl_list_length(&parts.server->screens) == 1 ? screen->output : NULL;
	}
	return inner != NULL ? inner : only;
}

static void lay(const struct device *device) {
	wlr_cursor_map_input_to_output(parts.server->cursor, device->device, output_of(device->device));
}

static void on_screens_change(struct wl_listener *listener, void *data) {
	const struct device *device;
	wl_list_for_each(device, &parts.devices, link) {
		lay(device);
	}
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct device *device = wl_container_of(listener, device, destroy);
	wl_list_remove(&device->link);
	wl_list_remove(&device->destroy.link);
	free(device);
}

void devices_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.devices);
	parts.screens_change.notify = on_screens_change;
	wl_signal_add(&server->events.screens_change, &parts.screens_change);
}

void devices_finish(struct server *server) {
	wl_list_remove(&parts.screens_change.link);
}

void devices_add(struct server *server, struct wlr_input_device *input) {
	struct device *device = calloc(1, sizeof(*device));
	if (device == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot use %s", input->name);
		return;
	}
	device->device = input;
	device->destroy.notify = on_destroy;
	wl_signal_add(&input->events.destroy, &device->destroy);
	wl_list_insert(&parts.devices, &device->link);
	wlr_cursor_attach_input_device(server->cursor, input);
	lay(device);
}
