#include "base/tap.h"

static uint32_t alone; // the key, or 0

void tap_begin(uint32_t key) {
	alone = key;
}

void tap_spoil(void) {
	alone = 0;
}

bool tap_end(uint32_t key) {
	const bool tapped = alone == key && key != 0;
	alone = 0;
	return tapped;
}
