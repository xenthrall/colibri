<!-- The window of a panel, while this exists. It is another page drawn by the
     same interface, so there is only one `studio` and nothing to synchronize.
     Inside it, `document` and `window` are still the ones of the main window:
     a component of a panel asks its own elements for theirs. -->
<script lang="ts">
  import { mount, onMount, unmount } from "svelte";
  import { closePanelWindow, onPanelReady } from "$lib/api";
  import PanelPage from "$lib/components/shell/PanelPage.svelte";
  import { language, t } from "$lib/i18n/index.svelte";
  import type { PanelName } from "$lib/panels";
  import { listeners } from "$lib/shortcuts";
  import { studio } from "$lib/studio.svelte";
  import { theme } from "$lib/theme.svelte";

  let { panel }: { panel: PanelName } = $props();

  /** The size is saved when it stops changing. */
  const SETTLE_MS = 400;

  let page = $state.raw<Document>();

  onMount(() => {
    let opened: Window | null = null;
    let empty = () => {};
    let left = false;

    const listening = onPanelReady((ready) => {
      if (ready !== panel || !opened || left) return;
      empty();
      empty = fill(opened);
    });
    void listening.then(() => {
      if (left) return;
      // Rust decides its size and its title bar, and allows only these addresses.
      opened = window.open(`about:blank#${panel}`);
      if (opened) return;
      studio.notify(t.panels.windowFailed, "error");
      void studio.attachPanel(panel);
    });

    return () => {
      left = true;
      empty();
      void listening.then((stop) => stop());
      closePanelWindow(panel).catch((error) => studio.fail(error));
    };
  });

  /** Draws the panel in its window. Returns how to take it out. */
  function fill(opened: Window): () => void {
    page = opened.document;
    const styles = followStyles(opened.document);
    const content = mount(PanelPage, { target: opened.document.body, props: { panel } });

    opened.addEventListener("keydown", listeners.onkeydown);
    opened.addEventListener("keyup", listeners.onkeyup);
    opened.addEventListener("blur", listeners.onblur);
    opened.addEventListener("change", listeners.onchange);

    let settling: ReturnType<typeof setTimeout>;
    opened.addEventListener("resize", () => {
      clearTimeout(settling);
      settling = setTimeout(() => {
        const { innerWidth: width, innerHeight: height } = opened;
        void studio.changePanelWindow(panel, { width, height });
      }, SETTLE_MS);
    });

    return () => {
      clearTimeout(settling);
      styles.disconnect();
      void unmount(content);
    };
  }

  /** Copies the styles, also the ones that arrive later. */
  function followStyles(page: Document): MutationObserver {
    const copy = () => {
      const sheets = document.head.querySelectorAll("style, link[rel=stylesheet]");
      page.head.replaceChildren(
        ...[...sheets].map((sheet) => {
          const twin = page.importNode(sheet, true);
          // The empty page has no address to complete this one.
          if (sheet instanceof HTMLLinkElement) (twin as HTMLLinkElement).href = sheet.href;
          return twin;
        }),
      );
    };
    copy();
    const observer = new MutationObserver(copy);
    observer.observe(document.head, { childList: true, subtree: true, characterData: true });
    return observer;
  }

  $effect.pre(() => {
    if (!page) return;
    page.documentElement.dataset.theme = theme.current;
    page.documentElement.lang = language.current;
    page.title = `${studio.panelTitle(panel)} – Colibrí`;
  });
</script>
