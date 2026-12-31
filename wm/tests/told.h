// A program that draws no titles, but hears what they would be: which windows call for somebody.
#ifndef LUMINUS_TEST_TOLD_H
#define LUMINUS_TEST_TOLD_H

#include <stdbool.h>

struct program;

void told_start(struct program *program);
// Whether the window with this title calls. There has to be one.
bool told_calls(const char *title);

#endif
