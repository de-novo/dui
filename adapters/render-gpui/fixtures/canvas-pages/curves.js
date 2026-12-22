ctx.fillStyle = '#ffffff'; ctx.fillRect(0, 0, 300, 150);
ctx.strokeStyle = '#202060'; ctx.lineWidth = 4; ctx.lineCap = 'round'; ctx.setLineDash([12, 6]);
ctx.beginPath(); ctx.moveTo(10, 140); ctx.bezierCurveTo(60, 10, 140, 10, 190, 140); ctx.stroke();
ctx.setLineDash([]); ctx.lineCap = 'butt';
ctx.fillStyle = '#e08030'; ctx.beginPath(); ctx.ellipse(240, 60, 45, 25, Math.PI / 8, 0, Math.PI * 1.5); ctx.closePath(); ctx.fill();
const p = new Path2D(); p.moveTo(210, 100); p.quadraticCurveTo(240, 70, 270, 100); p.lineTo(250, 140); p.closePath(); p.rect(225, 95, 30, 20); ctx.fillStyle = '#7040c0'; ctx.fill(p, 'evenodd');
ctx.strokeStyle = '#008040'; ctx.lineWidth = 3; ctx.strokeRect(20.5, 20.5, 50, 30);
