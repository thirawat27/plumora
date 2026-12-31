#include "input/device.h"

#include <libinput.h>
#include <stdlib.h>
#include <string.h>
#include <wlr/backend/libinput.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_touch.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "screen/screen.h"
#include "settings/settings.h"

struct device {
	struct wl_list link; // parts.devices
	struct wlr_input_device *device;
	struct wl_listener destroy;
};

static struct {
	struct server *server;
	struct wl_list devices;
	struct wl_listener screens_change;
	struct wl_listener settings_change;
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

static void feel(struct libinput_device *device, int speed, bool even, bool natural, bool left) {
	if (libinput_device_config_accel_is_available(device)) {
		libinput_device_config_accel_set_speed(device, speed / 100.0);
		libinput_device_config_accel_set_profile(device,
			even ? LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT : LIBINPUT_CONFIG_ACCEL_PROFILE_ADAPTIVE);
	}
	if (libinput_device_config_scroll_has_natural_scroll(device)) {
		libinput_device_config_scroll_set_natural_scroll_enabled(device, natural);
	}
	if (libinput_device_config_left_handed_is_available(device)) {
		libinput_device_config_left_handed_set(device, left);
	}
}

// What a device cannot do is left out: libinput says so, and changes nothing.
static void tune(const struct device *own) {
	if (!wlr_input_device_is_libinput(own->device) || own->device->type != WLR_INPUT_DEVICE_POINTER) {
		return;
	}
	struct libinput_device *device = wlr_libinput_get_device_handle(own->device);
	const struct settings *now = settings();
	const bool is_touchpad = libinput_device_config_tap_get_finger_count(device) > 0;
	if (!is_touchpad) {
		feel(device, now->mouse_speed, now->mouse_even, now->mouse_natural, now->mouse_left);
		libinput_device_config_middle_emulation_set_enabled(device,
			now->middle ? LIBINPUT_CONFIG_MIDDLE_EMULATION_ENABLED : LIBINPUT_CONFIG_MIDDLE_EMULATION_DISABLED);
		return;
	}
	feel(device, now->touchpad_speed, now->touchpad_even, now->touchpad_natural, now->touchpad_left);
	libinput_device_config_tap_set_enabled(device, now->tap ? LIBINPUT_CONFIG_TAP_ENABLED : LIBINPUT_CONFIG_TAP_DISABLED);
	libinput_device_config_tap_set_drag_enabled(device,
		now->tap_drag ? LIBINPUT_CONFIG_DRAG_ENABLED : LIBINPUT_CONFIG_DRAG_DISABLED);
	libinput_device_config_dwt_set_enabled(device,
		now->still_while_typing ? LIBINPUT_CONFIG_DWT_ENABLED : LIBINPUT_CONFIG_DWT_DISABLED);
}

static void on_settings_change(struct wl_listener *listener, void *data) {
	const struct device *device;
	wl_list_for_each(device, &parts.devices, link) {
		tune(device);
	}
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
	parts.settings_change.notify = on_settings_change;
	wl_signal_add(&server->events.settings_change, &parts.settings_change);
}

void devices_finish(struct server *server) {
	wl_list_remove(&parts.screens_change.link);
	wl_list_remove(&parts.settings_change.link);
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
	tune(device);
}
