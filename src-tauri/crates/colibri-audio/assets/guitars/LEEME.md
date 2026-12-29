# Grabaciones de las guitarras

No van dentro del programa: son archivos junto a él. **Cada carpeta tiene su propia
licencia**, distinta de la de Colibrí (MIT). Si se quita una, esa guitarra deja de
sonar y lo demás sigue igual.

| Carpeta | Qué es | Licencia |
| --- | --- | --- |
| `steel/` | [FSS Steel-String Acoustic Guitar](https://freepats.zenvoid.org/Guitar/steel-acoustic-guitar.html), © 2008 Gary Campion (FlameStudios), modificada en 2016-2020 por roberto@zenvoid.org para FreePats | GPL 3 o posterior, con excepción |
| `nylon/` | [Spanish Classical Guitar](https://freepats.zenvoid.org/Guitar/acoustic-guitar.html), de FreePats | CC0 |
| `jazz/` | [Shinyguitar](https://github.com/sfzinstruments/karoryfer.shinyguitar), de D. Smolken (Karoryfer Samples), grabada con micrófono | CC0 |

El texto completo está en el `LICENSE.txt` de cada una.

## La excepción de la guitarra de acero

> As a special exception, if you create a composition which uses these sounds,
> and mix these sounds or unaltered portions of these sounds into the
> composition, these sounds do not by themselves cause the entire composition
> as a whole to be covered by the GNU General Public License. This exception
> does not however invalidate any other reasons why the composition might be
> covered by the GNU General Public License.

La excepción vale también para esta versión. Cubre las canciones, no los programas:
por eso estas grabaciones **no deben compilarse dentro de Colibrí**.

## Cambios hechos a los originales (diciembre de 2026)

- Un solo canal, sin el silencio del comienzo.
- Duran 7 s como máximo (5 s en `jazz/`) y se apagan solas.
- Todas tienen un volumen parecido. Colibrí decide cuánto sube cada nota.
- La afinación de cada nota se corrigió en su frecuencia de muestreo.
- Se comprimieron en Ogg Vorbis (calidad 5).

`040-2-3.ogg` es la nota 40 (el Mi más grave), segunda fuerza, tercera toma.
