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
- **Command:** panel acoplado a la barra lateral con Store (rojo), Move, Copy,
  Delete y Label (se aplican tocando un lugar de un pool), Highlight, Blind,
  Attribute, Fixture, Group y Preset (`Fixture 1 Thru 10 At Preset 4.1`).
  Assign y Set todavía no hacen nada.
- **Pools:** presets por tipo (All 0, Dimmer 1, Position 2, Gobo 3, Colour 4,
  Beam 5, Focus 6, Control 7), Groups, Effects, Pages, Sequences y Views.
  Guardar en un pool siempre pide un nombre.
- **Sheets:** Fixture, Cue, Sequence, Effects y Preset sheet. Son
  informativas; el botón de arriba cambia lo que muestran (tocar pasa a la
  siguiente opción, mantener muestra todas).
- **Views:** Stage view, con zoom y arrastre; cada vista se guarda en el pool
  de Views.
- **Effects:** panel verde acoplado. Se crea eligiendo un atributo con
  fixtures seleccionados o tocando un lugar vacío del pool de Effects. Formas
  con miniatura (y formas propias que se pueden borrar), phase con íconos y
  todos los valores con slider y teclado, que acepta `Thru` para repartirlos
  entre los fixtures.
- **Setup:**
  - **Screens:** tamaño de grilla (8x12, 8x16, 12x16 o 18x22).
  - **Fixtures:** grupos con sus fixtures, cada uno con ID y dirección
    `universo.dirección`.
  - **Output:** cada universo se asigna a un adaptador de red con Art-Net o
    sACN y un destino.
- **Pages:** cada página tiene sus Screens (1.1 a 1.9, 2.1 a 2.9…). Se cambia
  desde el botón Pages (grilla de 5x8), el pool de Pages o con `Page 2 Enter`.
  Elegir un lugar vacío crea esa página.
- **Faders y botones:** arriba, al lado de las Screens. El + agrega una screen
  de Faders (12 en 3 grupos de 4, con 3 botones arriba y 2 abajo) o de
  Botones (6 grupos de 16). Se numeran por página y siguen de una screen a la
  otra (1.1–1.12, 1.13…). Manteniendo apretada una: Edit, Copy, Move, Delete.
- **Guardado:** botón Save arriba a la derecha. Un toque abre New, Open, Save
  y Save as; dos toques hacen un backup rápido. El show es un archivo
  `.buddy` (un zip) con `show/` en JSON separado en common, connection,
  fixtures, sequences, cues, presets, effects e history; `backup/` con el
  guardado anterior, y `autosave/` con los backups automáticos (cada 15
  minutos y hasta 10 por defecto, configurable en Setup → Backups hasta 100).
  Al salir siempre pide confirmación.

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
