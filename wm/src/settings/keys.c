#include "settings/keys.h"

#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <wlr/types/wlr_keyboard.h>

#include "base/near.h"
#include "base/words.h"

static const struct {
	const char *name;
	uint32_t modifier;
} modifiers[] = {
	{"super", WLR_MODIFIER_LOGO},
	{"win", WLR_MODIFIER_LOGO},
	{"ctrl", WLR_MODIFIER_CTRL},
	{"control", WLR_MODIFIER_CTRL},
	{"alt", WLR_MODIFIER_ALT},
	{"shift", WLR_MODIFIER_SHIFT},
};

// XKB has a name for every key, but few people know these ones by it.
static const struct {
	const char *name;
	xkb_keysym_t sign;
} names[] = {
	{"return", XKB_KEY_Return},
	{"enter", XKB_KEY_Return},
	{"escape", XKB_KEY_Escape},
	{"esc", XKB_KEY_Escape},
	{"space", XKB_KEY_space},
	{"tab", XKB_KEY_Tab},
	{"backspace", XKB_KEY_BackSpace},
	{"delete", XKB_KEY_Delete},
	{"insert", XKB_KEY_Insert},
	{"home", XKB_KEY_Home},
	{"end", XKB_KEY_End},
	{"page-up", XKB_KEY_Page_Up},
	{"page-down", XKB_KEY_Page_Down},
	{"left", XKB_KEY_Left},
	{"right", XKB_KEY_Right},
	{"up", XKB_KEY_Up},
	{"down", XKB_KEY_Down},
	{"print", XKB_KEY_Print},
	{"menu", XKB_KEY_Menu},
	{"plus", XKB_KEY_plus},
	{"equal", XKB_KEY_equal},
	{"hash", XKB_KEY_numbersign},
	{"volume-up", XKB_KEY_XF86AudioRaiseVolume},
	{"volume-down", XKB_KEY_XF86AudioLowerVolume},
	{"volume-mute", XKB_KEY_XF86AudioMute},
	{"microphone-mute", XKB_KEY_XF86AudioMicMute},
	{"play", XKB_KEY_XF86AudioPlay},
	{"play-next", XKB_KEY_XF86AudioNext},
	{"play-previous", XKB_KEY_XF86AudioPrev},
	{"brightness-up", XKB_KEY_XF86MonBrightnessUp},
	{"brightness-down", XKB_KEY_XF86MonBrightnessDown},
};

#define COUNT(list) (sizeof(list) / sizeof((list)[0]))

xkb_keysym_t keys_sign(struct xkb_keymap *keymap, xkb_keycode_t code, xkb_layout_index_t layout) {
	const xkb_keysym_t *signs;
	return xkb_keymap_key_get_syms_by_level(keymap, code, layout, 0, &signs) > 0 ? signs[0] : XKB_KEY_NoSymbol;
}

// "super+?" is Super, Shift and the key of the slash.
static void without_shift(struct xkb_keymap *english, struct keys *keys) {
	const xkb_keycode_t last = xkb_keymap_max_keycode(english);
	for (xkb_keycode_t code = xkb_keymap_min_keycode(english); code <= last; code++) {
		const xkb_keysym_t *signs, plain = keys_sign(english, code, 0);
		if (plain != XKB_KEY_NoSymbol && plain != keys->sign &&
				xkb_keymap_key_get_syms_by_level(english, code, 0, 1, &signs) == 1 && signs[0] == keys->sign &&
				plain < XKB_KEY_F1) {
			keys->sign = plain;
			keys->modifiers |= WLR_MODIFIER_SHIFT;
			return;
		}
	}
}

static uint32_t modifier_of(const char *name) {
	for (size_t at = 0; at < COUNT(modifiers); at++) {
		if (strcasecmp(modifiers[at].name, name) == 0) {
			return modifiers[at].modifier;
		}
	}
	return 0;
}

static xkb_keysym_t sign_of(const char *name) {
	for (size_t at = 0; at < COUNT(names); at++) {
		if (strcasecmp(names[at].name, name) == 0) {
			return names[at].sign;
		}
	}
	const xkb_keysym_t sign = xkb_keysym_from_name(name, XKB_KEYSYM_CASE_INSENSITIVE);
	if (sign != XKB_KEY_NoSymbol) {
		return xkb_keysym_to_lower(sign);
	}
	// Any letter of any language, such as "ก", which has more than one byte.
	const unsigned char first = (unsigned char)name[0];
	const size_t length = first < 0x80 ? 1 : first >= 0xf0 ? 4 : first >= 0xe0 ? 3 : 2;
	if (strlen(name) != length) {
		return XKB_KEY_NoSymbol;
	}
	uint32_t letter = length == 1 ? first : first & (0xffu >> (length + 1));
	for (size_t at = 1; at < length; at++) {
		letter = letter << 6 | ((unsigned char)name[at] & 0x3f);
	}
	return xkb_keysym_to_lower(xkb_utf32_to_keysym(letter));
}

static void complain(const char *name, bool last, char wrong[]) {
	struct near near = near_to(name);
	for (size_t at = 0; at < COUNT(modifiers); at++) {
		near_try(&near, modifiers[at].name);
	}
	for (size_t at = 0; last && at < COUNT(names); at++) {
		near_try(&near, names[at].name);
	}
	if (near.best != NULL) {
		snprintf(wrong, WORDS_MESSAGE, "There is no key \"%.60s\". Perhaps it is \"%s\"", name, near.best);
	} else {
		snprintf(wrong, WORDS_MESSAGE, "There is no key \"%.60s\"", name);
	}
}

char *keys_read_modifiers(char *text, uint32_t *held, char wrong[]) {
	char *part = text;
	*held = 0;
	wrong[0] = '\0';
	// The last plus may be the key itself, as in "super++".
	for (char *plus = strchr(part, '+'); plus != NULL && plus[1] != '\0' && plus != part; plus = strchr(part, '+')) {
		*plus = '\0';
		const char *name = words_trim(part);
		const uint32_t modifier = modifier_of(name);
		if (modifier == 0) {
			complain(name, false, wrong);
			return part;
		}
		*held |= modifier;
		part = plus + 1;
	}
	return words_trim(part);
}

struct keys keys_read(struct xkb_keymap *english, const char *text, char wrong[]) {
	struct keys keys = {0};
	char copy[128];
	snprintf(copy, sizeof(copy), "%s", text);
	const char *name = keys_read_modifiers(copy, &keys.modifiers, wrong);
	if (wrong[0] != '\0') {
		return keys;
	}
	if (keys.modifiers == 0 && modifier_of(name) == WLR_MODIFIER_LOGO) {
		keys.sign = XKB_KEY_Super_L; // alone, see shortcut_tap
		return keys;
	}
	keys.sign = sign_of(name);
	if (keys.sign == XKB_KEY_NoSymbol) {
		complain(name, true, wrong);
	} else {
		without_shift(english, &keys);
	}
	return keys;
}
