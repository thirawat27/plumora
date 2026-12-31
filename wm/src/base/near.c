#include "base/near.h"

#include <string.h>

enum { LONGEST = 48 };

static int least(int one, int other) {
	return one < other ? one : other;
}

// How many letters have to be put in, taken out or changed to get from one word to the other.
static int distance(const char *one, const char *other) {
	const size_t across = strlen(one), down = strlen(other);
	if (across >= LONGEST || down >= LONGEST) {
		return LONGEST;
	}
	int row[LONGEST];
	for (size_t x = 0; x <= across; x++) {
		row[x] = (int)x;
	}
	for (size_t y = 1; y <= down; y++) {
		int corner = row[0];
		row[0] = (int)y;
		for (size_t x = 1; x <= across; x++) {
			const int above = row[x];
			row[x] = least(least(above, row[x - 1]) + 1, corner + (one[x - 1] != other[y - 1]));
			corner = above;
		}
	}
	return row[across];
}

struct near near_to(const char *given) {
	// A third of the letters may be wrong.
	return (struct near){.given = given, .away = (int)strlen(given) / 3 + 2};
}

void near_try(struct near *near, const char *name) {
	const int away = distance(near->given, name);
	if (away < near->away) {
		near->away = away;
		near->best = name;
	}
}
