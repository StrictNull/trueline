const colors = ["--chart-1", "--chart-2"];
export default function App() {
  return (
    <main className="bg-background text-foreground p-4">
      <button className="bg-primary text-primary-foreground rounded-md px-3">Save</button>
      <i style={{ background: `hsl(var(${colors[0]}))` }}>1</i>
    </main>
  );
}
