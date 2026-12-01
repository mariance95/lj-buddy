# LJ Buddy

Aplicación de control de iluminación por DMX. Forma parte de
[JayBuddies](https://jaybuddies.vercel.app/), un conjunto de
aplicaciones abiertas para sonido, iluminación y visual.

## Consola (en desarrollo)

La aplicación principal está en la raíz del repositorio, escrita en Rust con
[egui](https://github.com/emilk/egui). Tiene 9 Screens con una grilla de
16 × 8; cada botón muestra una miniatura de su contenido y, al mantenerlo
apretado, ofrece Copy, Paste, Move y Clear. Las Screens se guardan al cerrar.
Al tocar una parte vacía se elige qué ventana abrir (pools de Dimmer,
Position, Gobo, Colour, Beam, Focus y Control; hoja de fixtures; vista de
escenario; programador). Las ventanas se mueven arrastrando su título, se
achican o agrandan desde la esquina y se quitan con clic derecho. Cada pool
guarda hasta 999 presets: un clic en uno guardado lo aplica a la selección y
un clic en uno vacío guarda ahí los valores actuales. La línea de comandos
entiende `Fixture 1 Thru 8 At 80`, `+`, `-`, `Full` y `Out`. Todavía no envía
DMX ni guarda los presets. En la hoja de fixtures se seleccionan varios
arrastrando, y el botón Command abre el programador como ventana flotante.

```bash
cargo run
cargo test
```

## Complementos

| Carpeta | Qué es |
|---|---|
| [`artnet-translator/`](artnet-translator/) | **LJ Buddy ArtNet Translator**: recibe universos Art-Net por la red y los envía por interfaces USB-DMX (Enttec Open DMX, DMX USB Pro y compatibles). Incluye instalador para Windows. Su versión web de ejemplo está en [`artnet-translator/web-example/`](artnet-translator/web-example/). |
| [`fixture-converter/`](fixture-converter/) | **LJ Buddy Fixture Converter**: convierte librerías de fixtures entre FreeStyler (.pff/.fxt), grandMA2, dot2 (.xml/.xmlp), Avolites Titan (.d4) y LJ Buddy (.json), en cualquier dirección. Un solo `.exe` portable con ventana propia de Windows. |

## Ideas pendientes

- [Control remoto por sesión (web + escritorio)](docs/control-remoto.md)

## Licencia

MIT. Ver [LICENSE](LICENSE).
