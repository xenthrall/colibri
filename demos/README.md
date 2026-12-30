# Demos

Canciones hechas con código para experimentar con Colibrí. Cada una es un proyecto
normal: se abre, se escucha, se edita y se exporta desde la app.

| Canción | Qué muestra |
| --- | --- |
| Carta sin abrir | Trap triste en mi menor, 144 BPM. Guitarra de nailon, piano íntimo, 808 que se desliza y batería electrónica con una caja real debajo |
| Madrugada sin ti | Balada lenta en re menor, 76 BPM. Piano, pista de acordes con guitarra de jazz y batería acústica con Humanizar |

Las dos son bases: dejan espacio en las estrofas y traen una pista «Tu voz» lista para
grabar.

## Abrirlas

En la app, desde la pantalla de inicio o el menú del proyecto. La primera vez la
canción se crea en la carpeta de datos de la app (en Linux,
`~/.local/share/dev.tequia.colibri/demos/`); después se abre esa misma copia, con
los cambios que le hayas hecho. Para empezar de cero, borra su carpeta.

## Canciones propias

La app también muestra los proyectos que haya en la carpeta `propias/`, junto a las demos
ya creadas. No van a git: es el lugar para versiones de canciones ajenas, que no se
pueden publicar.

## Escucharlas sin la app

En `src-tauri`, para crearlas todas o solo una:

```bash
cargo run -p colibri-demos
```

```bash
cargo run -p colibri-demos -- "Carta sin abrir"
```

Aparecen en `demos/canciones/`, cada una con su mezcla en WAV al lado. Esa carpeta
no va a git. Una canción que ya existe no se reemplaza; su mezcla sí.

## Agregar otra

1. Crea `src/songs/mi_cancion.rs`; copia una de las que hay.
2. Agrégala a `songs/mod.rs` y a `DEMOS`, en `lib.rs`. La app la muestra sola.
3. Ejecuta `cargo test -p colibri-demos`: comprueba que abre y que no satura.

Las melodías se escriben como texto, con duraciones en semicorcheas:

```text
A3:4 -:2 C4+E4:10 | …      nota:duración, - es silencio, + junta notas
```

Las baterías, con un carácter por paso:

```text
X... x..g ..o. 22x.        X fuerte, x normal, o suave, g casi nada, 2 a 4 un redoble
```

Si una frase o un patrón no completa sus compases, el generador se detiene y dice
cuál.

## Cómo está hecho

Es un crate, `colibri-demos`, que usa las mismas ediciones que la app, así que los
proyectos siempre salen en el formato actual y todo se puede editar: pasos, notas y
acordes. Se escriben con `Composer`, de `colibri-audio`; cada una está en `songs/`.
