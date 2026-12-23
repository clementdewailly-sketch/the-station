// Repère glissant : suit l'élément actif d'un groupe (menu, onglets, choix).
// Pose sa position dans --gx, --gy, --gw et --gh ; le style fait le reste.

import type { Attachment } from "svelte/attachments";

export function glide(active: unknown): Attachment<HTMLElement> {
  return (box) => {
    void active;
    const place = () => {
      const el = box.querySelector<HTMLElement>('[data-active="true"]');
      box.toggleAttribute("data-empty", !el);
      if (!el) return;
      box.style.setProperty("--gx", `${el.offsetLeft}px`);
      box.style.setProperty("--gy", `${el.offsetTop}px`);
      box.style.setProperty("--gw", `${el.offsetWidth}px`);
      box.style.setProperty("--gh", `${el.offsetHeight}px`);
    };
    place();
    const seen = new ResizeObserver(place);
    seen.observe(box);
    for (const c of box.children) seen.observe(c);
    return () => seen.disconnect();
  };
}
