// Scripts ask here for things to be done, and hear what happens: "luminus do", "luminus get" and "luminus watch" come
// through a socket that only the same person can open. A desktop has its own ways, and does not open it.
#ifndef LUMINUS_TALK_H
#define LUMINUS_TALK_H

#include <stdbool.h>
#include <stddef.h>

struct server;

// The socket of the window manager that shows this display of Wayland, or of the one in LUMINUS_SOCKET.
bool talk_path(char path[], size_t size);

// Once WAYLAND_DISPLAY is right.
void talk_start(struct server *server);
void talk_finish(struct server *server);

#endif
