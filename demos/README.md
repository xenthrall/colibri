# Demos

Canciones hechas con código para experimentar con Colibrí. Cada una es un proyecto
normal: se abre, se escucha, se edita y se exporta desde la app.

| Canción | Qué muestra |
| --- | --- |
| Luciérnagas | Electrónica tranquila, 100 BPM. Toda con el sintetizador: sus notas se editan en el piano roll. Mezclada con ecualizador, compresor, eco y reverb |
| Noche violeta | Hip hop lento, 82 BPM. Swing, patrones de dos compases y remates |
| Vuelo | Pop, 118 BPM. Capas que entran una por una |
| Vals de la pluma | 3/4, 132 BPM. Patrones de 12 pasos por compás |

## Abrirlas

En la app, desde la pantalla de inicio o el menú del proyecto. La primera vez la
canción se crea en la carpeta de datos de la app (en Linux,
`~/.local/share/dev.tequia.colibri/demos/`); después se abre esa misma copia, con
los cambios que le hayas hecho. Para empezar de cero, borra su carpeta.

## Escucharlas sin la app

En `src-tauri`, para crearlas todas o solo una:

```bash
cargo run -p colibri-demos
```

```bash
cargo run -p colibri-demos -- "Vuelo"
```

Aparecen en `demos/canciones/`, cada una con su mezcla en WAV al lado. Esa carpeta
no va a git. Una canción que ya existe no se reemplaza; su mezcla sí.

## Agregar otra

1. Crea `src/songs/mi_cancion.rs`; la más corta para copiar es
   `vals_de_la_pluma.rs`.
2. Agrégala a `songs/mod.rs` y a `DEMOS`, en `lib.rs`. La app la muestra sola.
3. Ejecuta `cargo test -p colibri-demos`: comprueba que abre y que no satura.

Las melodías se escriben como texto, con duraciones en semicorcheas:

```text
A3:4 -:2 C4+E4:10 | …      nota:duración, - es silencio, + junta notas
```

Las baterías, con un carácter por paso:

```text
X... x... ..o. 22x.        X fuerte, x normal, o suave, 2 a 4 un redoble
```

Si una frase o un patrón no completa sus compases, el generador se detiene y dice
cuál.

## Cómo está hecho

Es un crate, `colibri-demos`, que usa las mismas ediciones que la app, así que los
proyectos siempre salen en el formato actual. La batería queda editable paso a
paso. Una demo nueva debe usar `synth_track` y `melody`, que dejan notas que se
pueden editar; «Luciérnagas» sirve de ejemplo. Las tres primeras se hicieron antes
del sintetizador: su bajo, piano y melodía son audio creado por `synth.rs`.
