export default function App() {
  return (
    <div className="min-h-screen bg-gray-50">
      <h1 className="text-3xl font-bold tracking-tight text-gray-900">Orders</h1>
      <p>Text without a class</p>
      <p className="font-sans text-gray-600 max-w-prose">Text</p>
      <button className="rounded-md bg-indigo-600 px-3 py-2 text-sm font-semibold text-white shadow-sm">New</button>
      <div className="rounded-lg shadow border p-6 blur-sm">Card</div>
      <div className="rounded-xl shadow-md border p-6 max-w-md ease-in-out duration-200 transition">Card</div>
      <code className="font-mono rounded">x</code>
      <input className="rounded-sm border" placeholder="Search" />
    </div>
  );
}
