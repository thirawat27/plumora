// Screens that were pulled out: how they were set up and which workspaces they had, until they are plugged in again.
#ifndef LUMINUS_AWAY_H
#define LUMINUS_AWAY_H

#include <stdbool.h>

struct setup;
struct wl_list;

// Takes the workspaces out of this list of struct space. They have no windows any more, and the one with the number
// `shown` was seen.
void away_keep(const char *name, const struct setup *setup, struct wl_list *spaces, unsigned shown);
// Gives a screen of this name back what it had, with its workspaces in an empty list. False when it is new.
bool away_return(const char *name, struct setup *setup, struct wl_list *spaces, unsigned *shown);
void away_finish(void);

#endif
