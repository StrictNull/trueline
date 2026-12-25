import { Accordion, AccordionItem, AccordionPanel, AccordionTrigger, type AccordionProps } from "@/components/ui/accordion";

const questions = [
  { question: "Can I get my money back?", answer: "Yes, until 24 hours before the event starts. The money is in your account within 5 days." },
  { question: "Can someone else use my ticket?", answer: "Yes. Open the ticket and choose Move ticket. The new guest gets it by email." },
  { question: "When do the doors open?", answer: "One hour before the event starts, unless the ticket says something else." },
];

/** One answer is open at a time. */
export default function Example(props: AccordionProps) {
  return (
    <Accordion defaultValue={["0"]} {...props}>
      {questions.map(({ question, answer }, index) => (
        <AccordionItem key={question} value={String(index)}>
          <AccordionTrigger>{question}</AccordionTrigger>
          <AccordionPanel>{answer}</AccordionPanel>
        </AccordionItem>
      ))}
    </Accordion>
  );
}

/** Several can be open at once, so people can compare them. */
export function Multiple() {
  return (
    <Accordion multiple defaultValue={["standard", "member"]}>
      <AccordionItem value="standard">
        <AccordionTrigger>Standard ticket, 250 kr</AccordionTrigger>
        <AccordionPanel>One seat, anywhere in the hall.</AccordionPanel>
      </AccordionItem>
      <AccordionItem value="member">
        <AccordionTrigger>Member ticket, 190 kr</AccordionTrigger>
        <AccordionPanel>One seat in the first ten rows. Bring your member card.</AccordionPanel>
      </AccordionItem>
      <AccordionItem value="group" disabled>
        <AccordionTrigger>Group ticket, sold out</AccordionTrigger>
        <AccordionPanel>Ten seats next to each other.</AccordionPanel>
      </AccordionItem>
    </Accordion>
  );
}
