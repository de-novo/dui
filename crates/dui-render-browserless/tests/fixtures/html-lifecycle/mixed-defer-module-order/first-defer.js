window.__recordLifecycle('script', 'first-defer');
document.currentScript.addEventListener('load', () => window.__recordLifecycle('script-load', 'first-defer'));
