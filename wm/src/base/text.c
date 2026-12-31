#include "base/text.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void text_finish(struct text *text) {
	free(text->bytes);
	*text = (struct text){0};
}

static bool reserve(struct text *text, size_t more) {
	const size_t needed = text->length + more + 1;
	if (needed > text->size) {
		const size_t size = needed > 2 * text->size ? needed : 2 * text->size;
		char *bytes = realloc(text->bytes, size);
		if (bytes == NULL) {
			text->failed = true;
			return false;
		}
		text->bytes = bytes;
		text->size = size;
	}
	return true;
}

void text_add_bytes(struct text *text, const char *bytes, size_t length) {
	if (reserve(text, length)) {
		memcpy(text->bytes + text->length, bytes, length);
		text->length += length;
		text->bytes[text->length] = '\0';
	}
}

void text_add(struct text *text, const char *format, ...) {
	va_list values;
	va_start(values, format);
	const int length = vsnprintf(NULL, 0, format, values);
	va_end(values);
	if (length < 0 || !reserve(text, (size_t)length)) {
		return;
	}
	va_start(values, format);
	vsnprintf(text->bytes + text->length, (size_t)length + 1, format, values);
	va_end(values);
	text->length += (size_t)length;
}

// How many bytes the letter has that begins here, or 0 when this is not UTF-8.
static size_t letter(const unsigned char *at) {
	const size_t length = at[0] < 0x80 ? 1 : at[0] >= 0xc2 && at[0] < 0xe0 ? 2 : (at[0] & 0xf0) == 0xe0 ? 3 :
		at[0] >= 0xf0 && at[0] < 0xf5 ? 4 : 0;
	for (size_t next = 1; next < length; next++) {
		if ((at[next] & 0xc0) != 0x80) {
			return 0;
		}
	}
	const bool too_long = (at[0] == 0xe0 && at[1] < 0xa0) || (at[0] == 0xf0 && at[1] < 0x90);
	const bool no_letter = (at[0] == 0xed && at[1] >= 0xa0) || (at[0] == 0xf4 && at[1] >= 0x90);
	return too_long || no_letter ? 0 : length;
}

void text_add_quoted(struct text *text, const char *value) {
	text_add_bytes(text, "\"", 1);
	for (const char *at = value != NULL ? value : ""; *at != '\0';) {
		const size_t length = letter((const unsigned char *)at);
		if (*at == '"' || *at == '\\') {
			text_add(text, "\\%c", *at);
		} else if ((unsigned char)*at < 0x20) {
			text_add(text, "\\u%04x", (unsigned)*at);
		} else if (length == 0) {
			text_add(text, "\\ufffd");
		} else {
			text_add_bytes(text, at, length);
		}
		at += length > 0 ? length : 1;
	}
	text_add_bytes(text, "\"", 1);
}
