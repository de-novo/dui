import "./app.css";

export default function Screen() {
  return (
    <main>
      <p>Paper</p>
      <div className="indicator" data-part="bar" />
      <div className="field" data-part="field" />
    </main>
  );
}
