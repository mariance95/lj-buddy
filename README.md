# LJ Buddy

Aplicación de control de iluminación por DMX. Forma parte de
[JayBuddies](https://jaybuddies.vercel.app/), un conjunto de
aplicaciones abiertas para sonido, iluminación y visual.

La aplicación principal vivirá en la raíz de este repositorio y está por
comenzar a desarrollarse.

## Complementos

| Carpeta | Qué es |
|---|---|
| [`artnet-translator/`](artnet-translator/) | **LJ Buddy ArtNet Translator**: recibe universos Art-Net por la red y los envía por interfaces USB-DMX (Enttec Open DMX, DMX USB Pro y compatibles). Incluye instalador para Windows. Su versión web de ejemplo está en [`artnet-translator/web-example/`](artnet-translator/web-example/). |
| [`fixture-converter/`](fixture-converter/) | **LJ Buddy Fixture Converter**: convierte librerías de fixtures entre FreeStyler (.pff/.fxt), grandMA2, dot2 (.xml/.xmlp), Avolites Titan (.d4) y LJ Buddy (.json), en cualquier dirección. Incluye un creador y editor de fixtures paso a paso. Un solo `.exe` portable con ventana propia de Windows. |

## Ideas pendientes

- [Control remoto por sesión (web + escritorio)](docs/control-remoto.md)

## Licencia

MIT. Ver [LICENSE](LICENSE).
