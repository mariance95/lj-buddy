# LJ Buddy Fixture Converter

Complemento de [LJ Buddy](../README.md). Convierte librerías de fixtures entre
programas de iluminación, en cualquier dirección:

| Programa | Lee | Escribe |
|---|---|---|
| FreeStyler DMX | `.pff`, `.fxt` | `.pff` (el `.fxt` con sus imágenes de colores y gobos) |
| grandMA2 | `.xml`, `.xmlp` (librería interna) | `.xml` |
| dot2 | `.xml`, `.xmlp` (librería interna) | `.xml` (mismo formato que grandMA2) |
| Avolites Titan | `.d4` | `.d4` |
| LJ Buddy | `.json` | `.json` |

También acepta `.zip` con fixtures adentro y carpetas enteras.

## Uso

Es un solo `.exe` portable: no necesita instalación. Al abrirlo aparece la
ventana del programa (usa WebView2, que ya viene con Windows 10 y 11; si
falta, el panel se abre en el navegador).

1. Arrastrá archivos o carpetas a la ventana (o usá **Elegir archivos** / **Elegir carpeta**).
2. Elegí el formato de destino.
3. **Convertir** y después **Descargar** el `.zip` con el resultado (queda en Descargas).

Cada archivo muestra un reporte con lo que no se pudo pasar exacto. Cerrar la
ventana cierra el programa. Si lo abrís otra vez mientras está abierto, se
trae al frente la ventana que ya estaba.

### Crear o editar un fixture

La pestaña **Crear / Editar** arma fixtures nuevos o corrige existentes, paso a paso:

1. **Plantilla o archivo**: empezás desde una plantilla (PAR RGB, RGBW, cabeza
   móvil spot, wash, barra de píxeles, strobo, láser o en blanco) o abrís
   cualquier fixture de los formatos de arriba. Desde **Convertir** también se
   puede mandar un fixture al editor con **Editar en el creador**.
2. **Datos**: fabricante, nombre, tipo, ángulo de haz, peso, recorrido de pan y tilt.
3. **Canales**: agregás atributos desde la paleta, los ordenás arrastrando,
   activás 16 bit y elegís el valor inicial. Los modos se agregan, duplican y
   renombran (doble clic). Una revisión avisa huecos, canales repetidos y
   atributos que grandMA2 no acepta.
4. **Rangos**: barra 0–255 con cortes que se arrastran, nombre, tipo y color
   de cada rango, y atajos por tipo de canal (rueda de color, shutter, gobos…).
5. **Celdas**: elegís qué canales forman un píxel y cuántos tiene el equipo.
6. **Exportar**: a uno o varios programas a la vez, viendo antes los avisos de
   cada uno. El trabajo se guarda solo como borrador y se puede guardar como `.json`.

### Desde la consola

Con argumentos no abre la ventana y escribe el resultado en la consola:

```
lj-buddy-fixture-converter -to avolites -out salida "C:\mis fixtures"
lj-buddy-fixture-converter -to freestyler -out salida equipo.d4 otro.xml
```

`-to` acepta `freestyler`, `grandma2`, `dot2`, `avolites` o `ljbuddy`.

## Cómo importar el resultado

- **grandMA2 / dot2**: copiá los `.xml` a la carpeta `importexport` del
  pendrive o de onPC e importalos desde *Setup → Patch → Fixture Types → Import*.
- **Avolites Titan**: copiá los `.d4` a la carpeta de personalities de usuario
  (`UserPersonalities`) o abrilos con Personality Builder.
- **FreeStyler**: importá el `.pff` desde el editor de fixtures, o descomprimí
  el `.fxt` y sus imágenes en la carpeta `FFX` de FreeStyler.

## Qué se convierte

- Modos, canales en orden, canales de 16 bits (fino) y valores por defecto.
- Atributos: dimmer, shutter/strobe, pan/tilt, mezcla de color (RGB, blanco,
  ámbar, UV, lima, CMY, CTO), ruedas de color y de gobos con sus slots y
  colores, rotación de gobos y prisma, zoom, foco, iris, frost, macros y
  efectos.
- Rangos DMX con nombre (por ejemplo "Lamp On", "Strobe", "Reset").
- Equipos de varias celdas o píxeles (barras LED, cabezas con anillos).
  FreeStyler no tiene celdas: al escribir quedan como lista plana, y al leer
  se reconstruyen cuando el patrón de colores se repite.
- Varios archivos de MA del mismo equipo (uno por modo) se juntan en un solo
  `.d4` o `.json` con todos los modos.

## Límites conocidos

- El formato `.fxt` de FreeStyler no está documentado; se dedujo de archivos
  reales. Hay campos menores cuyo significado no se conoce y se escriben con
  valores neutros.
- grandMA2 no admite el mismo atributo dos veces en un módulo (salvo
  dimmer y shutter, que tienen variante "2"); los repetidos quedan como
  canales genéricos y se avisa en el reporte.
- Las imágenes de gobos no se traducen entre programas: FreeStyler recibe
  imágenes genéricas y las de color se generan con el color de cada slot.
- grandMA3 todavía no: usa GDTF, que es el próximo formato a sumar.

## Compilar

```bash
./build.sh            # requiere Go 1.25 o posterior
go test ./...         # pruebas con fixtures sintéticos
FIXTURE_SAMPLES=carpeta MA_LIBRARY=carpeta go test ./internal/convert   # con librerías reales
```
