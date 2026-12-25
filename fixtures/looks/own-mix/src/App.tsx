export default function App() {
  return (
    <main className="bg-background text-foreground p-4">
      <button className="bg-primary text-primary-foreground rounded-md hover:bg-(--primary-hover) outline-(--primary-hover) px-3">Save</button>
      <input className="border border-input ring-2 ring-ring" />
    </main>
  );
}
