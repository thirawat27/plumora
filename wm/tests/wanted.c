// Screens as the settings want them: wanted <luminus>
#define _GNU_SOURCE
#include <string.h>
#include <unistd.h>

#include "program.h"

static const char *manager;
static char path[] = "/tmp/luminus-wanted-XXXXXX";
static char said[1 << 14];

static void save(struct program *program, const char *text) {
	FILE *file = fopen(path, "w");
	CHECK(file != NULL && fputs(text, file) >= 0 && fclose(file) == 0);
	if (program != NULL) {
		usleep(150000);
		program_settle(program);
	}
}

// Whether the screens are so: what "luminus get screens" says of the one with this name begins like this.
static bool is(const char *name, const char *like) {
	char line[256];
	snprintf(line, sizeof(line), "%s get screens", manager);
	FILE *pipe = popen(line, "r");
	CHECK(pipe != NULL);
	said[fread(said, 1, sizeof(said) - 1, pipe)] = '\0';
	CHECK(pclose(pipe) == 0);
	snprintf(line, sizeof(line), "\"name\":\"%s\"", name);
	const char *at = strstr(said, line);
	at = at != NULL ? strstr(at, "\"x\":") : NULL;
	if (like == NULL) {
		return at == NULL;
	}
	if (at != NULL && strncmp(at, like, strlen(like)) == 0) {
		return true;
	}
	fprintf(stderr, "%s has no %s\n%s\n", name, like, said);
	return false;
}

static int spaces(void) {
	int count = 0;
	for (const char *at = said; (at = strstr(at, "\"number\":")) != NULL; at++) {
		count++;
	}
	return count;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	manager = words[1];
	close(mkstemp(path));
	unsetenv("LUMINUS_SOCKET");
	setenv("WLR_HEADLESS_OUTPUTS", "2", 1);
	save(NULL, "workspaces = 2\nscreen * = scale 2\nscreen headless-1 = size 1600x1000, place 800 0\n"
		"screen HEADLESS-2 = turn left, place 0 0\n");
	struct program *program = program_start_with(manager, path);
	CHECK(is("HEADLESS-1", "\"x\":800,\"y\":0,\"width\":800,\"height\":500,\"scale\":2,"));
	CHECK(is("HEADLESS-2", "\"x\":0,\"y\":0,\"width\":360,\"height\":640,\"scale\":2,") && spaces() == 4);

	// What is saved counts at once, and what is not named any more is as in the beginning.
	save(program, "workspaces = 3\nscreen HEADLESS-1 = place 0 0\nscreen HEADLESS-2 = scale 1.25, place 1280 0\n");
	CHECK(is("HEADLESS-1", "\"x\":0,\"y\":0,\"width\":1280,\"height\":720,\"scale\":1,"));
	CHECK(is("HEADLESS-2", "\"x\":1280,\"y\":0,\"width\":1024,\"height\":576,\"scale\":1.25,") && spaces() == 6);

	// Off, and the other one instead, but never both.
	save(program, "screen HEADLESS-1 = off\n");
	CHECK(is("HEADLESS-1", NULL) && is("HEADLESS-2", "\"x\":"));
	save(program, "screen HEADLESS-2 = off\n");
	CHECK(is("HEADLESS-2", NULL) && is("HEADLESS-1", "\"x\":"));
	save(program, "screen * = off\n");
	CHECK(is("HEADLESS-1", "\"x\":"));
	save(program, "");
	CHECK(is("HEADLESS-1", "\"x\":") && is("HEADLESS-2", "\"x\":"));

	// A line with a mistake is left away, and the others count.
	save(program, "screen HEADLESS-1 = scal 2\nscreen HEADLESS-1 = size 0x0\nscreen HEADLESS-1 = scale nan\n"
		"screen HEADLESS-1 = place 5\nscreen = off\nscreen HEADLESS-1 = scale 1.6\n");
	CHECK(is("HEADLESS-1", "\"x\":0,\"y\":0,\"width\":800,\"height\":450,\"scale\":1.6,"));
	program_end(program);
	unlink(path);
	return EXIT_SUCCESS;
}
