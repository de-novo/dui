ctx.fillStyle = '#f0e0a0'; ctx.fillRect(0, 0, 300, 150);
ctx.fillStyle = '#3070e0'; ctx.beginPath(); ctx.arc(80, 75, 50, 0, Math.PI * 2); ctx.fill();
ctx.strokeStyle = '#a02020'; ctx.lineWidth = 6; ctx.lineJoin = 'round';
ctx.beginPath(); ctx.moveTo(150, 30); ctx.lineTo(280, 60); ctx.lineTo(180, 130); ctx.closePath(); ctx.stroke();
ctx.globalAlpha = 0.5; ctx.fillStyle = '#20a040'; ctx.fillRect(100, 40, 120, 60);
