// Screens that were pulled out: how they were set up and which workspaces they had, until they are plugged in again.
#ifndef PLUMORA_AWAY_H
#define PLUMORA_AWAY_H

#include <stdbool.h>

struct screen;

// Takes its workspaces from it, which have no windows any more.
void away_keep(struct screen *screen);
// Gives a screen of this name back what it had. False when it is new.
bool away_return(struct screen *screen);
void away_finish(void);

#endif
