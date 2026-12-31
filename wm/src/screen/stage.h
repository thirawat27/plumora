// A stage is a screen that others look at, such as a projector: only windows and the picture behind them are on it. Its
// picture can stand still, while the next window is prepared.
#ifndef LUMINUS_STAGE_H
#define LUMINUS_STAGE_H

#include <stdint.h>

struct server;

void stage_start(struct server *server);
void stage_finish(struct server *server);

// The screen that is used becomes the stage, or is one no longer. The only screen never is one.
void stage_change(struct server *server, uint32_t value);
void stage_hold(struct server *server, uint32_t value);

// No picture stands still any more.
void stage_let_go(struct server *server);

#endif
