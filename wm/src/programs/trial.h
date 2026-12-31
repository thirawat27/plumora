// Screens that come and go without a cable, for the tests: SIGUSR1 plugs one in, and SIGUSR2 pulls the newest one out.
// And fingers, a touchpad and a pen, with luminus_trial_v1. Only a window manager that trusts all programs has it.
#ifndef LUMINUS_TRIAL_H
#define LUMINUS_TRIAL_H

struct server;

void trial_start(struct server *server);
void trial_finish(struct server *server);

#endif
