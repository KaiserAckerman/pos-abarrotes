<script lang="ts">
  import Icon, { type IconName } from "../components/Icon.svelte";

  let { title, icon, phase }: { title: string; icon: IconName; phase: string } = $props();
</script>

<section class="card placeholder">
  <Icon name={icon} size={48} />
  <h1>{title}</h1>
  <p class="label">Esta pantalla se construye en {phase}.</p>
</section>

<style>
  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    height: 100%;
    color: var(--color-muted-foreground);
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
    color: var(--color-foreground);
  }
</style>
