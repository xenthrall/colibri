# Arquitectura

```text
Interfaz (Svelte)          muestra el estado y pide cambios
   │  src/lib/api.ts
Comandos (Tauri)           traducen: sin lógica de audio
   │  src-tauri/src/commands.rs
Studio                     lo que la app puede hacer
   ├── files               disco: proyecto, audio, importar, exportar
   ├── model               qué es una canción y cómo se edita
   ├── engine              convierte el modelo en sonido y graba
   ├── hearing             averigua el tempo, los compases, el tono y las notas de una grabación
   ├── instruments         cómo suena cada instrumento
   └── effects             qué le pasa a un sonido ya hecho
```

Todo lo que está debajo de los comandos vive en
`src-tauri/crates/colibri-audio/src/` y no conoce Tauri.

`demos/` es un crate aparte: compone canciones con las mismas ediciones que usa la
interfaz, y los comandos lo llaman para abrirlas.

`src-tauri/crates/colibri-assistant/` es otro: el asistente. Usa `colibri-audio`, que no
sabe que existe. Los dos escriben música con `Composer` (`model/composer.rs`), que mide
todo en compases, y con las melodías como texto de `model/notation.rs`.

`src-tauri/src/window.rs` abre las ventanas y les pone el tema claro u oscuro: la
principal y, si se pide, una por panel (ver "Paneles" en [`interfaz.md`](interfaz.md)).

## Qué va en cada carpeta

| Carpeta | Contiene | No contiene |
| --- | --- | --- |
| `model/` | Proyecto, pistas, clips, patrones, tempo, ediciones, deshacer | Disco, tarjeta de sonido, reloj real |
| `instruments/` | Cómo suena cada instrumento | Cuándo suena cada nota |
| `effects/` | Ecualizador, compresor, eco, reverb, limitador | En qué orden se aplican |
| `engine/` | Mezcla, consola, secuenciador, metrónomo, reproducción, tocar en vivo, micrófono | Reglas de edición |
| `hearing/` | Lo que se sabe de una grabación al oírla | Cambiar el proyecto: solo propone |
| `files/` | Sesión, migraciones, WAV, decodificar, picos, exportar | Nada de tiempo real |
| `studio/` | Une todo: transporte, grabación, estado para la interfaz | Cálculo de audio |

Las dependencias van hacia abajo. La única excepción es que las ediciones
reciben `Sources` (de `files/source.rs`) para saber cuánto dura un audio.

## Recorrido de una edición

1. La interfaz llama a `studio.edit({ type: "setSteps", … })`.
2. El comando `edit` la convierte en `Edit` y llama a `Studio::edit`.
3. `Session::edit` la aplica a una copia del proyecto. Si falla, no cambió nada;
   si sale bien, la versión anterior pasa al historial.
4. `Studio` arma un `Plan` nuevo y lo manda por una cola al hilo que mezcla.
5. El comando devuelve el estado completo y la interfaz lo muestra.

Una función nueva casi siempre sigue este mismo camino.

## Recorrido de una base

1. El panel llama a `composeBase`. `compose_base` (`src-tauri/src/assistant.rs`) toma una
   copia de la canción y suelta el `Studio`: se puede seguir trabajando.
2. `Assistant::compose` manda el pedido, `prompts/base.md` y lo que se sabe de la canción
   (`base::context`). El modelo responde con una herramienta, `write_song`.
3. `tidy.rs` corrige los descuadres pequeños y `Base::read` escribe todo en una canción de
   prueba. Lo que esté mal vuelve al modelo, junto, y él manda solo esas pistas
   (`fix_tracks`). Son cuatro intentos.
4. `Base::level` la mezcla para decidir su volumen, y queda esperando en Rust.
5. Al agregarla, `Studio::add_base` la escribe como un solo cambio. `remove_base` lo quita
   mientras siga siendo el último.

## Recorrido de un cambio

1. El panel llama a `changeSong`, para toda la canción o para una sola pista.
2. `score::describe` escribe la canción como texto: partes, notas, acordes, golpes y
   ajustes. De una grabación solo dice en qué compases suena.
3. El modelo responde con `change_song`, solo lo que debe quedar distinto. `Change::read`
   lo aplica a una copia; lo que no toca sigue idéntico, y las notas que siguen conservan
   su fuerza y su soltura.
4. Colibrí compara la copia con la original y le muestra al modelo las diferencias reales,
   para que las revise una vez contra el pedido. Esas mismas ve el usuario.
5. Al escucharlo se escribe como una base, en un solo paso. «Antes» y «Después» lo quitan y
   lo ponen mientras suena. Si las pistas que toca cambiaron entretanto, no se aplica
   (`SongChanged`).

`written.rs` tiene lo que comparten los dos recorridos, y `prompts/notation.md`, la notación
que se le explica al modelo.

## Hilos

| Hilo | Qué hace | Puede bloquearse |
| --- | --- | --- |
| Ventana | Dibuja | No |
| Comandos | Ediciones, disco | Sí |
| Mezcla (`playback_thread`) | Llena la cola de audio cada 5 ms | Poco |
| Teclado (`keyboard.rs`) | Llena la cola corta de lo que se toca | Muy poco |
| Callback de salida | Copia de la cola al dispositivo | **Nunca** |
| Callback de entrada | Copia del micrófono a una cola | **Nunca** |
| Escritor de grabación | Pasa la cola al WAV | Sí |
