import type { ComponentProps } from "react";
import { good as Button } from "~/cases";

export const Aliased = (props: ComponentProps<"button">) => <Button {...props} />;
