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

[A taskbar for Windows 11](#a-taskbar-for-windows-11) · [En español](#en-español)

## A taskbar for Windows 11

The same drawing code, over the real Windows: a bar with your open windows, a panel that finds your programs, and a page that shows what weighs on your Windows from the moment it starts. One file of 0.6 MB, no installer, no administrator.

<img src="docs/shell.webp" width="880" alt="Still's bar at the bottom of the screen. A window asks for attention and is opened, then the panel finds a program by its first letters. In the page of startup programs two are turned off">

<sub>Drawn by the real code, with invented windows. On your computer they have their icons.</sub>

1. Open `still-shell.exe`. Its bar appears **above** the one you have, to try it. While you do, it covers the last strip of windows that fill the screen.
2. If you like it, open the panel and press **Use this as my taskbar**. The bar of Windows hides and Still takes its place.
3. **Give Windows its bar back**, or **Quit Still**, and everything is as it was.

| | |
|---|---|
| Processor time while idle for 20 seconds | **0 ms** |
| Memory | 4.3 MB private, both processes. 11.3 MB after using the panel |
| Settings of Windows the bar changes | **0** |

**Getting your bar back doesn't depend on Still working.** Hiding it is one call on a window, with no setting behind it. Before that call, a second small process starts, and its only job is to wait for Still to end and show the bar again. [The tests](shell/tests/back.rs) kill Still the hard way and check that the bar returns. They do it on a stand-in window: The real bar has been replaced on one computer, for a minute: the Windows key didn't bring it back early, no window moved, and killing Still returned it at once. It is still new, so save your work the first time. If something ends both processes at once, `still-shell --restore` shows it again, and so does restarting Explorer.

`Ctrl` `Alt` `Space` opens the panel. Click a window to go to it, and again to put it away.

### Lighten Windows

On the computer where this was made, the parts of Windows that `--measure` counts used 0.8 GB, and one screen recorder that starts by itself used 1 GB. So **Lighten**, in the panel, begins there:

- It lists what starts with Windows, for you and for every user, with **the memory each one is using right now**. The Task Manager only says "high" or "low".
- One switch each. It is the same switch as in the Task Manager, so nothing is uninstalled. It counts from the next time you sign in, and doesn't close what is open.
- Before each change, what was there is written to `%APPDATA%\still-desktop\startup.txt`. **Put back as before** returns every value byte for byte, and leaves alone what another program changed since. [Tested](shell/src/startup.rs) on a list of its own.

- Those marked **(admin)** start for every user. Pressing one makes Windows ask for permission, once for that change. Only that change runs as administrator, never the bar, because every program opened from it would be one too. What was there is kept in `%ProgramFiles%\still-desktop\startup.txt`, where only an administrator can write.

`still-shell --startup | more` prints the list. The icon of Windows Security is left out on purpose. The switches are tested on lists of their own; the question for permission can't be answered by a test, so that step has only been checked up to there.

**What it doesn't do**

- **The bar itself doesn't make Windows lighter.** Explorer keeps running, because it also has your desktop and folders. Still adds its few MB to the total. `still-shell --measure | more` shows both on your computer, in 20 seconds, so you can judge.
- It has no tray icons, volume or network. The arrow next to the clock brings the bar of Windows back for a few seconds to use them. The Windows key still opens the start menu of Windows.
- One screen: on the others, the bar of Windows stays.
- It doesn't start with Windows by itself, and can't pin programs yet.

If you want everything replaced, [WinRust](https://github.com/HuhDept/WinRust) also has a file explorer, search and a task manager. It needs an administrator and turns off Windows Search. [Seelen UI](https://github.com/eythaann/Seelen-UI) and [RetroBar](https://github.com/dremin/RetroBar) are older and do more than this one.

## What the small desktop costs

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
| [`shell`](shell/src) | The bar for Windows 11. Its layout is in the core ([`shell.rs`](core/src/shell.rs)), under the same byte-for-byte test |
| [`native`](native/src/main.rs) | A window for Windows, macOS and Linux, with [winit](https://github.com/rust-windowing/winit) and [softbuffer](https://github.com/rust-windowing/softbuffer) |

## Run it

Download it from [Releases](https://github.com/theparkoursim-wq/still-desktop/releases), or build it with [Rust](https://rustup.rs):

```sh
git clone https://github.com/theparkoursim-wq/still-desktop
cd still-desktop
cargo run --release -p still-desktop   # the small desktop
cargo run --release -p still-shell     # the bar for Windows 11
```

The downloads aren't signed, so Windows and macOS will warn you the first time. `sh tools/web.sh` builds the page.

## What it isn't

- The small desktop can't open the programs of your system. It lives in one window or one tab. The bar for Windows 11 can.
- Screen readers can't read it: to them it is a picture. That is the price of painting your own pixels, and a reason not to build a real product this way as it is.
- The program has been tried on Windows. The macOS and Linux versions are built automatically, and nobody has tried them yet.
- Notes handles Latin letters. It has no others.

## Add an app

An app is a type with [these functions](core/src/app.rs): how to paint itself, and what to do with a click or a key. [`calc.rs`](core/src/calc.rs) is a good one to copy. Then add it to `Apps` in `desk.rs`.

## Related

[COSMIC](https://github.com/pop-os/cosmic-epoch) and [Redox Orbital](https://gitlab.redox-os.org/redox-os/orbital) are real desktops in Rust. [Munal OS](https://github.com/Askannz/munal-os) is an experimental system in Rust, desktop included. [Puter](https://github.com/HeyPuter/puter) and [daedalOS](https://github.com/DustinBrett/daedalOS) are full desktops in the browser. [egui](https://github.com/emilk/egui) is what to use for a normal app in Rust. Still is the small one: made to be read, and to show how little a desktop has to do.

## En español

**Barra para Windows 11.** `still-shell.exe` pone una barra propia con tus ventanas abiertas y un panel que encuentra tus programas. Pesa 0,6 MB, no se instala y no pide administrador. Al abrirla aparece encima de tu barra, para probarla (mientras tanto tapa la última franja de las ventanas maximizadas). Si te gusta, pulsa **Use this as my taskbar** y ocupa su lugar; **Quit Still** lo deja todo como estaba. Si Still se cierra de golpe, otro proceso pequeño devuelve la barra de Windows.

**Aligerar Windows.** El botón **Lighten** enseña qué programas arrancan con Windows y cuánta memoria usa cada uno ahora, con un interruptor para cada uno. Los marcados **(admin)** arrancan para todos los usuarios: al pulsarlos, Windows pide permiso solo para ese cambio. No borra nada, cuenta desde el siguiente inicio de sesión, y un botón lo devuelve todo a como estaba.

La barra por sí sola no ahorra memoria: el Explorador sigue abierto y Still suma la suya (de 4 a 11 MB). Aún no tiene iconos de la bandeja, volumen ni red; la flecha junto al reloj enseña la barra de Windows unos segundos.

**El escritorio pequeño.**

Un escritorio pequeño hecho solo con Rust: ventanas, barra, menú y cuatro programas (notas, calculadora, un buscaminas y un medidor de gasto). Funciona [en el navegador](https://theparkoursim-wq.github.io/still-desktop/) y como programa.

La idea es que **si nada cambia, no dibuja nada**. Escribir una letra redibuja una línea, y quieto durante 30 segundos gastó 0 ms de procesador. La página entera pesa 101 KB comprimida.

Este no abre los programas de Windows: vive dentro de una ventana. Los textos están en inglés, y en las notas se puede escribir con tildes y eñes.

## License

MIT. The letters are [Barlow Semi Condensed](https://github.com/jpt/barlow) by Jeremy Tribby, under the [SIL Open Font License](core/font/OFL.txt), packed into a smaller format by [`tools/font.py`](tools/font.py).
