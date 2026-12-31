// The screens: they are switched on as they come, side by side.
#ifndef PLUMORA_SCREEN_H
#define PLUMORA_SCREEN_H

struct server;

void screens_start(struct server *server);
void screens_finish(struct server *server);

#endif
