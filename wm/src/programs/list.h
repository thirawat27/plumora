// The list of windows for the bar and the overview: they see its names and pictures and can ask for a window.
#ifndef LUMINUS_LIST_H
#define LUMINUS_LIST_H

struct server;

void list_start(struct server *server);
void list_finish(struct server *server);

#endif
