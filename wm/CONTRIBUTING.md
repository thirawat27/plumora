# Taking part

```sh
meson test -C build --print-errorlogs
sh tests/documents.sh build/luminus-plain
```

If both say that all is well, your change is ready to be looked at. [Building](docs/building.md) has what comes before.

## Tell of a problem or a wish

Open an issue. [Problems](docs/problems.md#tell-of-a-problem) says what should be in it. For a problem with security
read [SECURITY.md](SECURITY.md) first.

It also helps to tell that something works on your graphics card, touchpad or screen: nobody has tried them yet.

## Change something

1. For something larger, open an issue first, so that nobody works in vain.
2. Make one change at a time, as small as it can be.
3. New behavior needs [a test](docs/tests.md#write-one) that fails without it.
4. If people notice the change, write a line into [CHANGELOG.md](CHANGELOG.md).
5. Open a pull request, and say why.

## The code

- C11, with tabs. A line has at most 120 columns, and a file at most 500 lines.
- Plain words as names, and short comments that say why.
- All text is in simple English.
- No warnings. The build stops at them.
- No new library without talking about it.
- **Never copy code from labwc.** It has the GPL-2.0, which does not go together with the license here. Its manual may
  be read to learn what it does.

[The code](docs/code.md) shows where things are.

## The documents

The tables of settings, keys and actions, here and in the pages for `man`, come from the program. After you have changed
one of them, write the tables again:

```sh
ninja -C build
sh tests/documents.sh --write build/luminus-plain
git diff docs data
```

They stand between two remarks, and everything outside of them is yours. Never change what is inside by hand.

The test `documents` fails when

- a table is not what the program says,
- a new kind of line in the settings is not in [settings.md](docs/settings.md#the-lines) and in `data/luminus.conf.5`,
- a file `examples/*.conf`, or a block in a page that begins with ` ```conf `, does not pass `luminus check`,
- a line in a block ` ```sh ` that begins with `luminus do` has an action that does not exist,
- a link leads to no file or to no heading.

Each page begins with an example that can be copied. Write only what you have tried, and say so when you have not.

## License

What you send has the [Apache License 2.0](LICENSE), as everything else here.
