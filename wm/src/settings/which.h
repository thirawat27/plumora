// Whether a window is as somebody says: "maximized", "program firefox and not on-top" or "left or right".
#ifndef LUMINUS_WHICH_H
#define LUMINUS_WHICH_H

#include <stdbool.h>
#include <stdio.h>

struct server;
struct window;

bool which_can_read(const char *text);
// Of no window at all nothing is so, except for its workspace and its screen, which are those that are used.
bool which_fits(struct server *server, struct window *window, const char *text);
// The words that there are.
void which_print(FILE *file);

#endif
