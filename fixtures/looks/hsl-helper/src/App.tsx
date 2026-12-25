const color = (name: string) => `hsl(var(--${name}))`;
export default function App() {
  return (
    <main className="bg-background text-foreground p-4">
      <button className="bg-primary text-primary-foreground rounded-md px-3">Save</button>
      <i style={{ background: color("chart-1") }}>1</i>
    </main>
  );
}
