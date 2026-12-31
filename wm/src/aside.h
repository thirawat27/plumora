// Windows that somebody has put aside, such as a player or notes: one key shows them wherever the person is, and hides
// them again.
#ifndef PLUMORA_ASIDE_H
#define PLUMORA_ASIDE_H

#include <stdint.h>

struct server;
struct window;

// The window that is used is put aside, or stays here from now on.
void aside_change(struct server *server, uint32_t value);
// All of them come to the workspace that is used, or go.
void aside_show(struct server *server, uint32_t value);
// Somebody wants to see this window, and it gets the keyboard. One that is put aside comes here, and others are looked
// for where they are.
void aside_use(struct window *window);

#endif
