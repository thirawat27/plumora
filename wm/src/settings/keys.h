// The names of keys, as people write them: "super+shift+q", "alt+tab" or "volume-up".
#ifndef LUMINUS_KEYS_H
#define LUMINUS_KEYS_H

#include <stdbool.h>
#include <stdint.h>
#include <xkbcommon/xkbcommon.h>

struct keys {
	uint32_t modifiers; // enum wlr_keyboard_modifier
	xkb_keysym_t sign; // without Shift
};

// The English layout says what the same key is without Shift. What is wrong is in `wrong`, or it is empty.
struct keys keys_read(struct xkb_keymap *english, const char *text, char wrong[]);
// Only the part before the last plus, such as "super+shift+" of "super+shift+left". Returns what comes after it, in
// place.
char *keys_read_modifiers(char *text, uint32_t *held, char wrong[]);
xkb_keysym_t keys_sign(struct xkb_keymap *keymap, xkb_keycode_t code, xkb_layout_index_t layout);

#endif
