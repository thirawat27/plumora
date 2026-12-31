#include "shortcut.h"

#include <wlr/types/wlr_keyboard.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>

#include "action.h"
#include "adjust.h"
#include "choice.h"

enum {
	SHIFT = WLR_MODIFIER_SHIFT,
	CTRL = WLR_MODIFIER_CTRL,
	ALT = WLR_MODIFIER_ALT,
	SUPER = WLR_MODIFIER_LOGO,
};

// The keys of 0.4.0, and others that people know from Windows.
static const struct shortcut {
	uint32_t modifiers;
	xkb_keysym_t sign; // without Shift
	const char *action;
} all[] = {
	{ALT, XKB_KEY_Tab, "windows next"},
	{ALT | SHIFT, XKB_KEY_Tab, "windows previous"},
	{ALT, XKB_KEY_grave, "windows same next"},
	{ALT | SHIFT, XKB_KEY_grave, "windows same previous"},
	{ALT, XKB_KEY_F4, "close"},
	{ALT, XKB_KEY_space, "menu"},
	{ALT, XKB_KEY_F7, "move"},
	{ALT, XKB_KEY_F8, "resize"},
	{SUPER, XKB_KEY_d, "show-desktop"},
	{CTRL | SUPER, XKB_KEY_t, "on-top"},
	{CTRL | SUPER, XKB_KEY_a, "everywhere"},
	{CTRL | SUPER, XKB_KEY_Up, "roll"},
	{CTRL | SUPER, XKB_KEY_Down, "unroll"},
	{SUPER, XKB_KEY_Left, "snap left"},
	{SUPER, XKB_KEY_Right, "snap right"},
	{SUPER, XKB_KEY_Up, "snap up"},
	{SUPER, XKB_KEY_Down, "snap down"},
	{SUPER, XKB_KEY_t, "arrange next"},
	{SUPER, XKB_KEY_f, "float"},
	{SUPER, XKB_KEY_w, "widen"},
	{SUPER, XKB_KEY_j, "join"},
	{ALT | SUPER, XKB_KEY_Left, "look left"},
	{ALT | SUPER, XKB_KEY_Right, "look right"},
	{ALT | SUPER, XKB_KEY_Up, "look up"},
	{ALT | SUPER, XKB_KEY_Down, "look down"},
	{SUPER, XKB_KEY_s, "aside show"},
	{ALT | SUPER, XKB_KEY_s, "aside"},
	{SUPER, XKB_KEY_g, "tabs"},
	{SUPER, XKB_KEY_Page_Down, "tab next"},
	{SUPER, XKB_KEY_Page_Up, "tab previous"},
	{SHIFT | SUPER, XKB_KEY_Page_Down, "tab take next"},
	{SHIFT | SUPER, XKB_KEY_Page_Up, "tab take previous"},
	{CTRL | SUPER, XKB_KEY_Left, "workspace previous"},
	{CTRL | SUPER, XKB_KEY_Right, "workspace next"},
	{CTRL | SHIFT | SUPER, XKB_KEY_Left, "workspace take previous"},
	{CTRL | SHIFT | SUPER, XKB_KEY_Right, "workspace take next"},
	{CTRL | SUPER, XKB_KEY_d, "workspace add"},
	{CTRL | SUPER, XKB_KEY_F4, "workspace remove"},
	{SUPER, XKB_KEY_grave, "screen next"},
	{SUPER, XKB_KEY_o, "screen take next"},
	{SHIFT | SUPER, XKB_KEY_o, "screen swap"},
	{SHIFT | SUPER, XKB_KEY_Right, "screen take next"},
	{SHIFT | SUPER, XKB_KEY_Left, "screen take previous"},
	{SUPER, XKB_KEY_p, "stage"},
	{SHIFT | SUPER, XKB_KEY_p, "stage hold"},
	{SUPER, XKB_KEY_1, "workspace 1"},
	{SUPER, XKB_KEY_2, "workspace 2"},
	{SUPER, XKB_KEY_3, "workspace 3"},
	{SUPER, XKB_KEY_4, "workspace 4"},
	{SUPER, XKB_KEY_5, "workspace 5"},
	{SUPER, XKB_KEY_6, "workspace 6"},
	{SUPER, XKB_KEY_7, "workspace 7"},
	{SUPER, XKB_KEY_8, "workspace 8"},
	{SUPER, XKB_KEY_9, "workspace 9"},
	{SHIFT | SUPER, XKB_KEY_1, "workspace take 1"},
	{SHIFT | SUPER, XKB_KEY_2, "workspace take 2"},
	{SHIFT | SUPER, XKB_KEY_3, "workspace take 3"},
	{SHIFT | SUPER, XKB_KEY_4, "workspace take 4"},
	{SHIFT | SUPER, XKB_KEY_5, "workspace take 5"},
	{SHIFT | SUPER, XKB_KEY_6, "workspace take 6"},
	{SHIFT | SUPER, XKB_KEY_7, "workspace take 7"},
	{SHIFT | SUPER, XKB_KEY_8, "workspace take 8"},
	{SHIFT | SUPER, XKB_KEY_9, "workspace take 9"},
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
		return false;
	}
	action_ask(server, shortcut->action);
	return true;
}
