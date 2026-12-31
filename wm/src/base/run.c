#define _GNU_SOURCE
#include "base/run.h"

#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wlr/util/log.h>

// It gets no open files of ours, and no signals that we have changed.
static void become(const char *line) {
	sigset_t none;
	sigemptyset(&none);
	sigprocmask(SIG_SETMASK, &none, NULL);
	signal(SIGPIPE, SIG_DFL);
	setsid();
	close_range(3, ~0U, 0);
	execl("/bin/sh", "/bin/sh", "-c", line, (char *)NULL);
	_exit(127);
}

void run(const char *line) {
	const pid_t child = fork();
	if (child == 0) {
		// The one in between ends at once, so that nobody has to wait for the program.
		const pid_t program = fork();
		if (program == 0) {
			become(line);
		}
		_exit(program < 0);
	}
	int state = 1;
	if (child < 0 || waitpid(child, &state, 0) < 0 || state != 0) {
		wlr_log(WLR_ERROR, "Cannot start \"%s\"", line);
	}
}
