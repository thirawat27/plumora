#include "screen/away.h"

#include <stdlib.h>
#include <string.h>

#include "screen/mode.h"
#include "screen/workspace.h"

enum {
	MOST = 16, // screens, as many as anybody meets
};

struct away {
	struct wl_list link; // all, the last one first
	char *name;
	struct setup setup;
	struct wl_list spaces;
	unsigned shown; // the number of the workspace
};

static struct wl_list all;

static void forget(struct away *away) {
	struct space *space, *next;
	wl_list_for_each_safe(space, next, &away->spaces, link) {
		wl_list_remove(&space->link);
		free(space->name);
		free(space);
	}
	wl_list_remove(&away->link);
	free(away->name);
	free(away);
}

void away_keep(const char *name, const struct setup *setup, struct wl_list *spaces, unsigned shown) {
	struct away *away = calloc(1, sizeof(*away));
	if (away == NULL || (away->name = strdup(name)) == NULL) {
		free(away);
		return;
	}
	if (all.next == NULL) {
		wl_list_init(&all);
	}
	away->setup = *setup;
	away->shown = shown;
	wl_list_init(&away->spaces);
	wl_list_insert_list(&away->spaces, spaces);
	wl_list_init(spaces);
	wl_list_insert(&all, &away->link);
	if (wl_list_length(&all) > MOST) {
		struct away *oldest = wl_container_of(all.prev, oldest, link);
		forget(oldest);
	}
}

bool away_return(const char *name, struct setup *setup, struct wl_list *spaces, unsigned *shown) {
	struct away *away;
	if (all.next == NULL) {
		return false;
	}
	wl_list_for_each(away, &all, link) {
		if (strcmp(away->name, name) != 0) {
			continue;
		}
		*setup = away->setup;
		*shown = away->shown;
		wl_list_insert_list(spaces, &away->spaces);
		wl_list_init(&away->spaces);
		forget(away);
		return true;
	}
	return false;
}

void away_finish(void) {
	struct away *away, *next;
	if (all.next != NULL) {
		wl_list_for_each_safe(away, next, &all, link) {
			forget(away);
		}
	}
}
