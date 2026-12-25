export default function App() {
  return (
    <main className="stack xs:p-4 md:p-18 3xl:p-gutter max-w-8xl">
      <h1 className="text-hero tracking-tight">Hero</h1>
      <h2 className="font-display text-sm leading-tight">Small</h2>
      <div className="card">Card</div>
      <div className="rounded-md shadow-md shadow-brand-500/40 p-4">Box</div>
      <div className="rounded shadow-sm shadow p-4 text-ink-pale">Box</div>
      <p className="animate-rise transition ease-out duration-200">Moves</p>
      <p className="transition-colors ease-snappy blur-xs aspect-poster w-10">Moves</p>
      <a href="#" className="bg-brand-500/10 text-brand-600">Link</a>
      <p className="hidden 3xl:block">Wide</p>
      <p className="hidden xs:block md:hidden">Small</p>
    </main>
  );
}
