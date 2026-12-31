#include "settings/shortcut.h"

#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "base/words.h"
#include "settings/action.h"
#include "settings/keys.h"
#include "window/adjust.h"
#include "window/choice.h"
#include "window/window.h"

enum {
	SHIFT = WLR_MODIFIER_SHIFT,
	CTRL = WLR_MODIFIER_CTRL,
	ALT = WLR_MODIFIER_ALT,
	SUPER = WLR_MODIFIER_LOGO,
};

// The keys of Plumora 0.4.0, and others that people know from Windows.
static const struct {
	const char *keys, *orders;
} usual[] = {
	{"super", "launcher"},
	{"super+return", "terminal"},
	{"super+space", "layout next"},
	{"super+shift+space", "layout previous"},
	{"print", "picture"},
	{"volume-up repeat", "volume up"},
	{"volume-down repeat", "volume down"},
	{"volume-mute", "volume mute"},
	{"microphone-mute", "microphone mute"},
	{"brightness-up repeat", "brightness up"},
	{"brightness-down repeat", "brightness down"},
	{"play", "play"},
	{"play-next", "play next"},
	{"play-previous", "play previous"},
	{"alt+tab", "windows next"},
	{"alt+shift+tab", "windows previous"},
	{"alt+`", "windows same next"},
	{"alt+shift+`", "windows same previous"},
	{"alt+f4", "close"},
	{"alt+space", "menu"},
	{"alt+f7", "move"},
	{"alt+f8", "resize"},
	{"super+d", "show-desktop"},
	{"super+ctrl+t", "on-top"},
	{"super+ctrl+a", "everywhere"},
	{"super+ctrl+up", "roll"},
	{"super+ctrl+down", "unroll"},
	{"super+left", "snap left"},
	{"super+right", "snap right"},
	{"super+up", "snap up"},
	{"super+down", "snap down"},
	{"super+t", "arrange next"},
	{"super+f", "float"},
	{"super+w", "widen"},
	{"super+j", "join"},
	{"super+alt+left", "look left"},
	{"super+alt+right", "look right"},
	{"super+alt+up", "look up"},
	{"super+alt+down", "look down"},
	{"super+s", "aside show"},
	{"super+alt+s", "aside"},
	{"super+g", "tabs"},
	{"super+page-down", "tab next"},
	{"super+page-up", "tab previous"},
	{"super+shift+page-down", "tab take next"},
	{"super+shift+page-up", "tab take previous"},
	{"super+ctrl+left", "workspace previous"},
	{"super+ctrl+right", "workspace next"},
	{"super+ctrl+shift+left", "workspace take previous"},
	{"super+ctrl+shift+right", "workspace take next"},
	{"super+ctrl+d", "workspace add"},
	{"super+ctrl+f4", "workspace remove"},
	{"super+`", "screen next"},
	{"super+o", "screen take next"},
	{"super+shift+o", "screen swap"},
	{"super+shift+right", "screen take next"},
	{"super+shift+left", "screen take previous"},
	{"super+p", "stage"},
	{"super+shift+p", "stage hold"},
	{"super+1", "workspace 1"},
	{"super+2", "workspace 2"},
	{"super+3", "workspace 3"},
	{"super+4", "workspace 4"},
	{"super+5", "workspace 5"},
	{"super+6", "workspace 6"},
	{"super+7", "workspace 7"},
	{"super+8", "workspace 8"},
	{"super+9", "workspace 9"},
	{"super+shift+1", "workspace take 1"},
	{"super+shift+2", "workspace take 2"},
	{"super+shift+3", "workspace take 3"},
	{"super+shift+4", "workspace take 4"},
	{"super+shift+5", "workspace take 5"},
	{"super+shift+6", "workspace take 6"},
	{"super+shift+7", "workspace take 7"},
	{"super+shift+8", "workspace take 8"},
	{"super+shift+9", "workspace take 9"},
};

struct shortcut {
	struct wl_list link;
	struct keys keys;
	bool repeats;
	bool usual; // nobody has written it down
	struct orders *orders;
};

static struct wl_list all;
static struct xkb_keymap *english;
static bool goes_on; // the last one that was used repeats

bool shortcuts_start(void) {
	const struct xkb_rule_names names = {.layout = "us"};
	struct xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
	english = context != NULL ? xkb_keymap_new_from_names(context, &names, XKB_KEYMAP_COMPILE_NO_FLAGS) : NULL;
	xkb_context_unref(context);
	wl_list_init(&all);
	if (english == NULL) {
		wlr_log(WLR_ERROR, "Shortcuts need the English layout, which is not installed");
		return false;
	}
	shortcuts_reset();
	return true;
}

static void drop(struct shortcut *shortcut) {
	wl_list_remove(&shortcut->link);
	orders_free(shortcut->orders);
	free(shortcut);
}

static void drop_all(bool only_usual) {
	struct shortcut *shortcut, *next;
	wl_list_for_each_safe(shortcut, next, &all, link) {
		if (shortcut->usual || !only_usual) {
			drop(shortcut);
		}
	}
}

void shortcuts_finish(void) {
	drop_all(false);
	xkb_keymap_unref(english);
	english = NULL;
}

static struct shortcut *find(uint32_t modifiers, xkb_keysym_t sign) {
	struct shortcut *shortcut;
	wl_list_for_each(shortcut, &all, link) {
		if (shortcut->keys.modifiers == modifiers && shortcut->keys.sign == sign) {
			return shortcut;
		}
	}
	return NULL;
}

static void set(const char *text, const char *orders, bool is_usual, char wrong[]) {
	char copy[128];
	snprintf(copy, sizeof(copy), "%s", text);
	char *option = strrchr(copy, ' ');
	const bool repeats = option != NULL && strcasecmp(option + 1, "repeat") == 0;
	if (repeats) {
		*option = '\0';
	}
	const struct keys keys = keys_read(english, copy, wrong);
	struct orders *read = wrong[0] == '\0' ? orders_read(orders, wrong) : NULL;
	struct shortcut *shortcut = read != NULL ? calloc(1, sizeof(*shortcut)) : NULL;
	if (shortcut == NULL) {
		orders_free(read);
		return;
	}
	struct shortcut *last = find(keys.modifiers, keys.sign);
	if (last != NULL) {
		drop(last);
	}
	*shortcut = (struct shortcut){.keys = keys, .repeats = repeats, .usual = is_usual, .orders = read};
	wl_list_insert(&all, &shortcut->link);
}

void shortcut_set(const char *keys, const char *orders, char wrong[]) {
	set(keys, orders, false, wrong);
}

void shortcuts_reset(void) {
	drop_all(false);
	char wrong[WORDS_MESSAGE];
	for (size_t at = 0; at < sizeof(usual) / sizeof(usual[0]); at++) {
		set(usual[at].keys, usual[at].orders, true, wrong);
		if (wrong[0] != '\0') {
			wlr_log(WLR_ERROR, "%s: %s", usual[at].keys, wrong);
		}
	}
}

void shortcuts_drop_usual(void) {
	drop_all(true);
}

void shortcuts_print(FILE *file) {
	for (size_t at = 0; at < sizeof(usual) / sizeof(usual[0]); at++) {
		fprintf(file, "#key %-24s = %s\n", usual[at].keys, usual[at].orders);
	}
}

bool shortcut_repeats(uint32_t key) {
	static const xkb_keysym_t steps[] = {XKB_KEY_Left, XKB_KEY_Right, XKB_KEY_Up, XKB_KEY_Down, XKB_KEY_Tab, XKB_KEY_grave};
	const xkb_keysym_t sign = keys_sign(english, key + 8, 0);
	bool is_step = false;
	for (size_t at = 0; at < sizeof(steps) / sizeof(steps[0]); at++) {
		is_step = is_step || sign == steps[at];
	}
	return goes_on || (is_step && (choice_is_open() || adjust_is_on()));
}

// Somebody has given all keys to the window that is used, except for the one that takes them back.
static bool belongs_to_window(const struct server *server, const struct shortcut *shortcut) {
	return server->active != NULL && server->active->takes_keys && !orders_give_keys_back(shortcut->orders);
}

bool shortcut_use(struct server *server, struct wlr_keyboard *keyboard, uint32_t key) {
	const uint32_t modifiers = wlr_keyboard_get_modifiers(keyboard) & (SHIFT | CTRL | ALT | SUPER);
	// The numbers of Linux begin 8 below those of XKB.
	const xkb_keycode_t code = key + 8;
	const xkb_keysym_t plain = keys_sign(english, code, 0);
	goes_on = false;
	if (choice_press(plain, (modifiers & SHIFT) != 0) ||
			adjust_press(plain, (modifiers & (SHIFT | CTRL)) != 0, (modifiers & (ALT | SUPER)) != 0)) {
		return true;
	}
	const xkb_layout_index_t layout = xkb_state_key_get_layout(keyboard->xkb_state, code);
	const xkb_keysym_t sign = keys_sign(keyboard->keymap, code, layout);
	if (plain == XKB_KEY_Super_L || plain == XKB_KEY_Super_R) {
		return false; // This is for shortcut_tap.
	}
	const struct shortcut *shortcut = find(modifiers, sign);
	// Where the key has no Latin letter, as in Thai, it counts as the one at this place of an English keyboard. The same
	// goes for the digits in France, which need Shift there.
	if (shortcut == NULL && (sign < XKB_KEY_a || sign > XKB_KEY_z)) {
		shortcut = find(modifiers, plain);
	}
	if (shortcut == NULL || belongs_to_window(server, shortcut)) {
		return false;
	}
	goes_on = shortcut->repeats;
	orders_do(server, shortcut->orders);
	return true;
}

void shortcut_tap(struct server *server) {
	const struct shortcut *shortcut = find(0, XKB_KEY_Super_L);
	if (shortcut != NULL && !belongs_to_window(server, shortcut)) {
		orders_do(server, shortcut->orders);
	}
}
