// Programs that want somebody to look at one of their windows. It comes to the front only when a person has asked for it,
// such as with a click on a link, and has not gone on to something else since. Otherwise the window calls until it is
// used, and nobody loses the keyboard in the middle of a word.
#ifndef PLUMORA_ATTENTION_H
#define PLUMORA_ATTENTION_H

#include <stdbool.h>

struct server;
struct window;

void attention_start(struct server *server);
void attention_finish(struct server *server);

// The window that is used does not have to call.
void attention_call(struct window *window, bool calls);

#endif
