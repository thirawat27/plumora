#include "shortcut.h"

#include <wlr/types/wlr_keyboard.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>

#include "server.h"
#include "snap.h"
#include "window.h"
#include "windows.h"

enum {
	SHIFT = WLR_MODIFIER_SHIFT,
	CTRL = WLR_MODIFIER_CTRL,
	ALT = WLR_MODIFIER_ALT,
	SUPER = WLR_MODIFIER_LOGO,
};

// Alt+Tab goes to the window that was used before, and with Shift to the one that has waited longest.
static void use_next(struct server *server, uint32_t value) {
	if (wl_list_empty(&server->windows)) {
		return;
	}
	struct window *window = wl_container_of(server->windows.next, window, link);
	if (server->active == window && window->link.next != &server->windows) {
		window = wl_container_of(window->link.next, window, link);
	}
	windows_use(server, window);
}

static void use_last(struct server *server, uint32_t value) {
	if (!wl_list_empty(&server->windows)) {
		struct window *window = wl_container_of(server->windows.prev, window, link);
		windows_use(server, window);
	}
}

static void close(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		server->active->kind->close(server->active);
	}
}

static void snap(struct server *server, uint32_t direction) {
	if (server->active != NULL) {
		snap_toward(server->active, direction);
	}
}

static void keep_on_top(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		windows_keep_on_top(server->active, !server->active->on_top);
	}
}

static void show_desktop(struct server *server, uint32_t value) {
	windows_show_desktop(server);
}

// The keys of 0.4.0, and others that people know from Windows.
static const struct shortcut {
	uint32_t modifiers;
	xkb_keysym_t sign; // without Shift
	void (*does)(struct server *server, uint32_t value);
	uint32_t value;
} all[] = {
	{ALT, XKB_KEY_Tab, use_next, 0},
	{ALT | SHIFT, XKB_KEY_Tab, use_last, 0},
	{ALT, XKB_KEY_F4, close, 0},
	{SUPER, XKB_KEY_d, show_desktop, 0},
	{CTRL | SUPER, XKB_KEY_t, keep_on_top, 0},
	{SUPER, XKB_KEY_Left, snap, WLR_EDGE_LEFT},
	{SUPER, XKB_KEY_Right, snap, WLR_EDGE_RIGHT},
	{SUPER, XKB_KEY_Up, snap, WLR_EDGE_TOP},
	{SUPER, XKB_KEY_Down, snap, WLR_EDGE_BOTTOM},
};

static struct xkb_keymap *english;

bool shortcuts_start(void) {
	const struct xkb_rule_names names = {.layout = "us"};
	struct xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
	english = context != NULL ? xkb_keymap_new_from_names(context, &names, XKB_KEYMAP_COMPILE_NO_FLAGS) : NULL;
	xkb_context_unref(context);
	if (english == NULL) {
		wlr_log(WLR_ERROR, "Shortcuts need the English layout, which is not installed");
	}
	return english != NULL;
}

void shortcuts_finish(void) {
	xkb_keymap_unref(english);
	english = NULL;
}

static xkb_keysym_t sign_of(struct xkb_keymap *keymap, xkb_keycode_t code, xkb_layout_index_t layout) {
	const xkb_keysym_t *signs;
	return xkb_keymap_key_get_syms_by_level(keymap, code, layout, 0, &signs) > 0 ? signs[0] : XKB_KEY_NoSymbol;
}

static const struct shortcut *find(uint32_t modifiers, xkb_keysym_t sign) {
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		if (all[at].modifiers == modifiers && all[at].sign == sign) {
			return &all[at];
		}
	}
	return NULL;
}

bool shortcut_use(struct server *server, struct wlr_keyboard *keyboard, uint32_t key) {
	const uint32_t modifiers = wlr_keyboard_get_modifiers(keyboard) & (SHIFT | CTRL | ALT | SUPER);
	// The numbers of Linux begin 8 below those of XKB.
	const xkb_keycode_t code = key + 8;
	const xkb_layout_index_t layout = xkb_state_key_get_layout(keyboard->xkb_state, code);
	const xkb_keysym_t sign = sign_of(keyboard->keymap, code, layout);
	const struct shortcut *shortcut = find(modifiers, sign);
	// Where the key has no Latin letter, as in Thai, it counts as the one at this place of an English keyboard. The same
	// goes for the digits in France, which need Shift there.
	if (shortcut == NULL && (sign < XKB_KEY_a || sign > XKB_KEY_z)) {
		shortcut = find(modifiers, sign_of(english, code, 0));
	}
	if (shortcut == NULL) {
		return false;
	}
	shortcut->does(server, shortcut->value);
	return true;
}
