// Three or four fingers on a touchpad: they swipe or pinch. What means something here is done, and everything else goes
// to the program below the pointer, as a whole.
#ifndef LUMINUS_GESTURE_H
#define LUMINUS_GESTURE_H

struct server;

void gestures_start(struct server *server);
void gestures_finish(struct server *server);

#endif
