// What programs may use without the window manager taking a part in it, and the clipboard.
#ifndef LUMINUS_PROGRAMS_H
#define LUMINUS_PROGRAMS_H

struct server;

void programs_start(struct server *server);
void programs_finish(struct server *server);

#endif
