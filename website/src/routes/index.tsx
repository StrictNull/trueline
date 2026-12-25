import { createFileRoute } from "@tanstack/react-router";
import { Check } from "@/components/home/check/check";
import { Contrast } from "@/components/home/contrast";
import { Contract } from "@/components/home/contract";
import { Looks } from "@/components/home/looks/looks";
import { Hero } from "@/components/home/hero/hero";
import { Platforms } from "@/components/home/platforms/platforms";
import { Sources } from "@/components/home/sources";
import { Start } from "@/components/home/start";
import { Footer } from "@/components/site/footer";
import { Header } from "@/components/site/header";

export const Route = createFileRoute("/")({ component: Home });

function Home() {
  return (
    <>
      <Header />
      <main id="content">
        <Hero />
        <Sources />
        <Contract />
        <Check />
        <Looks />
        <Contrast />
        <Platforms />
        <Start />
      </main>
      <Footer />
    </>
  );
}
