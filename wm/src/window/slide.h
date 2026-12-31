// The workspaces of a screen that move along with the fingers on a touchpad, as a row in which they lie side by side.
#ifndef LUMINUS_SLIDE_H
#define LUMINUS_SLIDE_H

#include <stdbool.h>

struct server;

void slides_start(struct server *server);
void slides_finish(struct server *server);

// The screen that was used last begins. It can go to the workspace before this one, to the next one, or to both.
void slide_begin(struct server *server, bool before, bool next);
// So far the fingers have moved to the right since the beginning, or with less than 0 to the left.
void slide_follow(double across);
// They are gone. The screen shows the workspace that they went to, or goes back when that was not far enough.
void slide_let_go(bool cancelled);

#endif
