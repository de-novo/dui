ctx.fillStyle = '#ffffff'; ctx.fillRect(0, 0, 300, 150);
ctx.shadowColor = 'rgba(0,0,0,0.5)'; ctx.shadowBlur = 8; ctx.shadowOffsetX = 6; ctx.shadowOffsetY = 6;
ctx.fillStyle = '#3070e0'; ctx.fillRect(30, 30, 100, 60);
ctx.shadowColor = 'rgba(255,0,0,0.6)'; ctx.shadowBlur = 0; ctx.shadowOffsetX = 5; ctx.shadowOffsetY = -5;
ctx.beginPath(); ctx.arc(220, 80, 35, 0, Math.PI * 2); ctx.fillStyle = '#20a040'; ctx.fill();
