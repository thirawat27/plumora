// The windows of programs that speak Wayland.
#ifndef LUMINUS_XDG_H
#define LUMINUS_XDG_H

struct server;

void xdg_start(struct server *server);
void xdg_finish(struct server *server);

#endif
