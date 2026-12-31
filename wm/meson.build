project(
	'luminus',
	'c',
	version: '1.0.0-alpha.0',
	license: 'Apache-2.0',
	license_files: 'LICENSE',
	meson_version: '>=1.3',
	default_options: ['c_std=c11', 'warning_level=2', 'werror=true', 'buildtype=debugoptimized'],
)

add_project_arguments(
	'-D_POSIX_C_SOURCE=200809L',
	'-DWLR_USE_UNSTABLE',
	'-Wno-unused-parameter',
	'-Wundef',
	'-Wshadow',
	'-Wstrict-prototypes',
	'-Wmissing-prototypes',
	language: 'c',
)

wayland_server = dependency('wayland-server', version: '>=1.24')
wayland_client = dependency('wayland-client', version: '>=1.24')
wlroots = dependency('wlroots-0.20', version: ['>=0.20.3', '<0.21'])
pixman = dependency('pixman-1')
open_gl = [dependency('egl'), dependency('gbm'), dependency('glesv2')]
xkbcommon = dependency('xkbcommon')
libinput = dependency('libinput')
math = meson.get_compiler('c').find_library('m')

scenefx = dependency('scenefx-0.5')
wayland_protocols = dependency('wayland-protocols', version: '>=1.47').get_variable('pkgdatadir')
scanner = find_program(dependency('wayland-scanner', native: true).get_variable('wayland_scanner'))

# Some headers of wlroots need these.
server_code = []
background_effect = wayland_protocols / 'staging/ext-background-effect/ext-background-effect-v1.xml'
# It lies beside this folder as long as Luminus is a part of the repository of the desktop Plumora.
protocol = import('fs').is_dir('protocol') ? 'protocol' : '../protocol'
shell = files(protocol / 'luminus-shell-v1.xml')
trial = files(protocol / 'luminus-trial-v1.xml')
power = files(protocol / 'wlr-output-power-management-unstable-v1.xml')
foreach file : [files(protocol / 'wlr-layer-shell-unstable-v1.xml'), power, background_effect, shell, trial]
	server_code += custom_target(
		input: file,
		output: '@BASENAME@-protocol.h',
		command: [scanner, 'server-header', '@INPUT@', '@OUTPUT@'],
	)
endforeach
foreach file : [background_effect, shell, trial]
	server_code += custom_target(
		input: file,
		output: '@BASENAME@-protocol.c',
		command: [scanner, 'private-code', '@INPUT@', '@OUTPUT@'],
	)
endforeach

sources = files(
	'src/base/near.c',
	'src/base/run.c',
	'src/base/tap.c',
	'src/base/text.c',
	'src/base/words.c',
	'src/draw/background.c',
	'src/draw/canvas.c',
	'src/draw/card.c',
	'src/draw/effects.c',
	'src/draw/picture.c',
	'src/draw/shape.c',
	'src/input/across.c',
	'src/input/below.c',
	'src/input/corner.c',
	'src/input/cursor.c',
	'src/input/device.c',
	'src/input/follow.c',
	'src/input/gesture.c',
	'src/input/grab.c',
	'src/input/keyboard.c',
	'src/input/point.c',
	'src/input/pointer.c',
	'src/input/press.c',
	'src/input/touch.c',
	'src/input/wheel.c',
	'src/main.c',
	'src/programs/desktop.c',
	'src/programs/idle.c',
	'src/programs/layer.c',
	'src/programs/list.c',
	'src/programs/lock.c',
	'src/programs/popup.c',
	'src/programs/programs.c',
	'src/programs/state.c',
	'src/programs/talk.c',
	'src/programs/trial.c',
	'src/programs/trust.c',
	'src/programs/watch.c',
	'src/programs/wish.c',
	'src/programs/x11.c',
	'src/programs/xdg.c',
	'src/screen/arrange.c',
	'src/screen/away.c',
	'src/screen/extra.c',
	'src/screen/mode.c',
	'src/screen/screen.c',
	'src/screen/space.c',
	'src/screen/stage.c',
	'src/screen/wanted.c',
	'src/screen/zoom.c',
	'src/session.c',
	'src/settings/action.c',
	'src/settings/bounds.c',
	'src/settings/command.c',
	'src/settings/config.c',
	'src/settings/deed.c',
	'src/settings/keys.c',
	'src/settings/layout.c',
	'src/settings/rule.c',
	'src/settings/settings.c',
	'src/settings/shortcut.c',
	'src/settings/table.c',
	'src/settings/which.c',
	'src/settings/trigger.c',
	'src/window/adjust.c',
	'src/window/aside.c',
	'src/window/attention.c',
	'src/window/begin.c',
	'src/window/choice.c',
	'src/window/desk.c',
	'src/window/frame.c',
	'src/window/place.c',
	'src/window/plain.c',
	'src/window/rearrange.c',
	'src/window/slide.c',
	'src/window/snap.c',
	'src/window/strip.c',
	'src/window/tabs.c',
	'src/window/tile.c',
	'src/window/title.c',
	'src/window/window.c',
	'src/window/windows.c',
)

# A desktop that starts Luminus itself keeps it to itself.
place = get_option('session') ? get_option('bindir') : get_option('libexecdir') / 'plumora'
if get_option('session')
	install_data('data/luminus.desktop', install_dir: get_option('datadir') / 'wayland-sessions')
	install_man('data/luminus.1', 'data/luminus.conf.5')
	pages = get_option('datadir') / 'doc/luminus'
	install_data('README.md', 'CHANGELOG.md', 'CONTRIBUTING.md', 'SECURITY.md', 'LICENSE', install_dir: pages)
	foreach folder : ['docs', 'examples']
		install_subdir(folder, install_dir: pages, install_mode: ['rw-r--r--', 'root', 'root'])
	endforeach
endif

# One draws with OpenGL and has blur, round corners and shadows. The plain one is for computers that cannot do that.
wms = {}
foreach name, effects : {'luminus': 1, 'luminus-plain': 0}
	wms += {
		name: executable(
			name,
			sources,
			server_code,
			include_directories: 'src',
			c_args: '-DLUMINUS_EFFECTS=@0@'.format(effects),
			# SceneFX comes first: it takes the place of the scene in wlroots.
			dependencies: [effects == 1 ? [scenefx] : [], wlroots, wayland_server, pixman, open_gl, xkbcommon, libinput, math],
			install: true,
			install_dir: place,
		),
	}
endforeach

# The tests bring their own program.
test_code = []
protocols = {
	'xdg-shell': wayland_protocols / 'stable/xdg-shell/xdg-shell.xml',
	'ext-background-effect-v1': background_effect,
	'luminus-shell-v1': shell,
	'luminus-trial-v1': trial,
	'ext-foreign-toplevel-list-v1': wayland_protocols / 'staging/ext-foreign-toplevel-list/ext-foreign-toplevel-list-v1.xml',
	'ext-idle-notify-v1': wayland_protocols / 'staging/ext-idle-notify/ext-idle-notify-v1.xml',
	'ext-session-lock-v1': wayland_protocols / 'staging/ext-session-lock/ext-session-lock-v1.xml',
	'ext-workspace-v1': wayland_protocols / 'staging/ext-workspace/ext-workspace-v1.xml',
	'ext-image-capture-source-v1': wayland_protocols / 'staging/ext-image-capture-source/ext-image-capture-source-v1.xml',
	'ext-image-copy-capture-v1': wayland_protocols / 'staging/ext-image-copy-capture/ext-image-copy-capture-v1.xml',
	'pointer-gestures-unstable-v1': wayland_protocols / 'unstable/pointer-gestures/pointer-gestures-unstable-v1.xml',
	'xdg-activation-v1': wayland_protocols / 'staging/xdg-activation/xdg-activation-v1.xml',
	'xdg-decoration-unstable-v1': wayland_protocols / 'unstable/xdg-decoration/xdg-decoration-unstable-v1.xml',
	'idle-inhibit-unstable-v1': wayland_protocols / 'unstable/idle-inhibit/idle-inhibit-unstable-v1.xml',
	'virtual-keyboard-unstable-v1': files(protocol / 'virtual-keyboard-unstable-v1.xml'),
	'wlr-foreign-toplevel-management-unstable-v1': files(protocol / 'wlr-foreign-toplevel-management-unstable-v1.xml'),
	'wlr-layer-shell-unstable-v1': files(protocol / 'wlr-layer-shell-unstable-v1.xml'),
	'wlr-output-management-unstable-v1': files(protocol / 'wlr-output-management-unstable-v1.xml'),
	'wlr-output-power-management-unstable-v1': power,
	'wlr-virtual-pointer-unstable-v1': files(protocol / 'wlr-virtual-pointer-unstable-v1.xml'),
}
foreach name, file : protocols
	test_code += [
		custom_target(
			input: file,
			output: name + '-client.h',
			command: [scanner, 'client-header', '@INPUT@', '@OUTPUT@'],
		),
		custom_target(
			input: file,
			output: name + '.c',
			command: [scanner, 'private-code', '@INPUT@', '@OUTPUT@'],
		),
	]
endforeach

# Without a graphics card, and with one where there is one: that of the module vgem is enough.
card = import('fs').exists('/dev/dri/renderD128')
foreach name : ['adjust', 'aside', 'attention', 'choice', 'config', 'deeds', 'desktop', 'drag', 'effects', 'idle', 'lock', 'long', 'plain', 'roll', 'rules', 'screens', 'setup', 'snap', 'spaces', 'stage', 'swipes', 'tabs', 'talk', 'tile', 'titles', 'touch', 'triggers', 'trust', 'wanted', 'windows', 'x11']
	program = executable(
		'test-' + name,
		'tests' / name + '.c',
		'tests/camera.c',
		'tests/finger.c',
		'tests/program.c',
		'tests/told.c',
		test_code,
		dependencies: [wayland_client, xkbcommon, math, dependency('xcb')],
	)
	if name != 'effects'
		test(name + ' plain', program, args: wms['luminus-plain'], env: {'WLR_RENDERER': 'pixman'}, timeout: 60)
	endif
	if card
		software = {
			'WLR_RENDERER_ALLOW_SOFTWARE': '1',
			# The Mesa of Debian 13 refuses LIBGL_ALWAYS_SOFTWARE with a card.
			'MESA_LOADER_DRIVER_OVERRIDE': 'kms_swrast',
			'LSAN_OPTIONS': 'suppressions=@0@:print_suppressions=0'.format(files('tests/leaks')[0].full_path()),
		}
		test(name, program, args: wms['luminus'], env: software, timeout: 60)
	endif
	if name == 'x11'
		ahead = shared_module(
			'ahead',
			'tests/ahead.c',
			c_args: '-D_GNU_SOURCE',
			dependencies: dependency('xcb'),
			override_options: ['b_sanitize=none'],
		)
		early = {
			'WLR_RENDERER': 'pixman',
			'LUMINUS_PRELOAD': ahead.full_path(),
			# The memory checkers want to be loaded before everything else.
			'ASAN_OPTIONS': 'halt_on_error=1:abort_on_error=1:print_summary=1:verify_asan_link_order=0',
		}
		test('x11 ahead', program, args: wms['luminus-plain'], env: early, depends: ahead, timeout: 60)
	endif
endforeach

# The pages have to say what the program does.
test('documents', find_program('sh'), args: [files('tests/documents.sh'), wms['luminus-plain']], timeout: 120)
