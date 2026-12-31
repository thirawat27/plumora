#include "keyboard.h"

#include <stdlib.h>
#include <wlr/backend/session.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>

#include "server.h"
#include "window.h"
#include "windows.h"

struct keyboard {
	struct wl_list link; // server.keyboards
	struct server *server;
	struct wlr_keyboard *keyboard;

	struct wl_listener key;
	struct wl_listener modifiers;
	struct wl_listener destroy;
};

// Ctrl+Alt+F1 to F12 always lead to another console, also when nothing else answers.
static bool switch_console(struct server *server, xkb_keysym_t sign) {
	if (server->session == NULL || sign < XKB_KEY_XF86Switch_VT_1 || sign > XKB_KEY_XF86Switch_VT_12) {
		return false;
	}
	wlr_session_change_vt(server->session, sign - XKB_KEY_XF86Switch_VT_1 + 1);
	return true;
}

// Alt+Tab goes to the window that was used before, and with Shift to the one that has waited longest. Alt+F4 closes.
static bool use_windows(struct server *server, uint32_t modifiers, xkb_keysym_t sign) {
	if ((modifiers & ~(uint32_t)WLR_MODIFIER_SHIFT) != WLR_MODIFIER_ALT || wl_list_empty(&server->windows)) {
		return false;
	}
	struct window *window = NULL;
	switch (sign) {
	case XKB_KEY_Tab:
		window = wl_container_of(server->windows.next, window, link);
		if (server->active == window && window->link.next != &server->windows) {
			window = wl_container_of(window->link.next, window, link);
		}
		windows_use(server, window);
		return true;
	case XKB_KEY_ISO_Left_Tab:
		window = wl_container_of(server->windows.prev, window, link);
		windows_use(server, window);
		return true;
	case XKB_KEY_F4:
		if (server->active != NULL) {
			server->active->kind->close(server->active);
		}
		return true;
	default:
		return false;
	}
}

static void on_key(struct wl_listener *listener, void *data) {
	struct keyboard *keyboard = wl_container_of(listener, keyboard, key);
	const struct wlr_keyboard_key_event *event = data;
	struct server *server = keyboard->server;

	const xkb_keysym_t *signs;
	// The numbers of Linux begin 8 below those of XKB.
	int count = xkb_state_key_get_syms(keyboard->keyboard->xkb_state, event->keycode + 8, &signs);
	bool ours = false;
	if (event->state == WL_KEYBOARD_KEY_STATE_PRESSED) {
		for (int at = 0; at < count; at++) {
			ours = switch_console(server, signs[at]) ||
				(server->holder == NULL && use_windows(server, wlr_keyboard_get_modifiers(keyboard->keyboard), signs[at])) ||
				ours;
		}
	}
	if (!ours) {
		wlr_seat_set_keyboard(server->seat, keyboard->keyboard);
		wlr_seat_keyboard_notify_key(server->seat, event->time_msec, event->keycode, event->state);
	}
}

static void on_modifiers(struct wl_listener *listener, void *data) {
	struct keyboard *keyboard = wl_container_of(listener, keyboard, modifiers);
	wlr_seat_set_keyboard(keyboard->server->seat, keyboard->keyboard);
	wlr_seat_keyboard_notify_modifiers(keyboard->server->seat, &keyboard->keyboard->modifiers);
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct keyboard *keyboard = wl_container_of(listener, keyboard, destroy);
	wl_list_remove(&keyboard->key.link);
	wl_list_remove(&keyboard->modifiers.link);
	wl_list_remove(&keyboard->destroy.link);
	wl_list_remove(&keyboard->link);
	free(keyboard);
}

// The layout of the variables XKB_DEFAULT_*, or that of the system.
static bool set_layout(struct wlr_keyboard *keyboard) {
	struct xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
	struct xkb_keymap *keymap = NULL;
	if (context != NULL) {
		keymap = xkb_keymap_new_from_names(context, NULL, XKB_KEYMAP_COMPILE_NO_FLAGS);
	}
	bool done = keymap != NULL && wlr_keyboard_set_keymap(keyboard, keymap);
	xkb_keymap_unref(keymap);
	xkb_context_unref(context);
	return done;
}

void keyboards_start(struct server *server) {
	wl_list_init(&server->keyboards);
}

void keyboards_add(struct server *server, struct wlr_input_device *device) {
	struct keyboard *keyboard = calloc(1, sizeof(*keyboard));
	if (keyboard == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep the keyboard %s", device->name);
		return;
	}
	keyboard->server = server;
	keyboard->keyboard = wlr_keyboard_from_input_device(device);
	if (!set_layout(keyboard->keyboard)) {
		wlr_log(WLR_ERROR, "The keyboard %s has no layout", device->name);
	}
	wlr_keyboard_set_repeat_info(keyboard->keyboard, 25, 600);

	keyboard->key.notify = on_key;
	wl_signal_add(&keyboard->keyboard->events.key, &keyboard->key);
	keyboard->modifiers.notify = on_modifiers;
	wl_signal_add(&keyboard->keyboard->events.modifiers, &keyboard->modifiers);
	keyboard->destroy.notify = on_destroy;
	wl_signal_add(&device->events.destroy, &keyboard->destroy);
	wl_list_insert(&server->keyboards, &keyboard->link);
	wlr_seat_set_keyboard(server->seat, keyboard->keyboard);
}
