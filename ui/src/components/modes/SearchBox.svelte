<script lang="ts">
  import Icon from "../Icon.svelte";

  let { value = $bindable(""), label }: { value: string; label: string } = $props();
</script>

<label class="search">
  <Icon name="search" size={16} />
  <input type="search" placeholder={label} aria-label={label} bind:value />
</label>
