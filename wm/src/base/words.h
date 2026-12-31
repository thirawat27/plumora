// Reads the words of a line that somebody has written.
#ifndef LUMINUS_WORDS_H
#define LUMINUS_WORDS_H

#include <stdbool.h>
#include <stddef.h>

enum {
	WORDS_MESSAGE = 256, // the longest thing to say about a line, with its end
};

// Takes the empty room away at both ends, in place.
char *words_trim(char *text);
// Also what lies between the words, except for one space each.
char *words_tidy(char *text);
// Ends the text before a remark, which begins with a # that stands alone or at the beginning, and not between quotes.
void words_cut_remark(char *text);
// The next one of the parts between commas, trimmed, or NULL after the last one. An empty one counts.
char *words_next(char **rest);
// Whether the text begins with this word. What comes after it is then in `rest`, which may be empty.
bool words_begin(const char *text, const char *word, const char **rest);
bool words_number(const char *text, int least, int most, int *number);
// "yes", "no" and what people write instead.
bool words_yes(const char *text, bool *yes);
// #rrggbb or rrggbb
bool words_color(const char *text, unsigned *color);

#endif
