// What the program does instead of being a window manager: "luminus check" and others.
#ifndef LUMINUS_COMMAND_H
#define LUMINUS_COMMAND_H

#include <stdbool.h>

// Whether the words were one of these. Then it is done, and the program ends with this code.
bool command_do(int count, char *words[], int *code);

#endif
