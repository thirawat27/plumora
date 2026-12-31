# Security

Please do not write about a problem with security in a public issue. Open the tab **Security** of this repository and
choose **Report a vulnerability**. Only the people who look after Luminus see it there.

Say what somebody could do with it, how to see it, and which version you have. Leave out what is private, such as
passwords or whole logs.

Until the first release only the newest code is looked after.

## What Luminus promises

- A program does not see the keys that another one gets.
- No program can look at the screen, or type and click for you.
- While the screens are locked nothing else is seen, clicked or typed into, also if the program that locked them crashes.
- Only programs that a desktop has started through its own socket see `luminus-shell-v1`.
- Only programs of the same person can use `luminus do`, `get` and `watch`. The socket is closed for all others.

If one of these is not so, it is a problem with security.

## What it does not promise

- Programs for X11 can hear and see each other. That is how X11 works.
- Every program can read the clipboard, move windows with the protocols for bars, and change the screens.
- Every program of yours can use `luminus do run`, so it can start others. It could do that without Luminus as well.
  Programs in a sandbox reach the socket only if the sandbox lets them.
- `--trust-all` takes all of this protection away. It is only for tests.
