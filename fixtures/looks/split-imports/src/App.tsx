export default function App() {
  return (
    <main className="bg-background text-foreground p-4">
      <button className="bg-primary text-primary-foreground rounded-md px-3 text-sm font-medium transition duration-(--duration-fast)">Save</button>
      <div className="border border-border bg-card rounded-lg shadow-md p-(--card-pad)">Card</div>
    </main>
  );
}
