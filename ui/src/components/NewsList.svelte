<script lang="ts">
  // Actualités officielles : le titre ouvre l'article sur HoYoLAB.
  import { api } from "../lib/api";
  import { newsKinds, newsUrl, type News } from "../lib/actus.svelte";
  import { ago, date } from "../lib/format";
  import Icon from "./Icon.svelte";

  let { news, compact = false }: { news: News[]; compact?: boolean } = $props();
  const when = (n: News) => (Date.now() / 1000 - n.at < 3 * 86400 ? ago(n.at) : date(n.at));
</script>

<ul>
  {#each news as n (n.id)}
    <li>
      <button class="ghost" onclick={() => api.openLink(newsUrl(n))} title="Lire sur HoYoLAB">
        <span class="grow"><span class="title" class:compact>{n.title}</span><span class="small dim">{when(n)}, {newsKinds[n.kind].toLowerCase()}</span></span>
        {#if !compact}<Icon name="external" size={16} />{/if}
      </button>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; margin: 0 calc(var(--s2) * -1); padding: 0; display: flex; flex-direction: column; gap: 2px; }
  button { width: 100%; justify-content: flex-start; text-align: left; padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; gap: var(--s3); }
  .grow { display: flex; flex-direction: column; min-width: 0; }
  .title { font-weight: 600; white-space: normal; }
  .compact { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
</style>
