const g = ctx.createLinearGradient(0, 0, 300, 0); g.addColorStop(0, '#ff0000'); g.addColorStop(0.5, '#ffff00'); g.addColorStop(1, '#0000ff');
ctx.fillStyle = g; ctx.fillRect(0, 0, 300, 70);
const r = ctx.createRadialGradient(150, 110, 5, 150, 110, 40); r.addColorStop(0, '#ffffff'); r.addColorStop(1, '#008040');
ctx.fillStyle = r; ctx.fillRect(100, 70, 100, 80);
