<script setup>
const featured = true;
const classFor = (active) => (active ? "fixture-runtime" : "");
</script>

<template>
  <main class="fixture-shell" :class="['fixture-padded', { 'fixture-active': featured }]">
    <h1>Observation log</h1>
    <p>Review recent observations from the ridge station.</p>
    <output :class="classFor(featured)">runtime class probe</output>
    <RouterLink to="/nights">Clear nights</RouterLink>
  </main>
</template>
