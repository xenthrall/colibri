# Grabaciones de las baterías

No van dentro del programa: son archivos junto a él, y **cada carpeta tiene su propia
licencia**, distinta de la de Colibrí (MIT). Si se quita una, esa batería suena como la
electrónica.

| Carpeta | Qué es | Licencia |
| --- | --- | --- |
| `acoustic/` | [DRSKit](https://github.com/sfzinstruments/DrumGizmo.DRSKit), de Lars Muldjord y Bent Bisballe Nyeng (DrumGizmo), con una batería de Jes Eiler (DRSDrums) | CC BY 4.0 |
| `rock/` | [MuldjordKit](https://github.com/sfzinstruments/DrumGizmo.MuldjordKit), de Lars Muldjord (DrumGizmo). El aro es el de DRSKit | CC BY 4.0 |
| `jazz/` | [Virtuosity Drums](https://github.com/sfzinstruments/virtuosity_drums), de Versilian Studios, tocada por Austin McMahon | CC0 |

El texto completo está en el `LICENSE.txt` de cada una. CC BY 4.0 pide nombrar a los
autores a la vista (la app lo hace junto al selector) y decir qué se cambió.

## Cambios hechos a los originales (diciembre de 2026)

- Los micrófonos de cada golpe se mezclaron en dos canales.
- Se eligieron golpes repartidos por fuerza, sin el silencio del comienzo.
- Duran 6 s como máximo y se apagan solos.
- El primer instante de los golpes, muy alto y breve, se redondeó para poder subir el
  volumen de lo demás.
- Los golpes suaves de cada pieza tienen un volumen parecido al del más fuerte.
  Colibrí decide cuánto suena cada uno.
- El tom medio de `jazz/` es el agudo, tres semitonos más grave: el original solo
  tiene dos.
- Se comprimieron en Ogg Vorbis (calidad 5).

`038-5-2.ogg` es el sonido 38 (la caja, en General MIDI), quinta fuerza, segunda toma.
