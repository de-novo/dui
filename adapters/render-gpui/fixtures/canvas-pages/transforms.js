ctx.fillStyle = '#eeeeee'; ctx.fillRect(0, 0, 300, 150);
ctx.save(); ctx.translate(150, 75); ctx.rotate(Math.PI / 6); ctx.scale(1.5, 0.8);
ctx.fillStyle = '#3070e0'; ctx.fillRect(-40, -30, 80, 60); ctx.restore();
ctx.save(); ctx.beginPath(); ctx.arc(60, 75, 40, 0, Math.PI * 2); ctx.clip();
ctx.fillStyle = '#e04040'; ctx.fillRect(0, 0, 90, 150); ctx.restore();
ctx.setTransform(1, 0, 0.5, 1, 0, 0); ctx.fillStyle = '#20a040'; ctx.fillRect(200, 100, 40, 40);
