# Nothing jumps or flickers: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** No view of the desktop is seen in a new place with an old picture, drawn in the wrong size, or gone for a moment.

**Architecture:** A view gets its size, its place and its picture in one `commit`: `Desktop::fit` sets the first two without a `commit` and makes the canvas as large, and the next `present` sends all. What has to be opened anew stays until the new one has a picture. A script reads what the desktop says to the compositor and finds every breach of that.

**Tech Stack:** Rust, wayland-client, wgpu 0.x as in `Cargo.lock`, wlroots layer shell; POSIX sh and Python 3 without modules for the machine.

**Spec:** [the design](../specs/2026-12-28-plumora-0.2.0-design.md), part 11 (stage 0). The other stages get a plan each, when the stage before is done.

## Global Constraints

- No new dependency, neither in Cargo nor in the packages. No new patch for labwc or wlroots.
- It works on our labwc and on that of the distribution.
- Whoever has switched movements off (`Shell::still`) sees none.
- No new settings and no new words.
- Comments and texts in the plain English of the repository, lines of at most 120 signs.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass after every task.
- Commit steps are done only once the owner has said so, on the branch `steady`, with no line about who helped. Nothing is pushed.
- Copies, disks and builds are made outside of the repository, and removed at the end.

## Review Focus

1. The view closes while a new size waits for its picture: it goes in its old place, and no `commit` sends the size alone. (Task 2)
2. The size changes twice before the compositor has answered once: the late first answer changes nothing. (Task 2)
3. Our own answer differs from what was asked, as after a change of the screen: it is taken, and drawn once more. (Task 2)
4. A new bar never gets a picture, for example because its screen was removed: the old one goes after 500 ms. (Task 4)
5. A thing on the desktop is covered by a window, which gives it no pictures: it moves at once, as today. (Task 3)

## Files

| File | For |
|---|---|
| `tools/machine/steady.py` (new) | Reads a log of `WAYLAND_DEBUG=client`, and names each breach |
| `tools/machine/steady.sh` (new) | Does in the machine what makes views change |
| `tools/machine/run.py`, `prepare.sh`, `start` | A pointer that moves, and which of the two scripts runs |
| `crates/plumora/src/wayland/fit.rs` (new) | `Fit`, and `Desktop::fit` |
| `crates/plumora/src/wayland/retire.rs` (new) | What stays until something else has a picture |
| `crates/plumora/src/wayland.rs`, `wayland/{panes,popups,things,icons,typist,bars}.rs` | Use both |
| `crates/plumora/src/shell/{motion,bar}.rs` | The hop of a program that starts |
| `.github/workflows/ci.yml`, `CHANGELOG.md`, `docs/desktop.md` | The check for every change, and what is new |

---

### Task 1: See the fault

**Files:** Create `tools/machine/steady.py`, `tools/machine/steady.sh`. Modify `tools/machine/run.py`, `prepare.sh`, `start`.

**Interfaces — produces:**
- `steady.py <log> [--need <namespace>]...`; ends with 0 without a breach, 1 with one, 2 if a needed namespace was never resized or moved. `steady.py --test` runs its own tests.
- `start <image> <packages> <pictures> [script]`; `script` is `inside.sh` unless named.
- `@move <x> <y>` in `run.py`: the pointer goes there, in pixels of 1366 x 768 (`input-send-event`, `abs`, 0 to 32767 on each axis).

**The rules of `steady.py`.** It follows each `zwlr_layer_surface_v1` from `get_layer_surface` with its `wl_surface` and namespace. A line may or may not have a queue in braces, and an object is written `name#7` or `name@7`.

| Breach | When |
|---|---|
| `moved without a picture` | After its first picture a surface gets a `commit` that carries a changed `set_size`, `set_margin` or `set_anchor`, but no `attach` since the `commit` before |
| `picture in the old size` | That `commit` has an `attach`, and the buffer is not `set_size` times `set_buffer_scale`; a side of 0 is not compared. Sizes of buffers come from `create_buffer` and `create_immed` |
| `no bar` | Once there was a bar, none with a picture is left between two lines, for the namespace `undora-bar` |

Not looked at: namespaces that begin with `undora-wallpaper`, `undora-icons`, `undora-clock` or `undora-thing`. They stand below the windows and may be covered.

- [ ] **Step 1: Write the tests in `steady.py`**, with `unittest` and short logs as text. Names: `test_a_size_alone_is_a_breach`, `test_a_size_with_its_picture_is_none`, `test_the_same_size_again_is_none`, `test_an_old_size_is_a_breach`, `test_scale_2_wants_twice_the_pixels`, `test_a_gap_without_a_bar`, `test_both_ways_to_write_an_object`, `test_a_needed_view_that_never_changed_ends_with_2`. The first one:

```python
OPEN = """[1.0] -> zwlr_layer_shell_v1#9.get_layer_surface(new id zwlr_layer_surface_v1#31, wl_surface#30, nil, 3, "undora-quick")
[1.1] -> zwlr_layer_surface_v1#31.set_size(392, 646)
[1.2] -> wl_surface#30.commit()
[1.3] -> wl_shm_pool#40.create_buffer(new id wl_buffer#41, 0, 392, 646, 1568, 0)
[1.4] -> wl_surface#30.attach(wl_buffer#41, 0, 0)
[1.5] -> wl_surface#30.commit()
"""
def test_a_size_alone_is_a_breach(self):
    log = OPEN + "[2.0] -> zwlr_layer_surface_v1#31.set_size(392, 746)\n[2.1] -> wl_surface#30.commit()\n"
    self.assertEqual(breaches(log), [("undora-quick", "moved without a picture", "[2.1]")])
```

- [ ] **Step 2:** `python3 tools/machine/steady.py --test`. Expected: it fails, `breaches` is not defined.
- [ ] **Step 3: Write `breaches(log: str) -> list[tuple[str, str, str]]`** and the command. Run Step 2 again: all 8 pass.
- [ ] **Step 4: Write `steady.sh`** with the helpers of `inside.sh` that it needs. First `/usr/local/bin/plumora`: without words it is `exec env WAYLAND_DEBUG=client /usr/bin/plumora 2>> /tmp/steady.log`, with words `exec /usr/bin/plumora "$@"`. Then `pkill -x plumora`, wait until it answers, empty the log, and:
  1. `foot` and `mousepad` open; the pointer goes along the bar, `@move x 744` for x from 24 to 1344 in steps of 48, with 0.7 s at each: names of signs and small pictures.
  2. `plumora panel`; after 2 s `pw-record /dev/null` for 3 s, which adds the line of a program that listens, and its end; 3 times.
  3. `notify-send` 5 times within 2 s, then 8 s of rest; the same with the panel open.
  4. `plumora setting bar-above yes`, `left`, `right`, `no`, with 2 s at each.

  Beside all this runs `wf-recorder` if it is there. At the end the log and the recording are packed (`base64` between two marker lines, which `run.py` writes into the folder of the pictures as files), and `steady.py /tmp/steady.log --need undora-quick --need undora-peek --need undora-tip --need undora-popups` decides about `@passed`.
- [ ] **Step 5: Run it on 0.1.0.** The package comes from `cargo plumora package`. In WSL Debian, in a new folder of its home: `sh <repo>/tools/machine/start debian:trixie <folder with the package> before steady.sh`.
  Expected: `@failed`, with `moved without a picture` for `undora-quick`, `undora-peek` and `undora-tip`, `picture in the old size` for `undora-tip`, and `no bar` for each change of the edge.
- [ ] **Step 6: Compare with the design.** A cause that does not show is taken out of the table of part 11, with a sentence on why, and its task below is left out. If **none** shows, stop here and tell the owner.
- [ ] **Step 7:** `sh -n` for each changed script, and commit: `Find views that jump or are drawn twice`

### Task 2: Size, place and picture at once

**Files:** Create `crates/plumora/src/wayland/fit.rs`. Modify `wayland.rs`, `wayland/panes.rs`, `wayland/things.rs` (`fit_extra`), `wayland/typist.rs` (`fit_popups`).

**Interfaces — produces:**

```rust
/// How far a view is on its way to another size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Fit {
    #[default]
    Settled,
    /// Set, and waits for its picture. `before` is what the compositor knows.
    Wanted { before: (u32, u32) },
    /// The compositor has size and picture, and has not answered yet.
    Sent { before: (u32, u32) },
}
impl Fit {
    pub(super) fn want(self, now: (u32, u32)) -> Self;
    pub(super) fn sent(self) -> Self;
    /// Whether what the compositor answers has to be drawn. `now` is the size that the view has.
    pub(super) fn takes(&mut self, now: (u32, u32), answer: (u32, u32)) -> bool;
}
impl Pane {
    /// Sends what was set, unless a picture will do it.
    pub(super) fn say(&self);
}
impl Desktop {
    /// Gives a view the size that the shell wants, and its place. `set` can set more: a margin, a region.
    pub(super) fn fit(&mut self, spot: Spot, set: impl FnOnce(&Self, &Pane));
}
```

`Pane` gets the field `fit: Fit`.

- [ ] **Step 1: Write the tests in `fit.rs`:**

```rust
const A: (u32, u32) = (392, 646);
const B: (u32, u32) = (392, 746);
const C: (u32, u32) = (392, 700);

#[test]
fn an_answer_that_was_expected_draws_nothing() {
    let mut fit = Fit::Settled.want(A).sent();
    assert!(!fit.takes(B, B));
    assert_eq!(fit, Fit::Settled);
}
#[test]
fn a_late_answer_changes_nothing() {
    // To another view's change the compositor answers all of them, with the size that it still knows.
    let mut fit = Fit::Settled.want(A);
    assert!(!fit.takes(B, A));
    let mut fit = fit.sent();
    assert!(!fit.takes(B, A));
    assert_eq!(fit, Fit::Sent { before: A });
    // Twice before one answer.
    let mut fit = fit.want(B).sent();
    assert!(!fit.takes(C, B) && !fit.takes(C, C));
    assert_eq!(fit, Fit::Settled);
}
#[test]
fn two_wishes_before_a_picture_remember_the_first_size() {
    assert_eq!(Fit::Settled.want(A).want(B), Fit::Wanted { before: A });
}
#[test]
fn what_the_compositor_wants_itself_is_drawn() {
    assert!(Fit::Settled.takes(A, B));
    let mut fit = Fit::Settled.want(A).sent();
    assert!(fit.takes(B, C));
    assert_eq!(fit, Fit::Settled);
}
```

- [ ] **Step 2:** `cargo test -p plumora --locked fit::` on Linux. Expected: it does not compile, `Fit` is missing.
- [ ] **Step 3: Write `Fit`.** Run Step 2 again: 4 pass.
- [ ] **Step 4: Write `Desktop::fit`.** The size is `self.shell.size(view)`, grown as `Larger::set_size` grows it; a side of 0 keeps what the pane has. Then:
  - no canvas, or never drawn: `set_size`, `set`, `commit`, as today;
  - size and place are what they were: nothing;
  - else `fit = fit.want(pane.size)`, `pane.size` and `canvas.config` get the new size, `canvas.target.configure`, `set_size`, `set`, `due = now`, and **no** `commit`.
- [ ] **Step 5: Change the callers.**
  - `draw`: after `gpu.queue.present(frame)`, `pane.fit = pane.fit.sent()`.
  - `configure`: for a pane with a canvas ask `takes` first. If it says no, only `say()`, which sends the `ack_configure`; `pane.size` and `due` stay.
  - `fit_panel`, `fit_page`, `fit_tray`, `fit_leave`, `fit_extra`, `follow_pointer`, `fit_popups` call `fit`; those that call `stand` today do so in `set`, and so does the panel.
  - `leave`: `say()` instead of `commit()`.
- [ ] **Step 6:** `cargo test --workspace --exclude undora --exclude undora-shared --locked`, format and clippy. All pass.
- [ ] **Step 7: Run the machine as in Task 1.** Expected: no breach for `undora-quick`, `undora-peek` and `undora-tip`; `undora-popups` and `no bar` are still there.
  If `moved without a picture` stays with an `attach` in the next `commit`, Mesa sends its picture apart. Then stop: the design has way B for that, and the owner hears of it.
- [ ] **Step 8:** In `steady.sh` add: `plumora panel` twice within 100 ms while `pw-record` begins, 20 times; expected no breach. Commit: `Send the size and the place of a view with its picture`

### Task 3: Messages, icons and things

**Files:** Modify `wayland/popups.rs`, `wayland/icons.rs`, `wayland/things.rs`.

**Interfaces — consumes:** `Desktop::fit`, `Pane::say`.

- [ ] **Step 1: Messages.** What `follow_popups` sets at its end (margin, size, region, keyboard) goes through `fit`. Another corner on the same screen is a change of the anchor and goes that way too; only another stage or something new in the middle still opens them anew.
- [ ] **Step 2: Icons.** The width goes through `fit`; the keyboard uses `say()`.
- [ ] **Step 3: Things.** They go through `fit` if they were shown last time (`drawn` is `Some((_, true))`), else `commit` at once as today. A thing without an interface of its own (`canvas.ui` is `None`) is drawn with the spare one, as `draw` does already.
- [ ] **Step 4:** In `steady.sh`, while a message is shown: `plumora setting message-corner` with `top-left`, `bottom-left`, `bottom-right` and the usual `top-right`, 2 s at each. Then open `foot` full screen above a clock on the desktop and change `bar-size`; the clock has to stand right after `foot` has gone (`@shot`).
- [ ] **Step 5:** Tests, format, clippy, and the machine. Expected: no breach for `undora-popups`. Commit: `Move messages, icons and things together with their pictures`

### Task 4: The old one stays until the new one is there

**Files:** Create `crates/plumora/src/wayland/retire.rs`. Modify `wayland.rs`, `wayland/bars.rs`, `wayland/popups.rs`, `wayland/panes.rs`.

**Interfaces — produces:**

```rust
/// How long something stays for others that never get a picture.
const LONGEST: Duration = Duration::from_millis(500);
/// Views that are out of use, and stay on the screen until these have a picture.
pub(super) struct Retired { panes: Vec<Pane>, until: Vec<Spot>, since: Instant }
/// `is_shown` says of a spot whether the compositor has shown it, or `None` if it is gone.
fn is_over(until: &[Spot], is_shown: impl Fn(Spot) -> Option<bool>, waited: Duration) -> bool;
/// `Desktop` has the field `retired: Vec<Retired>`, as two screens can change at once.
impl Desktop {
    pub(super) fn retire(&mut self, spots: &[Spot], until: Vec<Spot>, handle: &QueueHandle<Self>);
    /// Lets go what is over. Called by `follow`, and `due` of the loop knows of `LONGEST`.
    pub(super) fn follow_retired(&mut self);
}
```

`retire` takes the panes out of `Desktop::panes`, so nothing finds, draws or measures them any more. It gives them an empty input region and no keyboard, and does what `close` does for `pointed`, `touched` and the bars. `follow_retired` destroys the canvas before the surface, as `close` does.

- [ ] **Step 1: Write the tests of `is_over`:** `it_waits_until_all_are_shown` (one of two shown: false; both: true), `one_that_is_gone_is_not_waited_for` (`None` and shown: true), `nothing_waits_longer_than_half_a_second` (499 ms: false, 500 ms: true).
- [ ] **Step 2:** Run them. Expected: they do not compile. Write `is_over`. Run again: 3 pass.
- [ ] **Step 3: Events of what is retired.** Both have the same `Spot`, so `Configure` and `Closed` of a layer surface count only if the pane of that spot has this very surface; `ack_configure` is sent in any case.
- [ ] **Step 4: Bars.** In `open_bars`, when the edges differ: retire the bars of that screen instead of `close_bars`, then open the new ones, with an exclusive zone of 0. When the old ones go, `follow_retired` destroys them first and then calls `dress_bar` for the new ones, all before the next `flush`, so that windows get one new size and not two. If an edge is in both, it stays as today: `close_bars`, then open.
- [ ] **Step 5: Messages.** Where they are opened anew on the same screen, the old surface is retired until the new one is shown.
- [ ] **Step 6:** In `steady.sh` add `bar-above` 20 times between `yes` and `no` with 0.1 s at each, then check that exactly one surface `undora-bar` is left, and `wlr-randr --output … --off` and `--on` within that time.
- [ ] **Step 7:** Tests, format, clippy, and the machine. Expected: no breach at all, `@passed`. Commit: `Keep a bar until the next one has its picture`

### Task 5: One hop

**Files:** Modify `crates/plumora/src/shell/motion.rs` (`jump`), `crates/plumora/src/shell/bar.rs:209`.

**Interfaces — produces:** `fn coming(movement: usize, since: f32) -> (f32, f32)`: how far up an icon is, in points, and how solid, after so many seconds. `Shell::jump` gives this pair back, times its `strength`; without a program that starts it is `(0.0, 1.0)`.

- [ ] **Step 1: Write the test in `motion.rs`:**

```rust
#[test]
fn a_program_that_starts_hops_once_and_then_breathes() {
    let hop = std::f32::consts::PI / 5.5;
    assert!((coming(1, hop / 2.0).0 - 7.0).abs() < 0.01);
    for step in 0..400 {
        let since = step as f32 / 100.0;
        let (up, solid) = coming(1, since);
        assert!(since < hop || up == 0.0, "{since}");
        assert!((0.6..=1.0).contains(&solid));
        // Without a hop where movements are calm, and as before where they are lively.
        assert_eq!(coming(0, since).0, 0.0);
        assert_eq!(coming(2, since), ((since * 5.5).sin().abs() * 7.0, 1.0));
    }
    // It is solid while it hops, and does not become so at once.
    assert_eq!(coming(1, hop).1, 1.0);
}
```

- [ ] **Step 2:** Run it. Expected: it does not compile, `coming` is missing.
- [ ] **Step 3: Write `coming`.** Breathing is `0.8 + 0.2 * cos` with 1.4 s for one breath, from the end of the hop, or from the start with calm movements. In `bar.rs` the second number is multiplied into `ui.faded`. `still` gives `(0.0, 1.0)`.
- [ ] **Step 4:** All tests, format, clippy. In the machine start `mousepad` from the bar and look at the recording. Commit: `Let a program that starts hop only once`

### Task 6: All of it

**Files:** Modify `.github/workflows/ci.yml`, `CHANGELOG.md`, `docs/desktop.md`, and the design if something came out differently.

- [ ] **Step 1:** CI runs `steady.py --test` with the first checks, and `start … steady.sh` for Debian after "Use it in a virtual machine". The other four distributions share the code of the desktop, and get the usual run.
- [ ] **Step 2:** `CHANGELOG.md` gets `## 0.2.0`: panels and menus no longer jump when they change their size, the bar no longer goes for a moment when it moves, a program that starts hops once. `docs/desktop.md` says the last one. The number in `Cargo.toml` changes only when the owner wants the release.
- [ ] **Step 3: The large check**, on the finished code:

  | What | How | Passes when |
  |---|---|---|
  | All tests | the three commands of CI, and `cargo plumora unit` | nothing fails |
  | Usual use | `inside.sh` on Debian, Ubuntu, Arch, Fedora, openSUSE | `@passed` on each |
  | Steady | `steady.sh` on Debian: bar at each edge; scale 1 and 2; movements off, calm, usual and lively; our labwc and the other one | no breach in any |
  | Often | `pw-record` begins and ends 100 times with the panel open | no breach; `Pss` of `plumora` within 2 MB of the start |
  | From right to left | `steady.sh` with `ar_EG.UTF-8` | no breach |
  | By eye | both recordings, before and after, beside each other | nobody sees a jump |

- [ ] **Step 4:** Read the whole diff. Remove disks, folders, containers and images that this work has made, and nothing else.
- [ ] **Step 5:** Commit: `Check in CI that nothing jumps`. Tell the owner what passed, what did not run, and that a real computer has not been tried unless one was.

## What came out differently

- `Fit` keeps a list of the sizes that can still be answered, not only one: after two quick changes a late answer to the
  first one would have been taken for a wish of the compositor.
- Two new bars that meet in a corner still replace the old ones as before, as do bars at an edge that had one: without the
  room of the old ones nobody knows how long they are.
- The old bar waits up to 2 seconds for the new one, not 500 ms: on a busy computer without a graphics card the new bar
  needed longer than that in three runs, and there was none for a moment.
- Messages that open anew above something keep what has drawn them, or all cards would come in again.
- The panel is made higher and lower by an extension with a switch: a program that listens changes nothing there.
- `steady.sh` hands the log out through `/dev/virtio-ports/plumora`, and `steady.py` reads it outside. The text on the serial
  line came damaged. CI runs it on Ubuntu, since it has no virtual machine with Debian.

## Way back

Each task is one commit and can be taken back alone, the later ones first. No file of a person changes, so 0.1.0 can be installed over it.
