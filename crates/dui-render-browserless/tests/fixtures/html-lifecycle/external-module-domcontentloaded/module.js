const record = window.__recordLifecycle;
record('script', 'external-module');
document.addEventListener('DOMContentLoaded', () => {
  record('domcontentloaded-listener', 'external-module');
  document.getElementById('target').setAttribute('data-external-module-domcontentloaded', 'yes');
});
