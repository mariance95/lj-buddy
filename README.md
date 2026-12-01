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
- **Pools:** presets por tipo (All 0, Dimmer 1, Position 2, Gobo 3, Colour 4,
  Beam 5, Focus 6, Control 7), Groups, Effects, Pages, Sequences y Views. Los
  grupos se suman a la selección (doble toque deja solo ese, mantener lo
  quita). Mantener y mover abre las opciones del objeto (en Effects abre el
  editor). Style dibuja una miniatura que se ve con grilla cuadrada o de 8x16
  o menos.
- **Sheets:** Fixture, Cue, Sequence, Effects y Preset sheet. Son
  informativas; el botón de arriba cambia lo que muestran (tocar pasa a la
  siguiente opción, mantener muestra todas).
- **Views:** Stage view (2D, con zoom y arrastre; cada vista se guarda en el
  pool de Views) y 3D view en metros, con modelos por tipo de fixture, haces,
  conos, gobos y haze.
- **Effects:** panel verde acoplado. Un efecto puede tener varios atributos
  (solo los que tienen los fixtures del show), cada uno con su forma; Pan/Tilt
  se edita en un cuadro X-Y con Circle, Figure 8, Square y formas propias.
  Los valores (Speed, Width, Phase, High, Low, Attack, Release) se tocan para
  escribirlos (con `Thru`), se arrastran o se mueven con la rueda del mouse.
- **Wheels:** debajo de Command, 4 encoders (arriba/abajo de a 1, de costado de
  a 10). Con Effects abierto manejan el efecto por páginas; con fixtures
  seleccionados muestran sus atributos y cada atributo sus sub atributos.
- **Stage View:** las vistas se crean con Store sobre el pool de Views y solo
  muestran esos fixtures. Edit muestra una grilla y permite mover fixtures,
  agregar textos, líneas, círculos y cuadrados; Setup elige qué mostrar (ID,
  nombre, ícono).
- **DMX sheet:** muestra la salida DMX de cada universo, 10 canales por fila.
- **Setup:**
  - **Screens:** tamaño de grilla (8x12, 8x16, 12x16 o 18x22).
  - **Fixtures:** layers con sus fixtures (no son los Groups del pool), cada uno con ID y dirección
    `universo.dirección`.
  - **Output:** cada universo se asigna a un adaptador de red con Art-Net o
    sACN y un destino.
- **Pages:** cada página tiene sus Screens (1.1 a 1.9, 2.1 a 2.9…). Se cambia
  desde el botón Pages (grilla de 5x8), el pool de Pages o con `Page 2 Enter`.
  Elegir un lugar vacío crea esa página.
- **Executors:** cada fader y botón (1.1, 1.2…) es un executor. Con Store se
  guarda el programador como cue (si ya hay cues: Merge, Overwrite o Add Cue);
  con más de un cue es una secuencia. Con Assign se le pone un grupo (master),
  un efecto, una secuencia o un preset. Acciones: Go +, Go -, Temp, Flash,
  Toggle, Rate 1, Learn, Full y Black. Clic derecho o mantener apretado abre la
  edición: Actions (Crossfader o Temp fader), Priority (Low, Mid, High, OTP) y
  Cues (Run Go +/Follow/Time, Fade y Delay). `Edit Exec 1.1 Cue 2` abre el cue.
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
| [`fixture-converter/`](fixture-converter/) | **LJ Buddy Fixture Converter**: convierte librerías de fixtures entre FreeStyler (.pff/.fxt), grandMA2, dot2 (.xml/.xmlp), Avolites Titan (.d4) y LJ Buddy (.json), en cualquier dirección. Incluye un creador y editor de fixtures paso a paso. Un solo `.exe` portable con ventana propia de Windows. |

## Ideas pendientes

- [Control remoto por sesión (web + escritorio)](docs/control-remoto.md)

## Licencia

MIT. Ver [LICENSE](LICENSE).
