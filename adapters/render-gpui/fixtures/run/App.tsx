import { Route, Routes, Link } from "react-router-dom";

function Seoul() {
  return (
    <main style={{ background: "#fffaf0", padding: 28 }}>
      <h1>서울 여행</h1>
      <p>한국어 中文漢字</p>
      <Link to="/kyoto">京都</Link>
    </main>
  );
}

function Kyoto() {
  return (
    <main style={{ background: "#bbe1b5", padding: 28 }}>
      <h1>京都</h1>
      <Link to="/seoul">서울</Link>
    </main>
  );
}

export function App() {
  return (
    <Routes>
      <Route path="/seoul" element={<Seoul />} />
      <Route path="/kyoto" element={<Kyoto />} />
    </Routes>
  );
}
