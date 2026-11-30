# LJ Buddy

Aplicación de control de iluminación por DMX. Forma parte de
[JayBuddies](https://jaybuddies.vercel.app/), un conjunto de
aplicaciones abiertas para sonido, iluminación y visual.

## Consola (en desarrollo)

La aplicación principal está en la raíz del repositorio, escrita en Rust con
[egui](https://github.com/emilk/egui). Por ahora tiene la tabla de fixtures, la
vista de escenario, el programador con teclado y la línea de comandos
(`Fixture 1 Thru 8 At 80`, `+`, `-`, `Full`, `Out`). Todavía no envía DMX.

```bash
cargo run
cargo test
```

## Complementos

| Carpeta | Qué es |
|---|---|
| [`artnet-translator/`](artnet-translator/) | **LJ Buddy ArtNet Translator**: recibe universos Art-Net por la red y los envía por interfaces USB-DMX (Enttec Open DMX, DMX USB Pro y compatibles). Incluye instalador para Windows. Su versión web de ejemplo está en [`artnet-translator/web-example/`](artnet-translator/web-example/). |

## Ideas pendientes

- [Control remoto por sesión (web + escritorio)](docs/control-remoto.md)

## Licencia

MIT. Ver [LICENSE](LICENSE).
