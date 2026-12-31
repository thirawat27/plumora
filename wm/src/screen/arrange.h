// Lets the settings arrange the screens, with wlr-output-management.
#ifndef LUMINUS_ARRANGE_H
#define LUMINUS_ARRANGE_H

struct server;

void arrange_start(struct server *server);
void arrange_finish(struct server *server);

#endif
