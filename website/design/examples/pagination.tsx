import { useState } from "react";
import { Pagination, type PaginationProps } from "@/components/ui/pagination";

/** Each page has its own address, so it can be shared and opened in a new tab. */
export default function Example(props: Partial<PaginationProps>) {
  return <Pagination page={6} pageCount={24} link={(page) => <a href={`#page-${page}`} />} {...props} />;
}

/** Without an address to go to, use buttons. */
export function WithButtons() {
  const [page, setPage] = useState(1);
  return (
    <Pagination
      aria-label="Pages of guests"
      page={page}
      pageCount={5}
      link={(page) => <button type="button" onClick={() => setPage(page)} />}
    />
  );
}

/** In a narrow place only the arrows and the position are left. */
export function Narrow() {
  return (
    <Pagination
      aria-label="Pages of orders"
      className="max-w-64"
      page={3}
      pageCount={12}
      link={(page) => <a href={`#orders-${page}`} />}
    />
  );
}
