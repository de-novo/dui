window.__recordLifecycle('script', 'sync-external');
document.currentScript.addEventListener('load', () => window.__recordLifecycle('script-load', 'sync-external'));
