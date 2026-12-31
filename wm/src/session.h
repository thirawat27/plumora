// When Luminus is the whole desktop, and somebody has chosen it at the login screen.
#ifndef LUMINUS_SESSION_H
#define LUMINUS_SESSION_H

struct server;

// This computer cannot draw with a graphics card: the program becomes luminus-plain, which lies beside it and needs none.
// It only comes back when that is not possible, such as when this is luminus-plain.
void session_become_plain(char *words[]);
// Tells the programs that start later, and those that the system starts for them, where they are. Once WAYLAND_DISPLAY
// is right.
void session_tell(const struct server *server);

#endif
