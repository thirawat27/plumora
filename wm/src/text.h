// A text that grows, and JSON in it.
#ifndef LUMINUS_TEXT_H
#define LUMINUS_TEXT_H

#include <stdbool.h>
#include <stddef.h>

struct text {
	char *bytes; // ends with a zero, or is NULL as long as there is nothing
	size_t length, size;
	bool failed; // there was no memory, and something is missing
};

void text_finish(struct text *text);
void text_add_bytes(struct text *text, const char *bytes, size_t length);
void text_add(struct text *text, const char *format, ...) __attribute__((format(printf, 2, 3)));
// Between quotes, and also right when it was no text at all. NULL is an empty one.
void text_add_quoted(struct text *text, const char *value);

#endif
