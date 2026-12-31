// Screens that nobody has on the table: a program sends their picture somewhere else, such as to a tablet.
#ifndef LUMINUS_EXTRA_H
#define LUMINUS_EXTRA_H

#include <stdint.h>

struct server;

void extra_add(struct server *server, int width, int height);
// The one that was added last.
void extra_remove(struct server *server, uint32_t value);

#endif
