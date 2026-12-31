// Screens that come and go without a cable, for the tests: SIGUSR1 plugs one in, and SIGUSR2 pulls the newest one out.
// Only a window manager that trusts all programs listens to it.
#ifndef PLUMORA_TRIAL_H
#define PLUMORA_TRIAL_H

struct server;

void trial_start(struct server *server);
void trial_finish(struct server *server);

#endif
