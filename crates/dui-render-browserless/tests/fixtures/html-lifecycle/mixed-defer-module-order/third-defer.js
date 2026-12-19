window.__recordLifecycle('script', 'third-defer');
document.currentScript.addEventListener('load', () => window.__recordLifecycle('script-load', 'third-defer'));
