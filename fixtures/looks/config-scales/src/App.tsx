export default function App() {
  return (
    <main className="p-8 md:p-12">
      <h1 className="text-4xl font-bold tracking-tight">Harbour</h1>
      <p className="text-muted font-medium tracking-wide">Two boats left today.</p>
      <section className="border border-border rounded-xl p-6"><button className="bg-primary rounded px-4 text-white">Get on</button></section>
      <section className="rounded-lg shadow-sm"><code className="font-mono">23:10</code><i className="bg-secondary rounded-md">1</i></section>
    </main>
  );
}
