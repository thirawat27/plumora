// Tells what changes, a line of JSON for each thing. As long as nobody listens there is nothing to do.
#ifndef LUMINUS_WATCH_H
#define LUMINUS_WATCH_H

struct server;
struct text;

typedef void (*watch_hear)(const char *line);

void watch_start(struct server *server);
void watch_finish(struct server *server);

// From now on this hears of everything that changes, until the end.
void watch_begin(watch_hear hear);
void watch_end(void);
// Everything as it is now, for somebody who begins to listen.
void watch_tell(struct text *text);

#endif
