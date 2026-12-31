#include "command.h"

#include <limits.h>
#include <stdio.h>
#include <string.h>

#include "action.h"
#include "config.h"
#include "shortcut.h"

static int wrongs;

static void say(int line, const char *message) {
	if (line > 0) {
		printf("Line %d: %s\n", line, message);
	} else {
		printf("%s\n", message);
	}
	wrongs++;
}

static int check(const char *path) {
	char usual[PATH_MAX];
	if (path == NULL && config_usual_path(usual, sizeof(usual))) {
		path = usual;
	}
	if (path == NULL || !shortcuts_start()) {
		return 1;
	}
	printf("%s\n", path);
	config_read(path, say);
	if (wrongs == 0) {
		printf("Everything is right.\n");
	}
	shortcuts_finish();
	return wrongs > 0;
}

bool command_do(int count, char *words[], int *code) {
	*code = 0;
	if (count < 2) {
		return false;
	}
	if (strcmp(words[1], "check") == 0 && count <= 3) {
		*code = check(count == 3 ? words[2] : NULL);
	} else if (strcmp(words[1], "actions") == 0 && count == 2) {
		actions_print(stdout);
	} else if (strcmp(words[1], "example") == 0 && count == 2) {
		config_print_example(stdout);
	} else {
		return false;
	}
	return true;
}
