// A touchscreen. Programs that know fingers get them as they are. For all others, and on the titles of windows, one finger
// does what a mouse does: a tap is a click, and a finger that rests is a click with the right button.
#ifndef PLUMORA_TOUCH_H
#define PLUMORA_TOUCH_H

struct server;

void touch_start(struct server *server);
void touch_finish(struct server *server);

#endif
