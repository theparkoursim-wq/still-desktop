<div align="center">

# Still

**A small desktop in pure Rust. When nothing changes, it draws nothing.**<br>
Windows, a bar, a menu and four apps, painted pixel by pixel. The same code runs in a web page and as a program.

### [▶ Open the desktop](https://theparkoursim-wq.github.io/still-desktop/)

[![test](https://github.com/theparkoursim-wq/still-desktop/actions/workflows/test.yml/badge.svg)](https://github.com/theparkoursim-wq/still-desktop/actions/workflows/test.yml)
![Rust](https://img.shields.io/badge/core-no_unsafe-10233F)
![page](https://img.shields.io/badge/page-101_KB-B00040)
![MIT](https://img.shields.io/badge/license-MIT-10233F)

<a href="https://theparkoursim-wq.github.io/still-desktop/"><img src="docs/demo.webp" width="880" alt="A desktop with a weather map as wallpaper. A window is dragged and the Cost window next to it counts the pixels that took"></a>

<sub>The wallpaper is a weather map made from today's date. Tomorrow it is another one.</sub>

</div>

[En español](#en-español)

## What it costs

| | |
|---|---|
| Whole desktop as a web page, fonts included | 224 KB, **101 KB** compressed |
| Windows program | 670 KB, one file |
| Processor time while idle for 30 seconds | **0 ms** |
| Memory of the program, 1180 × 740 window | 10.7 MB private |
| Libraries used by the desktop itself | **0** |

And what each thing you do costs, on a 1920 × 1080 screen:

| You do this | It draws | Time |
|---|---|---|
| Nothing | **0 pixels** | 0 |
| Move the pointer over the wallpaper | **0 pixels** | 0 |
| A minute goes by | 2,772 pixels, the clock | 0.03 ms |
| Type a letter in Notes | 10,320 pixels, one line | 0.01 ms |
| Drag Notes by 8 pixels | 182,144 pixels, 8.8% of the screen | 0.2 ms |

<sub>Measured on an Intel Core i7-13620H with Windows 11. The second table is <code>cargo run --release -p still-core --example cost</code> and leaves out the time the system needs to put the pixels on the screen. Windows counts processor time in steps of about 16 ms, so 0 means less than one step.</sub>

The desktop has an app that shows this live. **Cost** draws a map of where the screen has been painted, in the same style as the weather. It doesn't count the pixels of its own window.

## Try this

- Open **Cost**, then drag another window around it.
- Drag a window to the left or right edge for half the screen, or to the top for all of it.
- **Menu → Put windows side by side.**
- Type in Notes. The caret doesn't blink, because that would be two drawings a second for as long as you think.
- Play **Storms**. It is a minefield, and the first square is always safe.

| Keys | |
|---|---|
| `Ctrl` `Space` | Menu, then arrows and `Enter` |
| `F6` in the page, `Tab` in the program | Next window |
| `Ctrl` `A` `C` `X` `V` | The usual, in Notes |

What you write in Notes stays on your computer: in the browser's storage, or in one text file (`still-desktop/note.txt` in `%APPDATA%` or `~/.local/share`).

## How it works

```mermaid
flowchart TD
  E["Pointer, keys, the time"] --> D[Desk]
  D -- "marks what changed" --> R["Rectangles that never overlap"]
  R --> T{"Which window covers<br>all of this one?"}
  T -- "start from there, upwards" --> P["Pixels in memory"]
  P -- "only those rectangles" --> S["Web page or window"]
```

1. **No loop.** Most interfaces of this kind redraw on a timer. Here an event comes in, the desktop marks the rectangles it touched, and the host asks for one frame. Then everything sleeps until the next event or the next minute.
2. **Nothing is painted twice.** Marked rectangles are cut so they never overlap, and whatever lies under a window that hides all of a rectangle is skipped.
3. **One check holds it together.** The tests make thousands of random clicks, drags and keys on six kinds of screen, changing its size along the way. After every step, the picture made of small drawings must be equal, byte for byte, to one drawn from nothing. A forgotten pixel fails the test. It found seven bugs while this was being written, one of them a page that froze in a tiny window.

| Folder | |
|---|---|
| [`core`](core/src) | The desktop. It knows only a slice of pixels, so it has no libraries and no `unsafe`. [`desk.rs`](core/src/desk.rs) has the windows, [`rect.rs`](core/src/rect.rs) the rectangles, [`font.rs`](core/src/font.rs) turns letters into pixels |
| [`web`](web/src/lib.rs) | Functions for the page. No wasm-bindgen: [`index.html`](docs/index.html) has the rest |
| [`native`](native/src/main.rs) | A window for Windows, macOS and Linux, with [winit](https://github.com/rust-windowing/winit) and [softbuffer](https://github.com/rust-windowing/softbuffer) |

## Run it

Download it from [Releases](https://github.com/theparkoursim-wq/still-desktop/releases), or build it with [Rust](https://rustup.rs):

```sh
git clone https://github.com/theparkoursim-wq/still-desktop
cd still-desktop
cargo run --release -p still-desktop
```

The downloads aren't signed, so Windows and macOS will warn you the first time. `sh tools/web.sh` builds the page.

## What it isn't

- It doesn't replace the desktop of your system and can't open its programs. It lives in one window or one tab.
- Screen readers can't read it: to them it is a picture. That is the price of painting your own pixels, and a reason not to build a real product this way as it is.
- The program has been tried on Windows. The macOS and Linux versions are built automatically, and nobody has tried them yet.
- Notes handles Latin letters. It has no others.

## Add an app

An app is a type with [these functions](core/src/app.rs): how to paint itself, and what to do with a click or a key. [`calc.rs`](core/src/calc.rs) is a good one to copy. Then add it to `Apps` in `desk.rs`.

## Related

[COSMIC](https://github.com/pop-os/cosmic-epoch) and [Redox Orbital](https://gitlab.redox-os.org/redox-os/orbital) are real desktops in Rust. [Munal OS](https://github.com/Askannz/munal-os) is an experimental system in Rust, desktop included. [Puter](https://github.com/HeyPuter/puter) and [daedalOS](https://github.com/DustinBrett/daedalOS) are full desktops in the browser. [egui](https://github.com/emilk/egui) is what to use for a normal app in Rust. Still is the small one: made to be read, and to show how little a desktop has to do.

## En español

Un escritorio pequeño hecho solo con Rust: ventanas, barra, menú y cuatro programas (notas, calculadora, un buscaminas y un medidor de gasto). Funciona [en el navegador](https://theparkoursim-wq.github.io/still-desktop/) y como programa.

La idea es que **si nada cambia, no dibuja nada**. Escribir una letra redibuja una línea, y quieto durante 30 segundos gastó 0 ms de procesador. La página entera pesa 101 KB comprimida.

No reemplaza el escritorio de Windows ni abre sus programas: vive dentro de una ventana. Los textos están en inglés, y en las notas se puede escribir con tildes y eñes.

## License

MIT. The letters are [Barlow Semi Condensed](https://github.com/jpt/barlow) by Jeremy Tribby, under the [SIL Open Font License](core/font/OFL.txt), packed into a smaller format by [`tools/font.py`](tools/font.py).
