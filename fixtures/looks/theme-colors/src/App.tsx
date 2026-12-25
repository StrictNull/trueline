export default function App() {
  return (
    <main className="bg-background text-foreground">
      <section title="page">
        <button className="btn">Class of its own</button>
        <button className="bg-primary">Utility</button>
        <button className="bg-[var(--color-primary)]">Arbitrary</button>
      </section>
      <div data-theme="dark" className="bg-background">
        <section title="dark part">
          <button className="btn">Class of its own</button>
          <button className="bg-primary">Utility</button>
          <button className="bg-[var(--color-primary)] border-(--color-border)">Arbitrary</button>
        </section>
      </div>
      <div style={{ "--color-primary": "#be123c" } as React.CSSProperties}>
        <section title="colour of the customer">
          <button className="btn">Class of its own</button>
          <button className="bg-primary">Utility</button>
          <button className="bg-primary/20 text-primary">Utility</button>
        </section>
      </div>
    </main>
  );
}
