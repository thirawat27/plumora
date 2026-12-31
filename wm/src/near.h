// Finds what somebody meant who has mistyped a name.
#ifndef LUMINUS_NEAR_H
#define LUMINUS_NEAR_H

struct near {
	const char *given;
	const char *best; // or NULL as long as nothing is near enough
	int away; // how many letters are different
};

struct near near_to(const char *given);
void near_try(struct near *near, const char *name);

#endif
