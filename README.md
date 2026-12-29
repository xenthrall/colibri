<p align="center">
  <img src="src/lib/assets/colibri-illustration.svg" width="280" alt="Un colibrí de colores dentro de un anillo violeta, con barras de sonido" />
</p>

<h1 align="center">Colibrí</h1>

<p align="center">Estudio de producción musical de escritorio, libre y de código abierto.</p>

## Qué puedes hacer

- Grabar con el micrófono, una capa sobre otra, escuchando las demás pistas.
- Importar MP3, FLAC, OGG, M4A, AIFF y WAV.
- Mover, recortar, dividir, duplicar y fundir clips sin tocar el audio original.
- Mezclar con volumen, paneo, silencio y solo, y exportar a WAV.

## Tecnología

El audio y el modelo del proyecto están escritos en Rust. La interfaz usa
Tauri 2, SvelteKit, TypeScript y Tailwind CSS.

## Empezar

Necesitas Rust estable y Node.js 24. En Ubuntu, instala también:

```bash
sudo apt install pkg-config libwebkit2gtk-4.1-dev libasound2-dev librsvg2-dev libssl-dev libxdo-dev libayatana-appindicator3-dev
```

Luego, en la carpeta del proyecto:

```bash
npm install
```

```bash
npm run tauri dev
```

## Contribuir

La estructura, las reglas del código y los comandos de verificación están en
[AGENTS.md](AGENTS.md).

## Licencia

[MIT](LICENSE)
