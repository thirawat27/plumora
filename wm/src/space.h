// The workspaces of the screens: which one a key means, and the bar that shows them with ext-workspace-v1.
#ifndef LUMINUS_SPACE_H
#define LUMINUS_SPACE_H

#include <stdint.h>

struct screen;
struct server;
struct space;

void spaces_start(struct server *server);
void spaces_finish(struct server *server);

enum {
	SPACES_MOST = 32, // on one screen, so that no program can fill the memory with them
};

// The workspace with this number, from 1 on. Those that are missing up to it are made.
struct space *spaces_reach(struct screen *screen, unsigned number);

// All of these are about the screen that was used last. The first workspace has the number 1.
void space_go(struct server *server, uint32_t number);
void space_go_left(struct server *server, uint32_t value);
void space_go_right(struct server *server, uint32_t value);
// With the window that is used.
void space_take(struct server *server, uint32_t number);
void space_take_left(struct server *server, uint32_t value);
void space_take_right(struct server *server, uint32_t value);

// A new one at the end, which is shown at once.
void space_add(struct server *server, uint32_t value);
// The one that is shown goes, and its windows come to the one before it. The last one stays.
void space_remove(struct server *server, uint32_t value);

#endif
