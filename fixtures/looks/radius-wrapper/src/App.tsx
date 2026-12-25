export default function App() {
  return (
    <main>
      <button className="rounded-md bg-primary">Save</button>
      <div style={{ "--radius": "1rem" } as React.CSSProperties}>
        <button className="rounded-md bg-primary">Save</button>
        <div className="rounded-xl border p-4">Card</div>
        <div className="rounded-lg border p-4">Card</div>
      </div>
      <div className="[--radius:9999px]">
        <button className="rounded-md bg-primary">Pill</button>
        <input className="rounded-lg border" />
      </div>
    </main>
  );
}
