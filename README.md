# mewfetch

A system fetch that is meant to look good, with a logo that spins.

<img src="assets/demo.svg" alt="mewfetch showing system information next to a spinning logo in nonbinary flag colours">

- **Spinning logos:** any logo turns in place as a solid 3 characters thick.
- **545 distribution logos**, picked for your system by itself, or your own ASCII art.
- **16 pride flags** to colour the logo and title.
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
mewfetch --flag none                # the logo's own colours
mewfetch --rows 'cpu, gpu / memory' # only these rows
```

| Option | |
|---|---|
| `-c`, `--config` | Choose the settings and save them |
| `--logo NAME` | Logo of a distribution, `auto` for the one you run, or `default` for your own |
| `--logos` | List the logos |
| `--flag NAME` | Pride flag for the logo and title, or `none` |
| `--flags` | List the flags |
| `--spin [N]` | Spin until a key is pressed, or for `N` turns; `off` keeps it still |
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
spin = off
spin-time = 4
spin-depth = 3
rows = kernel, packages, desktop, terminal, shell / board, cpu, gpu, display / memory, vram, disk / palette

c1 = #ffffff
c2 = #8a8a96
c3 = #fcc81e
```

| Setting | Values |
|---|---|
| `logo` | `auto` for the system you run, `default` for your own `logo.txt`, or a name from `--logos` |
| `flag` | `none` or a name from `--flags` |
| `spin` | `on` (until a key is pressed), a number of turns, or `off` |
| `spin-time` | seconds for one turn, 0.5 to 60 |
| `spin-depth` | thickness in characters, 1 to 10 |
| `rows` | names from the list above in any order; each `/` makes an empty line; `all` for every row |
| `c1` to `c9` | colours for your own `logo.txt`, as `#rrggbb` |

### Logos

<img src="assets/logos.svg" alt="The Arch logo, the Debian logo in trans flag colours, and the Gentoo logo">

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

### Spinning

With `spin = on` the logo turns until you press a key. The key is not lost: just start typing your next
command. If you run mewfetch when your shell starts, use a number instead, so the prompt comes by itself.

## Good to know

**The logo is missing.** The window is too narrow for the logo and the text, so the text wins.

**The logo does not spin.** The window is too small, or the input or output is not a terminal.

**There are no colours.** Pipes and `NO_COLOR` turn them off, and the logo with them. `--color` brings
them back.

**A row is missing.** What can't be read is left out. Packages are counted from pacman's database, and
VRAM is only known for cards whose driver reports it in `/sys`, such as AMD's.

**A dark flag stripe looks lighter than it should.** Dark stripes are lightened to show on a dark terminal.

## Hacking

| To change | Look in |
|---|---|
| What a row shows | `text()` in `src/main.rs` |
| How it is read | `src/info.rs` |
| Accent colours | the top of `src/paint.rs` |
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
