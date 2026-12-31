// Everything that somebody can ask for has one name here. Keys, fingers, corners and all other ways to ask use these names,
// so that they have to be learned only once.
#ifndef LUMINUS_ACTION_H
#define LUMINUS_ACTION_H

#include <stdbool.h>

struct action;
struct server;

// Such as "workspace next", or with a number "workspace 3". NULL when the window manager knows nothing of that name.
const struct action *action_find(const char *name);
void action_do(struct server *server, const struct action *action);
// Does it, or asks the desktop for what the window manager does not know, such as "overview".
void action_ask(struct server *server, const char *name);

#endif
