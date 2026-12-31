#include "base/words.h"

#include <ctype.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

static bool is_room(char letter) {
	return letter == ' ' || letter == '\t' || letter == '\r' || letter == '\n';
}

char *words_trim(char *text) {
	while (is_room(*text)) {
		text++;
	}
	size_t length = strlen(text);
	while (length > 0 && is_room(text[length - 1])) {
		length--;
	}
	text[length] = '\0';
	return text;
}

char *words_tidy(char *text) {
	text = words_trim(text);
	char *to = text;
	for (const char *from = text; *from != '\0'; from++) {
		if (!is_room(*from)) {
			*to++ = *from;
		} else if (!is_room(from[1])) {
			*to++ = ' ';
		}
	}
	*to = '\0';
	return text;
}

void words_cut_remark(char *text) {
	char quote = '\0';
	for (char *at = text; *at != '\0'; at++) {
		if (quote != '\0') {
			quote = *at == quote ? '\0' : quote;
		} else if (*at == '"' || *at == '\'') {
			quote = strchr(at + 1, *at) != NULL ? *at : '\0'; // One alone is an apostrophe.
		} else if (*at == '#' && (at == text || (is_room(at[-1]) && (at[1] == '\0' || is_room(at[1]))))) {
			*at = '\0';
			return;
		}
	}
}

char *words_next(char **rest) {
	char *part = *rest;
	if (part == NULL) {
		return NULL;
	}
	char *comma = strchr(part, ',');
	*rest = comma != NULL ? comma + 1 : NULL;
	if (comma != NULL) {
		*comma = '\0';
	}
	return words_trim(part);
}

bool words_begin(const char *text, const char *word, const char **rest) {
	const size_t length = strlen(word);
	if (strncasecmp(text, word, length) != 0 || (text[length] != '\0' && !is_room(text[length]))) {
		return false;
	}
	text += length;
	while (is_room(*text)) {
		text++;
	}
	*rest = text;
	return true;
}

bool words_number(const char *text, int least, int most, int *number) {
	char *end;
	errno = 0;
	const long value = strtol(text, &end, 10);
	if (errno != 0 || end == text || *end != '\0' || value < least || value > most) {
		return false;
	}
	*number = (int)value;
	return true;
}

bool words_yes(const char *text, bool *yes) {
	static const struct {
		const char *word;
		bool yes;
	} all[] = {{"yes", true}, {"no", false}, {"on", true}, {"off", false}, {"true", true}, {"false", false}};
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		if (strcasecmp(text, all[at].word) == 0) {
			*yes = all[at].yes;
			return true;
		}
	}
	return false;
}

bool words_color(const char *text, unsigned *color) {
	text += *text == '#' ? 1 : 0;
	for (int at = 0; at < 6; at++) {
		if (!isxdigit((unsigned char)text[at])) {
			return false;
		}
	}
	*color = (unsigned)strtoul(text, NULL, 16);
	return text[6] == '\0';
}
