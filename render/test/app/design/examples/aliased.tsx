import type { ComponentProps } from "react";
import { Aliased } from "~/aliased";

// The `include` of tsconfig.json leaves this folder out, as it does in many apps.
export default (props: ComponentProps<"button">) => <Aliased {...props} />;
