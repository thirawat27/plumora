#include "shortcut.h"

#include <wlr/types/wlr_keyboard.h>
#include <wlr/util/edges.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>

#include "across.h"
#include "adjust.h"
#include "aside.h"
#include "choice.h"
#include "desk.h"
#include "desktop.h"
#include "rearrange.h"
#include "screen.h"
#include "server.h"
#include "snap.h"
#include "space.h"
#include "stage.h"
#include "tabs.h"
#include "window.h"

enum {
	SHIFT = WLR_MODIFIER_SHIFT,
	CTRL = WLR_MODIFIER_CTRL,
	ALT = WLR_MODIFIER_ALT,
	SUPER = WLR_MODIFIER_LOGO,
};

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
		desk_keep_on_top(server->active, !server->active->on_top);
	}
}

static void keep_everywhere(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desk_keep_everywhere(server->active, !window_root(server->active)->everywhere);
	}
}

static void roll(struct server *server, uint32_t rolled) {
	if (server->active != NULL) {
		desk_roll(server->active, rolled != 0);
	}
}

static void adjust(struct server *server, uint32_t what) {
	if (server->active != NULL) {
		adjust_begin(server->active, (enum adjust)what);
	}
}

static void ask_menu(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desktop_ask_menu(server->active, server->active->box.x, server->active->box.y);
	}
}

static void show_desktop(struct server *server, uint32_t value) {
	desk_clear(server);
}

// The keys of 0.4.0, and others that people know from Windows.
static const struct shortcut {
	uint32_t modifiers;
	xkb_keysym_t sign; // without Shift
	void (*does)(struct server *server, uint32_t value);
	uint32_t value;
} all[] = {
	{ALT, XKB_KEY_Tab, choice_step, 0},
	{ALT | SHIFT, XKB_KEY_Tab, choice_step, CHOICE_BACK},
	{ALT, XKB_KEY_grave, choice_step, CHOICE_SAME},
	{ALT | SHIFT, XKB_KEY_grave, choice_step, CHOICE_SAME | CHOICE_BACK},
	{ALT, XKB_KEY_F4, close, 0},
	{ALT, XKB_KEY_space, ask_menu, 0},
	{ALT, XKB_KEY_F7, adjust, ADJUST_PLACE},
	{ALT, XKB_KEY_F8, adjust, ADJUST_SIZE},
	{SUPER, XKB_KEY_d, show_desktop, 0},
	{CTRL | SUPER, XKB_KEY_t, keep_on_top, 0},
	{CTRL | SUPER, XKB_KEY_a, keep_everywhere, 0},
	{CTRL | SUPER, XKB_KEY_Up, roll, 1},
	{CTRL | SUPER, XKB_KEY_Down, roll, 0},
	{SUPER, XKB_KEY_Left, snap, WLR_EDGE_LEFT},
	{SUPER, XKB_KEY_Right, snap, WLR_EDGE_RIGHT},
	{SUPER, XKB_KEY_Up, snap, WLR_EDGE_TOP},
	{SUPER, XKB_KEY_Down, snap, WLR_EDGE_BOTTOM},
	{SUPER, XKB_KEY_t, rearrange_next_way, 0},
	{SUPER, XKB_KEY_f, rearrange_loosen, 0},
	{SUPER, XKB_KEY_w, rearrange_widen, 0},
	{SUPER, XKB_KEY_j, rearrange_join, 0},
	{ALT | SUPER, XKB_KEY_Left, rearrange_look_toward, WLR_EDGE_LEFT},
	{ALT | SUPER, XKB_KEY_Right, rearrange_look_toward, WLR_EDGE_RIGHT},
	{ALT | SUPER, XKB_KEY_Up, rearrange_look_toward, WLR_EDGE_TOP},
	{ALT | SUPER, XKB_KEY_Down, rearrange_look_toward, WLR_EDGE_BOTTOM},
	{SUPER, XKB_KEY_s, aside_show, 0},
	{ALT | SUPER, XKB_KEY_s, aside_change, 0},
	{SUPER, XKB_KEY_g, tabs_change, 0},
	{SUPER, XKB_KEY_Page_Down, tabs_go, 0},
	{SUPER, XKB_KEY_Page_Up, tabs_go, 1},
	{SHIFT | SUPER, XKB_KEY_Page_Down, tabs_carry, 0},
	{SHIFT | SUPER, XKB_KEY_Page_Up, tabs_carry, 1},
	{CTRL | SUPER, XKB_KEY_Left, space_go_left, 0},
	{CTRL | SUPER, XKB_KEY_Right, space_go_right, 0},
	{CTRL | SHIFT | SUPER, XKB_KEY_Left, space_take_left, 0},
	{CTRL | SHIFT | SUPER, XKB_KEY_Right, space_take_right, 0},
	{CTRL | SUPER, XKB_KEY_d, space_add, 0},
	{CTRL | SUPER, XKB_KEY_F4, space_remove, 0},
	{SUPER, XKB_KEY_grave, across_go, 0},
	{SUPER, XKB_KEY_o, across_take, 0},
	{SHIFT | SUPER, XKB_KEY_o, across_swap, 0},
	{SHIFT | SUPER, XKB_KEY_Right, across_take, 0},
	{SHIFT | SUPER, XKB_KEY_Left, across_take, 1},
	{SUPER, XKB_KEY_p, stage_change, 0},
	{SHIFT | SUPER, XKB_KEY_p, stage_hold, 0},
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

// Super with a digit goes to that workspace, and with Shift the window comes along.
static bool use_number(struct server *server, uint32_t modifiers, xkb_keysym_t sign) {
	if (sign < XKB_KEY_1 || sign > XKB_KEY_9 || (modifiers & ~(uint32_t)SHIFT) != SUPER) {
		return false;
	}
	(modifiers == SUPER ? space_go : space_take)(server, sign - XKB_KEY_1 + 1);
	return true;
}

bool shortcut_repeats(uint32_t key) {
	static const xkb_keysym_t steps[] = {XKB_KEY_Left, XKB_KEY_Right, XKB_KEY_Up, XKB_KEY_Down, XKB_KEY_Tab, XKB_KEY_grave};
	const xkb_keysym_t sign = sign_of(english, key + 8, 0);
	bool is_step = false;
	for (size_t at = 0; at < sizeof(steps) / sizeof(steps[0]); at++) {
		is_step = is_step || sign == steps[at];
	}
	return is_step && (choice_is_open() || adjust_is_on());
}

bool shortcut_use(struct server *server, struct wlr_keyboard *keyboard, uint32_t key) {
	const uint32_t modifiers = wlr_keyboard_get_modifiers(keyboard) & (SHIFT | CTRL | ALT | SUPER);
	// The numbers of Linux begin 8 below those of XKB.
	const xkb_keycode_t code = key + 8;
	const xkb_keysym_t plain = sign_of(english, code, 0);
	if (choice_press(plain, (modifiers & SHIFT) != 0) ||
			adjust_press(plain, (modifiers & (SHIFT | CTRL)) != 0, (modifiers & (ALT | SUPER)) != 0)) {
		return true;
	}
	const xkb_layout_index_t layout = xkb_state_key_get_layout(keyboard->xkb_state, code);
	const xkb_keysym_t sign = sign_of(keyboard->keymap, code, layout);
	const struct shortcut *shortcut = find(modifiers, sign);
	// Where the key has no Latin letter, as in Thai, it counts as the one at this place of an English keyboard. The same
	// goes for the digits in France, which need Shift there.
	if (shortcut == NULL && (sign < XKB_KEY_a || sign > XKB_KEY_z)) {
		shortcut = find(modifiers, plain);
	}
	if (shortcut == NULL) {
		return use_number(server, modifiers, plain);
	}
	shortcut->does(server, shortcut->value);
	return true;
}
