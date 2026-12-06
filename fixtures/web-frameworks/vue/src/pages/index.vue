<script setup>
const featured = true;
</script>

<template>
  <main class="fixture-shell" :class="['fixture-padded', { 'fixture-active': featured }]">
    <h1>Observation log</h1>
    <p>Review recent observations from the ridge station.</p>
    <RouterLink to="/nights">Clear nights</RouterLink>
  </main>
</template>
