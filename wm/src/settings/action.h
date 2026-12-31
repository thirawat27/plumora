// Everything that somebody can ask for has one name here. Keys, fingers, corners and all other ways to ask use these names,
// so that they have to be learned only once.
#ifndef LUMINUS_ACTION_H
#define LUMINUS_ACTION_H

#include <stdbool.h>
#include <stdio.h>

struct near;
struct server;
struct window;

// One or more things to do after each other.
struct orders;

// Such as "workspace next" or "tabs, maximize". What stands behind "run" is a line for the shell, to its end, and "if",
// "each" and "else" have more of the same behind them. NULL when
// there is something wrong with it, and then `wrong` says what.
struct orders *orders_read(const char *text, char wrong[]);
// Whether this one thing has a name.
bool orders_known(const char *text);
// Whether it goes on to the end of its line, as "run" does, so that the commas in it are its own.
bool orders_take_all(const char *text);
// Whether they are for a window that gets all keys as well, as its only way out.
bool orders_give_keys_back(const struct orders *orders);
void orders_free(struct orders *orders);
void orders_do(struct server *server, const struct orders *orders);
// The same for a window that has just come: "maximize" makes it so, also when it already is.
void orders_do_new(struct server *server, const struct orders *orders);

// The same from a button that is held on this window, which is used: "move" and "resize" go on until it is let go.
// False, and nothing has happened, when they are to do that beside all windows, with NULL.
bool orders_do_held(struct server *server, struct window *window, const struct orders *orders);
// 1 when they only go to the next workspace, -1 when to the one before, and otherwise 0.
int orders_way(const struct orders *orders);

// A list of all of them for people, with what they do.
void actions_print(FILE *file);

#endif
