# LJ Buddy

Aplicación de control de iluminación por DMX. Forma parte de
[JayBuddies](https://jaybuddies.vercel.app/), un conjunto de
aplicaciones abiertas para sonido, iluminación y visual.

## Consola (en desarrollo)

La aplicación principal está en la raíz del repositorio, escrita en Rust con
[egui](https://github.com/emilk/egui). Está pensada para pantalla táctil:
todo se maneja con botones grandes en pantalla y los valores se cargan con
teclados propios.

- **Screens:** 9 Screens; cada botón muestra una miniatura de su contenido y,
  al mantenerlo apretado, ofrece Copy, Paste, Move y Clear.
- **Ventanas:** al tocar una parte vacía se elige qué ventana abrir (pools de
  Dimmer, Position, Gobo, Colour, Beam, Focus y Control; hoja de fixtures;
  vista de escenario; programador). Se mueven arrastrando el título, se
  achican o agrandan desde la esquina y se quitan manteniendo apretado el
  título.
- **Pools:** cada uno guarda hasta 999 presets y se desplaza arrastrando.
  Tocar un preset guardado lo aplica a la selección; tocar uno vacío guarda
  ahí los valores actuales.
- **Fixtures:** en la hoja se seleccionan varios arrastrando.
- **Línea de comandos:** entiende `Fixture 1 Thru 8 At 80`, `Group 2`, `+`,
  `-`, `Full` y `Out`.
- **Command:** abre el programador como panel acoplado a la barra lateral.
  Tiene Store, Move, Copy, Delete y Label (se aplican tocando un preset o un
  efecto), Highlight (selección a blanco full), Blind (los cambios no salen
  hasta apagarlo), Attribute (elige si At y el fader cambian Dimmer, Pan o
  Tilt), Fixture y Group. Assign y Set todavía no hacen nada.
- **Effects:** ventana flotante para crear efectos de Dimmer, Pan o Tilt.
  Pueden ser universales (corren sobre la selección del momento) o selectivos
  (siempre sobre sus fixtures). Cada efecto tiene forma (Sine, Saw, Triangle,
  Square, PWM o una forma propia con puntos), phase (de menos a más, de más a
  menos, desde el centro o desde afuera), velocidad, Attack, Release, Width,
  High y Low.
- **Setup:**
  - **Screens:** tamaño de grilla (8x12, 8x16, 12x16 o 18x22).
  - **Fixtures:** grupos con sus fixtures, cada uno con ID y dirección
    `universo.dirección`.
  - **Output:** cada universo se asigna a un adaptador de red con Art-Net o
    sACN y un destino.
- **Guardado:** Screens, Setup y show se guardan al cerrar.

Todavía no envía DMX.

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
