#include "input/gesture.h"

#include <math.h>
#include <stdbool.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_pointer.h>
#include <wlr/types/wlr_pointer_gestures_v1.h>
#include <wlr/types/wlr_seat.h>

#include "base/server.h"
#include "base/tap.h"
#include "input/grab.h"
#include "settings/trigger.h"
#include "window/slide.h"

enum {
	CLEAR = 16, // points after which it is clear where the fingers want to go
	SWIPE = 120, // points that are a swipe
	TURN = 15, // degrees after which it is a turn and no pinch
};
static const double CLEAR_SCALE = 0.1, PINCH = 0.25; // how much closer or wider apart, from 1 on

// Who gets it.
enum taker {
	TAKER_NOBODY, // it is over, or has done what it does
	TAKER_LATER, // nobody knows yet what it will be
	TAKER_US,
	TAKER_SLIDE, // the workspaces move with it
	TAKER_PROGRAM,
};

static struct {
	struct server *server;
	struct wlr_pointer_gestures_v1 *programs;

	enum taker taker;
	enum trigger_kind kind; // a swipe or a pinch
	int fingers;
	uint32_t begun; // milliseconds
	double x, y, scale, turn; // since the beginning
	bool lies; // a swipe goes to a side, not up or down
	const struct wlr_seat_client *program; // that has heard of the beginning, only to compare it

	struct wl_listener swipe_begin;
	struct wl_listener swipe_update;
	struct wl_listener swipe_end;
	struct wl_listener pinch_begin;
	struct wl_listener pinch_update;
	struct wl_listener pinch_end;
	struct wl_listener hold_begin;
	struct wl_listener hold_end;
} hand;

// The program below the pointer

static bool still_hears(void) {
	return hand.program != NULL && hand.server->seat->pointer_state.focused_client == hand.program;
}

static void send_begin(void) {
	struct wlr_seat *seat = hand.server->seat;
	hand.program = seat->pointer_state.focused_client;
	if (hand.kind == TRIGGER_SWIPE) {
		wlr_pointer_gestures_v1_send_swipe_begin(hand.programs, seat, hand.begun, (uint32_t)hand.fingers);
	} else {
		wlr_pointer_gestures_v1_send_pinch_begin(hand.programs, seat, hand.begun, (uint32_t)hand.fingers);
	}
}

static void send_update(uint32_t time, double x, double y, double scale, double turn) {
	if (!still_hears()) {
		return;
	}
	if (hand.kind == TRIGGER_SWIPE) {
		wlr_pointer_gestures_v1_send_swipe_update(hand.programs, hand.server->seat, time, x, y);
	} else {
		wlr_pointer_gestures_v1_send_pinch_update(hand.programs, hand.server->seat, time, x, y, scale, turn);
	}
}

static void send_end(uint32_t time, bool cancelled) {
	if (!still_hears()) {
		return;
	}
	if (hand.kind == TRIGGER_SWIPE) {
		wlr_pointer_gestures_v1_send_swipe_end(hand.programs, hand.server->seat, time, cancelled);
	} else {
		wlr_pointer_gestures_v1_send_pinch_end(hand.programs, hand.server->seat, time, cancelled);
	}
}

// With all that has happened while nobody knew whose it is.
static void give_to_program(uint32_t time) {
	hand.taker = TAKER_PROGRAM;
	send_begin();
	send_update(time, hand.x, hand.y, hand.scale, hand.turn);
}

// What it means

static struct trigger swipe_to(int which) {
	return (struct trigger){.kind = TRIGGER_SWIPE, .which = which, .fingers = hand.fingers};
}

static struct trigger trigger_now(void) {
	if (hand.kind == TRIGGER_PINCH) {
		return (struct trigger){TRIGGER_PINCH, .which = hand.scale < 1 ? PINCH_IN : PINCH_OUT, .fingers = hand.fingers};
	}
	return swipe_to(hand.lies ? (hand.x < 0 ? SWIPE_LEFT : SWIPE_RIGHT) : (hand.y < 0 ? SWIPE_UP : SWIPE_DOWN));
}

static bool is_clear(void) {
	if (hypot(hand.x, hand.y) >= CLEAR) {
		return true;
	}
	return hand.kind == TRIGGER_PINCH && (fabs(hand.scale - 1) >= CLEAR_SCALE || fabs(hand.turn) >= TURN);
}

// Fingers that pinch also move and turn a little, but not this much before they pinch.
static bool is_other(void) {
	return hand.kind == TRIGGER_PINCH && fabs(hand.scale - 1) < CLEAR_SCALE;
}

static void find_taker(uint32_t time) {
	if (!is_clear()) {
		return;
	}
	hand.lies = fabs(hand.x) > fabs(hand.y);
	const struct trigger trigger = trigger_now();
	if (is_other() || !trigger_is_set(trigger)) {
		give_to_program(time);
		return;
	}
	// The next workspace lies to the right, so the fingers push this one to the left.
	const bool next = trigger_way(swipe_to(SWIPE_LEFT)) > 0, before = trigger_way(swipe_to(SWIPE_RIGHT)) < 0;
	if (hand.kind == TRIGGER_SWIPE && hand.lies && (hand.x < 0 ? next : before)) {
		hand.taker = TAKER_SLIDE;
		slide_begin(hand.server, before, next);
	} else {
		hand.taker = TAKER_US;
	}
}

static void do_when_far_enough(void) {
	const double way = hand.kind == TRIGGER_PINCH ? fabs(hand.scale - 1) / PINCH :
		fabs(hand.lies ? hand.x : hand.y) / SWIPE;
	if (way >= 1 && trigger_do(hand.server, trigger_now())) {
		hand.taker = TAKER_NOBODY;
	}
}

static void end(uint32_t time, bool cancelled) {
	const enum taker taker = hand.taker;
	if (taker == TAKER_LATER) {
		give_to_program(time);
	}
	if (taker == TAKER_LATER || taker == TAKER_PROGRAM) {
		send_end(time, cancelled);
	} else if (taker == TAKER_SLIDE) {
		slide_let_go(cancelled);
	}
	hand.taker = TAKER_NOBODY;
	hand.program = NULL;
}

static void begin(enum trigger_kind kind, uint32_t fingers, uint32_t time) {
	const struct server *server = hand.server;
	end(time, true); // One on another touchpad.
	tap_spoil();
	hand.kind = kind;
	hand.fingers = (int)fingers;
	hand.begun = time;
	hand.x = hand.y = hand.turn = 0;
	hand.scale = 1;
	const bool free = server->holder == NULL && !server->locked && !grab_is_on() &&
		server->seat->pointer_state.button_count == 0;
	if (free && triggers_want(kind, hand.fingers)) {
		hand.taker = TAKER_LATER;
	} else {
		hand.taker = TAKER_PROGRAM;
		send_begin();
	}
}

static void move(enum trigger_kind kind, uint32_t time, double x, double y, double scale, double turn) {
	if (hand.taker == TAKER_NOBODY || kind != hand.kind) {
		return;
	}
	hand.x += x;
	hand.y += y;
	hand.scale = scale;
	hand.turn += turn;
	if (hand.taker == TAKER_PROGRAM) {
		send_update(time, x, y, scale, turn);
	} else if (hand.taker == TAKER_LATER) {
		find_taker(time);
	}
	if (hand.taker == TAKER_SLIDE) {
		slide_follow(hand.x);
	} else if (hand.taker == TAKER_US) {
		do_when_far_enough();
	}
}

static void on_swipe_begin(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_swipe_begin_event *event = data;
	begin(TRIGGER_SWIPE, event->fingers, event->time_msec);
}

static void on_swipe_update(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_swipe_update_event *event = data;
	move(TRIGGER_SWIPE, event->time_msec, event->dx, event->dy, 1, 0);
}

static void on_swipe_end(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_swipe_end_event *event = data;
	if (hand.kind == TRIGGER_SWIPE) {
		end(event->time_msec, event->cancelled);
	}
}

static void on_pinch_begin(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_pinch_begin_event *event = data;
	begin(TRIGGER_PINCH, event->fingers, event->time_msec);
}

static void on_pinch_update(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_pinch_update_event *event = data;
	move(TRIGGER_PINCH, event->time_msec, event->dx, event->dy, event->scale, event->rotation);
}

static void on_pinch_end(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_pinch_end_event *event = data;
	if (hand.kind == TRIGGER_PINCH) {
		end(event->time_msec, event->cancelled);
	}
}

// Fingers that only rest, such as to stop a page that rolls.
static void on_hold_begin(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_hold_begin_event *event = data;
	wlr_pointer_gestures_v1_send_hold_begin(hand.programs, hand.server->seat, event->time_msec, event->fingers);
}

static void on_hold_end(struct wl_listener *listener, void *data) {
	const struct wlr_pointer_hold_end_event *event = data;
	wlr_pointer_gestures_v1_send_hold_end(hand.programs, hand.server->seat, event->time_msec, event->cancelled);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void gestures_start(struct server *server) {
	hand.server = server;
	hand.programs = wlr_pointer_gestures_v1_create(server->display);
	listen(&server->cursor->events.swipe_begin, &hand.swipe_begin, on_swipe_begin);
	listen(&server->cursor->events.swipe_update, &hand.swipe_update, on_swipe_update);
	listen(&server->cursor->events.swipe_end, &hand.swipe_end, on_swipe_end);
	listen(&server->cursor->events.pinch_begin, &hand.pinch_begin, on_pinch_begin);
	listen(&server->cursor->events.pinch_update, &hand.pinch_update, on_pinch_update);
	listen(&server->cursor->events.pinch_end, &hand.pinch_end, on_pinch_end);
	listen(&server->cursor->events.hold_begin, &hand.hold_begin, on_hold_begin);
	listen(&server->cursor->events.hold_end, &hand.hold_end, on_hold_end);
}

void gestures_finish(struct server *server) {
	wl_list_remove(&hand.swipe_begin.link);
	wl_list_remove(&hand.swipe_update.link);
	wl_list_remove(&hand.swipe_end.link);
	wl_list_remove(&hand.pinch_begin.link);
	wl_list_remove(&hand.pinch_update.link);
	wl_list_remove(&hand.pinch_end.link);
	wl_list_remove(&hand.hold_begin.link);
	wl_list_remove(&hand.hold_end.link);
}
