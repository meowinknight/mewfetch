# mewfetch

A system fetch that is meant to look good, with a logo that spins.

<img src="assets/demo.gif" width="800" alt="mewfetch showing system information next to a spinning logo, with the nonbinary flag on one side and the agender flag on the other">

- **Spinning logos:** any logo turns, swings or tumbles in place as a solid object, while the numbers next
  to it stay up to date.
- **545 distribution logos**, picked for your system by itself, or your own ASCII art.
- **16 pride flags** to colour the logo and title, or flags of your own. Have several and each gets a side.
- **Your choice of rows**, in your order.
- **Fast:** a few milliseconds. It reads `/proc` and `/sys` itself and never starts another program.
- **No dependencies**, only Rust's standard library.

## Install

You need 64-bit Linux and [Rust](https://rustup.rs) 1.88 or newer.

```sh
cargo install --git https://github.com/meowinknight/mewfetch
mewfetch
```

The first start asks how it should look; Enter keeps the default. `mewfetch --config` asks again.

## Usage

```sh
mewfetch                            # with your saved settings
mewfetch --logo arch --spin 2       # Arch logo, two turns
mewfetch --logo debian --flag trans # Debian logo in trans flag colours
mewfetch --flag 'enby, lesbian' --spin --spin-style tumble
mewfetch --logo random --flag random # a surprise
mewfetch --flag none                # the logo's own colours
mewfetch --rows 'cpu, gpu / memory' # only these rows
```

| Option | |
|---|---|
| `-c`, `--config` | Choose the settings and save them |
| `--logo NAME` | Logo of a distribution, `auto` for the one you run, `random`, or `default` for your own |
| `--logos` | List the logos |
| `--flag NAME` | Pride flags for the logo and title, `random` or `none` |
| `--flags` | List the flags |
| `--accent COLOURS` | Colours of the labels and bars: `flag`, `amber` or your own |
| `--spin [N]` | Spin until a key is pressed, or for `N` turns; `off` keeps it still |
| `--spin-style STYLE` | `turn`, `swing` or `tumble` |
| `--spin-time SECONDS` | Time for one turn |
| `--spin-depth N` | Thickness of the spinning logo in characters |
| `--rows LIST` | Rows of text to show, or `all` |
| `--no-logo` | Only the text |
| `--color` | Colours and logo even when the output is not a terminal |
| `--plain` | No colours and no logo |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print version |

Options apply to that one run and win over the config file.

## Configuration

The settings are in `~/.config/mewfetch/config` (or under `$XDG_CONFIG_HOME`). The first start writes this
file, and every line in it is optional. These are the [defaults](assets/config):

```ini
logo = auto
flag = none
accent = flag
spin = off
spin-style = turn
spin-time = 4
spin-depth = 3
rows = kernel, packages, desktop, terminal, shell, pride / board, cpu, gpu, display / memory, vram, disk / palette

c1 = #ffffff
c2 = #8a8a96
c3 = #fcc81e
```

| Setting | Values |
|---|---|
| `logo` | `auto` for the system you run, `random` for a new one each time, `default` for your own `logo.txt`, or a name from `--logos` |
| `flag` | `none`, `random`, a name from `--flags` or your own colours, see [Flags](#flags) |
| `accent` | colours of the labels and bars: `flag`, `amber` or your own, such as `#ff0000 #ffffff` |
| `spin` | `on` (until a key is pressed), a number of turns, or `off` |
| `spin-style` | `turn` (around), `swing` (from side to side) or `tumble` (head over heels) |
| `spin-time` | seconds for one turn, 0.5 to 60 |
| `spin-depth` | thickness in characters, 1 to 10 |
| `rows` | names from the list above in any order; each `/` makes an empty line; `all` for every row |
| `c1` to `c9` | colours for your own `logo.txt`, as `#rrggbb` |

### Logos

<img src="assets/logos.svg" alt="The Arch logo, the Debian logo in trans flag colours, and the Gentoo logo shared by the nonbinary and lesbian flags">

Upper case, spaces, `-` and `_` make no difference in names. Many logos also have a small version, such
as `arch_small`. To find one, use `mewfetch --logos | grep -i ubuntu`, or type part of a name in `--config`.

### Your own logo

Put ASCII art in `~/.config/mewfetch/logo.txt` and set `logo = default`. `${c1}` to `${c9}` switch
to the colours from the config file:

```
${c1} /\_/\
${c1}( ${c3}o.o ${c1})
${c1} > ${c2}^${c1} <
```

### Flags

```ini
flag = nonbinary
flag = nonbinary, lesbian
flag = catgender: #ff8800 #ffffff #8844ff
flag = trans, random
```

These are all possible; use one `flag` line. With several flags, a logo that turns or tumbles shows the next
one each time it comes around. A logo that swings or stands still shows them side by side.

Your own flag is a list of stripes from top to bottom. The name before the `:` is what the `pride:` row
says; without one it says "custom".

The labels and bars take the flag's colours too, and those drift down the rows while the logo spins.
`accent = amber` keeps them amber.

### Spinning

<img src="assets/styles.gif" width="800" alt="Three logos: one turns around, one swings from side to side, one tumbles head over heels and changes flag">

With `spin = on` the logo turns until you press a key. The key is not lost: just start typing your next
command. If you run mewfetch when your shell starts, use a number instead, so the prompt comes by itself.

While the logo spins, memory, temperatures and the other values are read again every second.

## Good to know

**The logo is missing.** The window is too narrow for the logo and the text, so the text wins.

**The logo does not spin.** The window is too small, or the input or output is not a terminal.

**There are no colours.** Pipes and `NO_COLOR` turn them off, and the logo with them. `--color` brings
them back.

**A row is missing.** What can't be read is left out, and so is `pride` when no flag is set. If your config
file has a `rows` line, only those rows are shown; `rows = all` brings every row back. Packages are counted from pacman's database, and
VRAM is only known for cards whose driver reports it in `/sys`, such as AMD's.

**A dark flag stripe looks lighter than it should.** Dark stripes are lightened to show on a dark terminal.

## Hacking

| To change | Look in |
|---|---|
| What a row shows | `text()` in `src/main.rs` |
| How it is read | `src/info.rs` |
| Colours of labels and bars | `src/accent.rs` |
| Flags | `src/flags.rs` |
| The spinning | `src/spin.rs` |
| The defaults | `assets/config` |

`cargo test` runs the tests. To update the distribution logos from fastfetch:

```sh
git clone --depth 1 https://github.com/fastfetch-cli/fastfetch
python3 tools/distros.py fastfetch
```

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

## Credits

The distribution logos come from [fastfetch](https://github.com/fastfetch-cli/fastfetch) under the
[MIT licence](assets/distros.LICENSE). The built-in `logo.txt` is based on its Linux From Scratch logo.
