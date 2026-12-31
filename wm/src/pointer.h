// The mouse, and what lies below it.
#ifndef LUMINUS_POINTER_H
#define LUMINUS_POINTER_H

#include <stdbool.h>
#include <stdint.h>

struct server;

void pointer_start(struct server *server);
void pointer_finish(struct server *server);
// Something else, such as a finger, does what a mouse would do.
void pointer_put(struct server *server, double x, double y, uint32_t time);
void pointer_button(struct server *server, uint32_t button, bool down, uint32_t time);
void pointer_go(struct server *server, double x, double y);

#endif
