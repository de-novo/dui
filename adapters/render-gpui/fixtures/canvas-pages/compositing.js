ctx.fillStyle = '#3070e0'; ctx.beginPath(); ctx.arc(100, 75, 50, 0, Math.PI * 2); ctx.fill();
ctx.globalCompositeOperation = 'destination-out'; ctx.fillRect(90, 50, 120, 50);
ctx.globalCompositeOperation = 'destination-over'; ctx.fillStyle = '#f0e0a0'; ctx.fillRect(0, 0, 300, 150);
ctx.globalCompositeOperation = 'multiply'; ctx.fillStyle = '#ff8080'; ctx.fillRect(180, 20, 80, 110);
