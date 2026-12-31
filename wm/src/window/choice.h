// Alt+Tab: as long as Alt is held one window after the other can be chosen, and the one that is chosen in the end is
// used. Nothing moves before that, so that Escape leaves all as it was. server.events.choice_change tells of it.
#ifndef LUMINUS_CHOICE_H
#define LUMINUS_CHOICE_H

#include <stdbool.h>
#include <stdint.h>
#include <xkbcommon/xkbcommon.h>

struct server;
struct window;

enum {
	CHOICE_BACK = 1, // to the one that has waited longest
	CHOICE_SAME = 2, // only windows of the program that is used
	// These are said when somebody begins to choose, and stay so until the end.
	CHOICE_ALL = 4, // also windows of workspaces that are not seen
	CHOICE_HERE = 8, // only those of this screen
};

// Begins to choose, or goes on to the next window.
void choice_step(struct server *server, uint32_t ways);
// Uses another window at once: the one that was used before this one, or with CHOICE_BACK the one that has waited
// longest, so that all of them have their turn.
void choice_go(struct server *server, uint32_t ways);
// While somebody chooses, every key means something here. False when nobody does.
bool choice_press(xkb_keysym_t sign, bool shift);
bool choice_is_open(void);
// The one that is chosen now, or NULL while nobody chooses, and those that it can be.
struct window *choice_window(void);
bool choice_has(struct window *window);
// Alt was let go.
void choice_end(void);
// All stays as it was.
void choice_cancel(void);

#endif
