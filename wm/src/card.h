// What the graphics card can do.
#ifndef LUMINUS_CARD_H
#define LUMINUS_CARD_H

#include <stdbool.h>

struct wlr_backend;

// Whether it draws itself. Where there is only a screen, as in most virtual machines, OpenGL works too, but the
// processor has to do all of it, which is too slow for blur. WLR_RENDERER_ALLOW_SOFTWARE=1 says that this is fine.
bool card_draws(struct wlr_backend *backend);

#endif
