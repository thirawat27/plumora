#include "keyboard.h"

#include <stdlib.h>
#include <wlr/backend/session.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>

#include "choice.h"
#include "server.h"
#include "shortcut.h"

enum {
	TAKEN = 8, // more keys than are held at once
};

struct keyboard {
	struct wl_list link; // server.keyboards
	struct server *server;
	struct wlr_keyboard *keyboard;
	uint32_t taken[TAKEN]; // the keys that are held down and went to us, or 0
	uint32_t again; // the one of them that goes on as long as it is held
	struct wl_event_source *timer; // for that one, or NULL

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

// Whether this key went down for us. Then no program hears that it goes up.
static bool take_back(struct keyboard *keyboard, uint32_t key) {
	for (size_t at = 0; at < TAKEN; at++) {
		if (keyboard->taken[at] == key) {
			keyboard->taken[at] = 0;
			return true;
		}
	}
	return false;
}

static void take(struct keyboard *keyboard, uint32_t key) {
	for (size_t at = 0; at < TAKEN; at++) {
		if (keyboard->taken[at] == 0) {
			keyboard->taken[at] = key;
			return;
		}
	}
}

// Programs repeat the keys that they get themselves.
static void repeat(struct keyboard *keyboard, uint32_t key, int after) {
	const bool goes_on = shortcut_repeats(key) && keyboard->keyboard->repeat_info.rate > 0;
	keyboard->again = goes_on ? key : 0;
	if (keyboard->timer != NULL) {
		wl_event_source_timer_update(keyboard->timer, goes_on ? after : 0);
	}
}

static int on_again(void *data) {
	struct keyboard *keyboard = data;
	const uint32_t key = keyboard->again;
	if (key != 0 && shortcut_repeats(key) && shortcut_use(keyboard->server, keyboard->keyboard, key)) {
		repeat(keyboard, key, 1000 / keyboard->keyboard->repeat_info.rate + 1);
	}
	return 0;
}

static void on_key(struct wl_listener *listener, void *data) {
	struct keyboard *keyboard = wl_container_of(listener, keyboard, key);
	const struct wlr_keyboard_key_event *event = data;
	struct server *server = keyboard->server;

	if (event->state == WL_KEYBOARD_KEY_STATE_RELEASED) {
		if (event->keycode == keyboard->again) {
			keyboard->again = 0;
		}
		if (take_back(keyboard, event->keycode)) {
			return;
		}
	} else {
		const xkb_keysym_t *signs;
		// The numbers of Linux begin 8 below those of XKB.
		int count = xkb_state_key_get_syms(keyboard->keyboard->xkb_state, event->keycode + 8, &signs);
		bool ours = false;
		for (int at = 0; at < count; at++) {
			ours = switch_console(server, signs[at]) || ours;
		}
		if (ours || (server->holder == NULL && shortcut_use(server, keyboard->keyboard, event->keycode))) {
			take(keyboard, event->keycode);
			repeat(keyboard, event->keycode, keyboard->keyboard->repeat_info.delay);
			return;
		}
	}
	wlr_seat_set_keyboard(server->seat, keyboard->keyboard);
	wlr_seat_keyboard_notify_key(server->seat, event->time_msec, event->keycode, event->state);
}

static void on_modifiers(struct wl_listener *listener, void *data) {
	struct keyboard *keyboard = wl_container_of(listener, keyboard, modifiers);
	wlr_seat_set_keyboard(keyboard->server->seat, keyboard->keyboard);
	wlr_seat_keyboard_notify_modifiers(keyboard->server->seat, &keyboard->keyboard->modifiers);
	if ((wlr_keyboard_get_modifiers(keyboard->keyboard) & WLR_MODIFIER_ALT) == 0) {
		choice_end();
	}
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct keyboard *keyboard = wl_container_of(listener, keyboard, destroy);
	choice_cancel(); // Perhaps nobody can let go of Alt any more.
	if (keyboard->timer != NULL) {
		wl_event_source_remove(keyboard->timer);
	}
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
	keyboard->timer = wl_event_loop_add_timer(server->loop, on_again, keyboard);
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
