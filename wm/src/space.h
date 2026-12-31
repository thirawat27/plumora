// The workspaces of the screens: which one a key means, and the bar that shows them with ext-workspace-v1.
#ifndef PLUMORA_SPACE_H
#define PLUMORA_SPACE_H

#include <stdint.h>

struct server;

void spaces_start(struct server *server);
void spaces_finish(struct server *server);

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
