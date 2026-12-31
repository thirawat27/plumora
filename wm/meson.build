project(
	'plumora-wm',
	'c',
	version: '1.0.0-alpha.0',
	license: 'GPL-3.0-only',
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
xkbcommon = dependency('xkbcommon')

scenefx = dependency('scenefx-0.5')
wayland_protocols = dependency('wayland-protocols', version: '>=1.47').get_variable('pkgdatadir')
scanner = find_program(dependency('wayland-scanner', native: true).get_variable('wayland_scanner'))

# Some headers of wlroots need these.
server_headers = []
foreach name : ['../protocol/wlr-layer-shell-unstable-v1.xml']
	server_headers += custom_target(
		input: name,
		output: '@BASENAME@-protocol.h',
		command: [scanner, 'server-header', '@INPUT@', '@OUTPUT@'],
	)
endforeach

sources = files(
	'src/keyboard.c',
	'src/layer.c',
	'src/list.c',
	'src/main.c',
	'src/picture.c',
	'src/pointer.c',
	'src/popup.c',
	'src/programs.c',
	'src/screen.c',
	'src/window.c',
	'src/windows.c',
	'src/xdg.c',
)

# One draws with OpenGL and has blur, round corners and shadows. The plain one is for computers that cannot do that.
wms = {}
foreach name, effects : {'plumora-wm': 1, 'plumora-wm-plain': 0}
	wms += {
		name: executable(
			name,
			sources,
			server_headers,
			c_args: '-DPLUMORA_EFFECTS=@0@'.format(effects),
			# SceneFX comes first: it takes the place of the scene in wlroots.
			dependencies: [effects == 1 ? [scenefx] : [], wlroots, wayland_server, pixman, xkbcommon],
			install: true,
			install_dir: get_option('libexecdir') / 'plumora',
		),
	}
endforeach

# The tests bring their own program.
test_code = []
protocols = {
	'xdg-shell': wayland_protocols / 'stable/xdg-shell/xdg-shell.xml',
	'ext-foreign-toplevel-list-v1': wayland_protocols / 'staging/ext-foreign-toplevel-list/ext-foreign-toplevel-list-v1.xml',
	'ext-image-capture-source-v1': wayland_protocols / 'staging/ext-image-capture-source/ext-image-capture-source-v1.xml',
	'ext-image-copy-capture-v1': wayland_protocols / 'staging/ext-image-copy-capture/ext-image-copy-capture-v1.xml',
	'virtual-keyboard-unstable-v1': files('../protocol/virtual-keyboard-unstable-v1.xml'),
	'wlr-foreign-toplevel-management-unstable-v1': files('../protocol/wlr-foreign-toplevel-management-unstable-v1.xml'),
	'wlr-layer-shell-unstable-v1': files('../protocol/wlr-layer-shell-unstable-v1.xml'),
	'wlr-virtual-pointer-unstable-v1': files('../protocol/wlr-virtual-pointer-unstable-v1.xml'),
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

foreach name : ['windows']
	program = executable(
		'test-' + name,
		'tests' / name + '.c',
		'tests/camera.c',
		'tests/program.c',
		test_code,
		dependencies: [wayland_client, xkbcommon],
	)
	test(name, program, args: wms['plumora-wm-plain'], env: {'WLR_RENDERER': 'pixman'}, timeout: 60)
endforeach
