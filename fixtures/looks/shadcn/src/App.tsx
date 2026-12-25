const Box = ({ name }: { name: string }) => (
  <section title={name}>
    <button className="bg-primary text-primary-foreground hover:bg-primary/90 rounded-md px-4 py-2 text-sm font-medium shadow-sm">Save</button>
    <button className="bg-primary/50 rounded-lg border border-input ring-2 ring-ring/50 text-base font-bold">Half</button>
    <div className="bg-card text-card-foreground rounded-xl border p-6 shadow-md">Card</div>
    <div className="bg-background text-foreground rounded-sm border-border">Page</div>
    <p className="text-muted-foreground bg-muted text-sm tracking-tight max-w-prose leading-tight">Quiet</p>
    <p className="bg-accent text-accent-foreground rounded shadow font-sans text-lg">Accent</p>
    <p className="bg-destructive font-mono text-xs dark:bg-destructive/60 dark:text-white">Bad</p>
    <p className="bg-secondary text-secondary-foreground max-w-md w-sm rounded-2xl font-semibold">Second</p>
  </section>
);
export default function App() {
  return (
    <main>
      <Box name="page" />
      <div className="dark"><Box name="dark part" /></div>
      <div className="light"><Box name="light part" /></div>
      <div className="dark"><div className="light"><Box name="light in dark" /></div></div>
      <div className="bg-popover text-popover-foreground w-72 [--radius:1rem]"><Box name="own radius" /></div>
      <div style={{ "--radius": "1.5rem" } as React.CSSProperties}><Box name="inline radius" /></div>
    </main>
  );
}
