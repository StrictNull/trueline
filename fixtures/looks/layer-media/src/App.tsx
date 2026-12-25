export default function App() {
  return (
    <main className="bg-background text-foreground">
      <header className="h-(--header-height) border-b px-(--page-padding)">Header</header>
      <div className="p-[var(--page-padding)]">Page</div>
    </main>
  );
}
