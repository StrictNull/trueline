const chart = { desktop: { label: "Desktop", color: "hsl(var(--chart-1))" } };
export default function App() {
  return (
    <main className="bg-background text-foreground p-4">
      <button className="bg-primary text-primary-foreground rounded-md px-3">Save</button>
      <svg width="40" height="40"><rect width="40" height="40" fill={chart.desktop.color} style={{ fill: chart.desktop.color }} /></svg>
      <div className="border border-[hsl(var(--border))] p-4">Card</div>
    </main>
  );
}
