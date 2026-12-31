// What can be done with the window that is used: the part of action.c that is about one window.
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
void deed_center(struct server *server, uint32_t value);

// These take one of enum change.
void deed_maximize(struct server *server, uint32_t change);
void deed_fullscreen(struct server *server, uint32_t change);
void deed_hide(struct server *server, uint32_t change);
void deed_on_top(struct server *server, uint32_t change);
void deed_everywhere(struct server *server, uint32_t change);
void deed_aside(struct server *server, uint32_t change);
void deed_float(struct server *server, uint32_t change);
void deed_title(struct server *server, uint32_t change);

// "800x600" or "50%x100%" of the screen, and "100 50" or "0% 50%" from the corner of its free part. The word is checked
// when it is read, without a server.
bool deed_can_size(const char *text);
void deed_size(struct server *server, const char *text);
bool deed_can_place(const char *text);
void deed_place(struct server *server, const char *text);

#endif
