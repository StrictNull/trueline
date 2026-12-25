// The components in an app that guest.test.mjs opens: its stylesheet reaches into them.
import "./guest.css";
import { createRoot } from "react-dom/client";
import { AsLink } from "../examples/card";
import Combobox, { Multiple } from "../examples/combobox";
import { FromButton } from "../examples/command";
import DatePicker from "../examples/date-picker";
import { WithIcon } from "../examples/input";
import NumberField from "../examples/number-field";
import { Cards } from "../examples/radio-group";
import Select from "../examples/select";
import Table from "../examples/table";
import { Accordion, AccordionItem, AccordionPanel, AccordionTrigger } from "@trueline/ui/accordion";
import { Button } from "@trueline/ui/button";
import { Checkbox } from "@trueline/ui/checkbox";
import { Field, FieldDescription, FieldLabel } from "@trueline/ui/field";
import { Input, InputGroup, InputIcon } from "@trueline/ui/input";
import { Link } from "@trueline/ui/link";
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from "@trueline/ui/popover";
import { RadioCard, RadioGroup } from "@trueline/ui/radio-group";
import { Table as Rows, TableBody, TableCell, TableRow } from "@trueline/ui/table";
import { Tabs, TabsList, TabsTab } from "@trueline/ui/tabs";

const Days = () => (
  <Tabs defaultValue="friday">
    <TabsList aria-label="Days">
      <TabsTab value="friday">Friday</TabsTab>
      <TabsTab value="saturday">Saturday</TabsTab>
    </TabsList>
  </Tabs>
);

const Filter = () => (
  <InputGroup>
    <Input aria-label="Search" />
    <Popover>
      <PopoverTrigger render={<Button size="sm" />}>Filter</PopoverTrigger>
      <PopoverContent>
        <PopoverTitle>Filter</PopoverTitle>
        <Input aria-label="Lowest price" defaultValue="100" />
        <Checkbox aria-label="Paid" />
      </PopoverContent>
    </Popover>
  </InputGroup>
);

// An app can name a group of its own, and a group from another library has the usual name.
const Phone = () => (
  <InputGroup data-slot="phone">
    <InputIcon>+</InputIcon>
    <Input aria-label="Phone" />
  </InputGroup>
);

const Theirs = () => (
  <div data-slot="input-group">
    <Input aria-label="Code" />
  </div>
);

const Terms = () => (
  <Field>
    <RadioGroup aria-label="Ticket">
      <RadioCard value="day">
        <FieldLabel>One day</FieldLabel>
        <FieldDescription>
          <Link href="#terms">Terms</Link>
        </FieldDescription>
      </RadioCard>
    </RadioGroup>
  </Field>
);

const Panel = () => (
  <div style={{ width: 300, overflowY: "auto" }}>
    <Accordion defaultValue={["name"]}>
      <AccordionItem value="name">
        <AccordionTrigger>Name</AccordionTrigger>
        <AccordionPanel>
          <Input aria-label="Name" />
        </AccordionPanel>
      </AccordionItem>
    </Accordion>
  </div>
);

const Late = () => (
  <Rows caption="Orders">
    <TableBody>
      <TableRow selected className="data-selected:bg-warning">
        <TableCell>1041</TableCell>
      </TableRow>
      <TableRow selected className="data-[selected]:bg-warning">
        <TableCell>1042</TableCell>
      </TableRow>
    </TableBody>
  </Rows>
);

const parts = { AsLink, Combobox, Multiple, FromButton, DatePicker, WithIcon, NumberField, Cards, Select, Table, Days, Filter, Phone, Theirs, Terms, Panel, Late };

createRoot(document.getElementById("root")).render(
  <main style={{ display: "grid", gap: 32, padding: 32 }}>
    <Button id="plain">Save</Button>
    {Object.entries(parts).map(([name, Part]) => (
      <section key={name} id={name}>
        <Part {...(name === "Table" && { selected: true })} />
      </section>
    ))}
  </main>,
);
