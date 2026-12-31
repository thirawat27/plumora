// The keys that belong to the window manager, and what they do.
#ifndef PLUMORA_SHORTCUT_H
#define PLUMORA_SHORTCUT_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct wlr_keyboard;

bool shortcuts_start(void);
void shortcuts_finish(void);

// Whether this key of Linux means something together with those that are held down. Then it has been done.
bool shortcut_use(struct server *server, struct wlr_keyboard *keyboard, uint32_t key);

// Whether this key goes on as long as it is held: the steps between windows, and those of a window that is moved.
bool shortcut_repeats(uint32_t key);

#endif
