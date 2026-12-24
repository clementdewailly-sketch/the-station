// Téléphone ou ordinateur : la fenêtre de l'app Windows ne descend jamais sous
// 980 px, cette disposition ne concerne donc que la version web.

import { MediaQuery } from "svelte/reactivity";

export const phone = new MediaQuery("max-width: 700px");
