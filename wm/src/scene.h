// The scene is what is drawn. SceneFX has its own with blur, round corners and shadows, and both have the same names, so
// every file takes them from here.
#ifndef PLUMORA_SCENE_H
#define PLUMORA_SCENE_H

#if PLUMORA_EFFECTS
#include <scenefx/types/wlr_scene.h>
#else
#include <wlr/types/wlr_scene.h>
#endif

#endif
