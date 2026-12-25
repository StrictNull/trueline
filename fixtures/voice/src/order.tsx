import { Send } from "lucide-react";
import submit from "./oops/click-here";

export function Order({ busy, name }: { busy: boolean; name: string }) {
  return (
    <form onSubmit={() => toast.success("Order sent successfully")}>
      <h1>Your Order History</h1>
      <h2>Pay with Vipps or Harbour Pass</h2>
      <h2>Harbour Pass Vipps Monday</h2>
      <h3>Step 2: Delivery address</h3>
      <label htmlFor="mail">Email address</label>
      <Field label="Preferred Delivery Date" description="Oops, that day is full." />
      <p className="oops">
        Something went
        wrong, {name}. <a href="https://example.com/oops">Click here</a>
      </p>
      <p>Submit the form before Friday. Read https://example.com/click-here first.</p>
      <code>throw "Oops"</code>
      <p>{t("Oops")}</p>
      <button>{busy ? "Sending" : "Submit"}</button>
      <Button><Send /><span>submit</span></Button>
      <Button>Submit {name}</Button>
      <Button>Submit claim</Button>
      {/* trueline-allow voice-case: the printed form says it this way */}
      <Button>Send Tax Return</Button>
    </form>
  );
}
