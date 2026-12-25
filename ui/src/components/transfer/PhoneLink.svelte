<script lang="ts">
  // Du PC à l'iPhone : le même bouton envoie d'un côté et reçoit de l'autre.
  import { inWeb } from "../../lib/api";
  import Icon from "../Icon.svelte";

  let { kind = "" }: { kind?: "" | "primary" | "ghost" } = $props();
  let open = $state(false);
  // Écrit en toutes lettres pour que chaque version n'emporte que sa fenêtre.
  const window = import.meta.env.MODE === "web" ? () => import("./ReceivePc.svelte") : () => import("./SendPhone.svelte");
</script>

<button class={kind} onclick={() => (open = true)}><Icon name={inWeb ? "receive" : "phone"} size={17} />{inWeb ? "Recevoir du PC" : "Envoyer vers l'iPhone"}</button>
{#if open}{#await window() then { default: Window }}<Window onclose={() => (open = false)} />{/await}{/if}
