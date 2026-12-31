// What can be done with the window that an action is about: the part of action.c without numbers. See bounds.h.
#ifndef LUMINUS_DEED_H
#define LUMINUS_DEED_H

#include <stdbool.h>
#include <stdint.h>

struct server;

// For what is either so or not.
enum change {
	CHANGE_OTHER, // whatever it is not now
	CHANGE_ON,
	CHANGE_OFF,
};

void deed_close(struct server *server, uint32_t value);
void deed_menu(struct server *server, uint32_t value);
void deed_snap(struct server *server, uint32_t direction); // enum wlr_edges
void deed_adjust(struct server *server, uint32_t what); // enum adjust
void deed_roll(struct server *server, uint32_t rolled);
// Back to where it was before it filled something.
void deed_back(struct server *server, uint32_t value);
void deed_raise(struct server *server, uint32_t value);
void deed_lower(struct server *server, uint32_t value);
// Its program ends without being asked first.
void deed_kill(struct server *server, uint32_t value);

// Not about the window that is used, but about which one that is: the one below the pointer, or none.
void deed_look_at_pointer(struct server *server, uint32_t value);
void deed_look_nowhere(struct server *server, uint32_t value);
void deed_hide_pointer(struct server *server, uint32_t value);

// These take one of enum change.
void deed_maximize(struct server *server, uint32_t change);
void deed_fullscreen(struct server *server, uint32_t change);
void deed_hide(struct server *server, uint32_t change);
void deed_on_top(struct server *server, uint32_t change);
void deed_everywhere(struct server *server, uint32_t change);
void deed_aside(struct server *server, uint32_t change);
void deed_float(struct server *server, uint32_t change);
void deed_title(struct server *server, uint32_t change);
void deed_maximize_across(struct server *server, uint32_t change);
void deed_maximize_down(struct server *server, uint32_t change);
void deed_on_bottom(struct server *server, uint32_t change);
void deed_fixed(struct server *server, uint32_t change);
void deed_wishes(struct server *server, uint32_t change);
void deed_listed(struct server *server, uint32_t change);
void deed_choosable(struct server *server, uint32_t change);
void deed_all_keys(struct server *server, uint32_t change);
void deed_wheel(struct server *server, uint32_t change);
void deed_zoom(struct server *server, uint32_t change);

#endif
