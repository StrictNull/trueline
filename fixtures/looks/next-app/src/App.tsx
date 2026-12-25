export default function Home() {
  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-zinc-50 font-sans dark:bg-black">
      <main className="flex w-full max-w-3xl flex-col gap-8 px-16 py-32 bg-white dark:bg-black sm:items-start">
        <h1 className="max-w-xs text-3xl font-semibold leading-10 tracking-tight text-black dark:text-zinc-50">Get started by editing the page</h1>
        <p className="max-w-md text-lg leading-8 text-zinc-600 dark:text-zinc-400">Looking for a starting point?</p>
        <a className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-foreground px-5 text-background transition-colors hover:bg-[#383838] dark:hover:bg-[#ccc] md:w-[158px]" href="#">Deploy now</a>
        <a className="flex h-12 rounded-md border border-solid border-black/[.08] px-5 dark:border-white/[.145] shadow-md md:w-[158px]" href="#">Documentation</a>
        <code className="font-mono text-sm rounded bg-foreground/5 max-w-prose">src/page.tsx</code>
      </main>
    </div>
  );
}
