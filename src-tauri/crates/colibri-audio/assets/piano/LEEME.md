# Grabaciones del piano

Vienen de **Salamander Grand Piano V3**, un Yamaha C5 grabado por **Alexander
Holm**, con licencia
[Creative Commons Atribución 3.0](https://creativecommons.org/licenses/by/3.0/deed.es).
Se tomaron de <https://github.com/sfzinstruments/SalamanderGrandPiano>.

La licencia pide dar crédito: por eso el nombre aparece en la app, en el sonido
del piano. No lo quites.

Cambios hechos a los originales:

- Se usan 4 de las 16 intensidades (4, 8, 12 y 16), una nota de cada tres.
- Se quitó el silencio del comienzo, así la tecla suena al instante.
- Duran 10 s como máximo y se apagan solas.
- Las cuatro intensidades de una nota tienen el mismo volumen. Colibrí decide
  cuánto sube cada una.
- Se comprimieron en Ogg Vorbis (calidad 4).

`021-1.ogg` es la nota 21 (el La más grave) con la intensidad más suave. La
afinación de cada cuerda se corrige en `src/instruments/piano.rs`.
