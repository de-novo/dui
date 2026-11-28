<script setup>
import { columns } from './columns'
const rows = [{ phase: 'q' }]
</script>
<template><DataTable :data="rows" :columns="columns" /></template>
