// The keys that belong to the window manager, and what they do.
#ifndef LUMINUS_SHORTCUT_H
#define LUMINUS_SHORTCUT_H

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

struct server;
struct wlr_keyboard;

bool shortcuts_start(void);
void shortcuts_finish(void);

// Back to the usual keys.
void shortcuts_reset(void);
// Such as "super+shift+q" with "close". With "repeat" behind them the keys go on as long as they are held. It takes the
// place of what they did before. What is wrong is in `wrong`, or it is empty.
void shortcut_set(const char *keys, const char *orders, char wrong[]);
// Those that nobody has written down go.
void shortcuts_drop_usual(void);
// The usual keys, as lines that somebody can change.
void shortcuts_print(FILE *file);

// Whether this key of Linux means something together with those that are held down. Then it has been done.
bool shortcut_use(struct server *server, struct wlr_keyboard *keyboard, uint32_t key);
// Super went down and up again, and nothing else meanwhile.
void shortcut_tap(struct server *server);

// Whether this key, the last one that was used, goes on as long as it is held: such as the steps between windows.
bool shortcut_repeats(uint32_t key);

#endif
