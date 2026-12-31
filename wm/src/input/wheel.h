// The ball or the mouse turns the wheel instead of moving the pointer, for those that have no wheel.
#ifndef LUMINUS_WHEEL_H
#define LUMINUS_WHEEL_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct wlr_pointer_motion_event;

bool wheel_is_on(void);
void wheel_set(bool on);
// False when the pointer has to move as usual.
bool wheel_turn(struct server *server, const struct wlr_pointer_motion_event *event);

#endif
