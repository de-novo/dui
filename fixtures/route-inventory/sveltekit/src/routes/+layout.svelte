<script lang="ts">
  import { readSession } from "$lib/auth/session.svelte";
  void readSession;
</script>

<slot />
