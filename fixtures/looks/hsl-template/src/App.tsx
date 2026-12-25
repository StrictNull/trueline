const sales = [12, 30, 21];
export default function App() {
  return (
    <main className="bg-background text-foreground p-4">
      <button className="bg-primary text-primary-foreground rounded-md px-3">Save</button>
      <div className="flex border border-border">
        {sales.map((n, i) => <i key={i} style={{ width: 20, height: n, background: `hsl(var(--chart-${i + 1}))` }} />)}
      </div>
    </main>
  );
}
