// Keeps every array it makes: the memory cap must stop it.
const kept = [];
for (;;) kept.push(new Array(1e6).fill(kept.length));
