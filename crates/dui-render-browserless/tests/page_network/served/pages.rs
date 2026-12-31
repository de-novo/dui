//! Original application inputs for the served worker.
pub(super) const RECONNECT: &str = r#"<!doctype html><p>first</p><script>
  const connect = () => {
    const stream = new EventSource('/events');
    stream.onmessage = ({ data }) => { if (data === 'close') stream.close(); document.querySelector('p').textContent = data; };
    stream.onerror = () => { setTimeout(connect, 1000); location.reload(); };
  };
  connect();
</script>"#;
pub(super) const FAILED_SOCKET: &str = r#"<!doctype html><script>
    const socket = new WebSocket(location.origin.replace('http', 'ws'));
    socket.onerror = socket.onclose = () => { socket.close(); setTimeout(() => location.reload(), 100); };
  </script>"#;
pub(super) const ADDRESS: &str = r#"<!doctype html><p></p><script>
  const show = (text) => { document.querySelector('p').textContent += text + ' '; };
</script><script src="/part.js"></script><script>
  for (const host of [location.hostname, 'localhost', '127.0.0.1', '[::1]'])
    new EventSource('http://' + host + ':' + location.port + '/events')
      .onmessage = ({ data }) => show(host + '=' + data);
</script>"#;
pub(super) const EMPTY: &str = r#"<!doctype html><body><script>
      new EventSource('/events').onmessage = ({ data }) => {
        const shown = document.createElement('p');
        shown.textContent = data;
        document.body.append(shown);
      };
    </script>"#;
pub(super) const ASSET: &str = r#"<!doctype html><p>page</p><script>
      fetch('https://cdn.example/image');
      const xhr = new XMLHttpRequest();
      xhr.open('GET', 'https://cdn.example/image');
      xhr.send();
    </script>"#;
pub(super) const WAIT: &str = r#"<!doctype html><p>page</p><script>
      new EventSource('/events').onmessage = () => import('/waiting.js');
    </script>"#;
pub(super) const SLOW: &str =
    r#"<!doctype html><p>page</p><script type="module" src="/main.js"></script>"#;
pub(super) const UPDATE: &str = r#"<!doctype html><p>page</p><script>
      const stream = new EventSource('/events');
      stream.onmessage = async ({data}) => {
        if (data === 'start') {
          try { await fetch('/?stall'); } catch { document.querySelector('p').textContent = 'failed'; }
        } else document.querySelector('p').textContent = data;
      };
    </script>"#;
pub(super) const BUSY: &str = r#"<!doctype html><p>first</p><script>const show = (text) => { document.querySelector('p').textContent += ' ' + text; };
    setTimeout(() => {
      const socket = new WebSocket('ws://' + location.host + '/live');
      socket.onopen = () => show('open');
      socket.onerror = () => show('error');
    });
    // The name is looked up during the first part, and the connection starts right before the next.
    const work = () => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 300);
    for (let part = 0; part < 4; part += 1) setTimeout(work, part);</script>"#;
pub(super) const REFUSED: &str = r#"<!doctype html><p>first</p><script>const show = (text) => { document.querySelector('p').textContent += ' ' + text; };
    const socket = new WebSocket('ws://' + location.host + '/other');
    socket.onerror = () => show('error');
    socket.onclose = ({ code, wasClean }) => show(['close', code, wasClean, socket.readyState].join(' '));</script>"#;
