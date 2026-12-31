// What a person does with several screens. The next one lies to the right, and after the last one comes the first one.
#ifndef LUMINUS_ACROSS_H
#define LUMINUS_ACROSS_H

#include <stdint.h>

struct server;

// The pointer and the keyboard go there, to where the pointer was before.
void across_go(struct server *server, uint32_t value);
// The window that is used goes to the next screen, or with 1 to the one before.
void across_take(struct server *server, uint32_t back);
// To the one that lies "left", "right", "up" or "down" from here, or has this name.
void across_go_to(struct server *server, const char *name);
void across_take_to(struct server *server, const char *name);
// What this screen and the next one show.
void across_swap(struct server *server, uint32_t value);

#endif
