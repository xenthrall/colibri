<!-- The name as in the logo: a play button inside the "o" and a violet accent.
     Everything is measured in `em`, so it grows with the font size. -->
<span class="wordmark font-display font-bold" role="img" aria-label="Colibrí">
  <span aria-hidden="true"
    >c<span class="letter">o<span class="play"></span></span>libr<span class="letter"
      >ı<span class="accent"></span></span
    ></span
  >
</span>

<style>
  .wordmark {
    line-height: 1;
    letter-spacing: 0.01em;
  }

  .letter {
    position: relative;
    display: inline-block;
  }

  .play,
  .accent {
    position: absolute;
    background: var(--color-violet);
  }

  .play {
    top: 0.553em;
    left: 50%;
    width: 0.13em;
    height: 0.15em;
    translate: -38% 0;
    clip-path: polygon(0 0, 100% 50%, 0 100%);
  }

  .accent {
    top: 0.12em;
    left: 0.06em;
    width: 0.2em;
    height: 0.14em;
    transform: skewX(-38deg);
    border-radius: 0.02em;
  }
</style>
