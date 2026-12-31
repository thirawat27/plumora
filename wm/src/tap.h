// Whether a key was tapped alone: it went down and up again, and nothing else happened meanwhile.
#ifndef LUMINUS_TAP_H
#define LUMINUS_TAP_H

#include <stdbool.h>
#include <stdint.h>

// This key went down, and no other one is down.
void tap_begin(uint32_t key);
// Something else happened, such as another key or a click.
void tap_spoil(void);
// This key went up. Whether it was tapped.
bool tap_end(uint32_t key);

#endif
