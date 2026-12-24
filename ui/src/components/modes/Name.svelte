<script lang="ts">
  // Nom français, et nom anglais dessous s'il est différent (jeu en anglais).
  let { name, en = "" }: { name: string; en?: string } = $props();
</script>

<span class="name"><strong>{name}</strong>{#if en}<span class="small dim" lang="en">{en}</span>{/if}</span>

<style>
  .name { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; text-align: left; }
  strong { font-weight: 600; overflow-wrap: anywhere; }
</style>
