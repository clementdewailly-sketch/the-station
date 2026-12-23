<script lang="ts">
  // Interrupteur avec son texte.
  let { checked = $bindable(false), label, hint = "", onchange }: { checked?: boolean; label: string; hint?: string; onchange?: (v: boolean) => void } = $props();
</script>

<label class="switch">
  <span class="text"><span>{label}</span>{#if hint}<span class="small dim">{hint}</span>{/if}</span>
  <input type="checkbox" role="switch" bind:checked onchange={(e) => onchange?.(e.currentTarget.checked)} />
</label>

<style>
  .switch { display: flex; justify-content: space-between; gap: var(--s4); cursor: pointer; }
  .text { display: flex; flex-direction: column; }
  input {
    appearance: none;
    flex: none;
    position: relative;
    width: 42px;
    height: 24px;
    margin: 0;
    padding: 0;
    border-radius: 99px;
    border: 1px solid var(--line);
    background: var(--fill-strong);
    cursor: pointer;
    transition: background var(--speed);
  }
  input::before {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--text-dim);
    transition: transform var(--glide), background var(--speed);
  }
  input:checked { background: var(--accent); border-color: var(--accent); }
  input:checked::before { transform: translateX(18px); background: var(--accent-ink); }
</style>
