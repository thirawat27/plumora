// What there is now, as JSON for scripts: windows, workspaces and screens.
#ifndef LUMINUS_STATE_H
#define LUMINUS_STATE_H

#include <stdbool.h>

struct server;
struct text;
struct window;

void state_add_window(struct text *text, struct window *window);
void state_add_windows(struct text *text, struct server *server);
// With their workspaces.
void state_add_screens(struct text *text, struct server *server);

// Gives the keyboard to the window with this identifier, or to one of the program, where * stands for any letters. When
// one of them has it, the next one gets it. False when there is none.
bool state_use(struct server *server, const char *which);

#endif
