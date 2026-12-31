// A glass over the whole screen where the pointer is: what is near the pointer is seen larger, and the pointer moves
// the glass along.
#ifndef LUMINUS_ZOOM_H
#define LUMINUS_ZOOM_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct wlr_scene_output;

void zoom_start(struct server *server);
void zoom_finish(struct server *server);

bool zoom_is_on(void);
// As large as it was the last time.
void zoom_set(bool on);
// A step nearer, or with 1 a step back, until all is as usual again.
void zoom_step(struct server *server, uint32_t back);

// Draws this screen in place of the scene. False when it is not the one with the glass.
bool zoom_draw(struct wlr_scene_output *scene_output);

#endif
