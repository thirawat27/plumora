// Moving and resizing the window that is used with the keys, for those who cannot or do not want to use a mouse. The
// arrows change it, Enter keeps that, and Escape takes it back.
#ifndef PLUMORA_ADJUST_H
#define PLUMORA_ADJUST_H

#include <stdbool.h>
#include <stdint.h>
#include <xkbcommon/xkbcommon.h>

struct server;
struct window;

enum adjust {
	ADJUST_PLACE,
	ADJUST_SIZE,
};

void adjust_begin(struct window *window, enum adjust what);
// While somebody does it every key belongs to it, but not together with Alt or Super. False when it is not for it.
// With fine the arrows go by single points.
bool adjust_press(xkb_keysym_t sign, bool fine, bool with_others);
bool adjust_is_on(void);
// All stays as it is now.
void adjust_end(void);

#endif
