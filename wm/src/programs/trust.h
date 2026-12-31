// The programs that plumora-session has started. They alone may do what could harm the person at the screen, or
// disturb the desktop.
#ifndef LUMINUS_TRUST_H
#define LUMINUS_TRUST_H

#include <stdbool.h>

struct server;
struct wl_client;

// Through this socket come the connections of these programs, each as an open file. Nobody else can reach it.
bool trust_start(struct server *server, int socket);
void trust_finish(struct server *server);

bool trust_has(const struct wl_client *client);

#endif
