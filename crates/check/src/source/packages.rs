//! Packages with components that draw something else than a web page, or bring icons.

pub(crate) const ICON_PACKAGES: [&str; 12] = [
    "lucide-react", "@radix-ui/react-icons", "react-icons", "@tabler/icons-react", "@heroicons/react",
    "@phosphor-icons/react", "phosphor-react", "@hugeicons", "react-feather", "@iconify/react", "iconoir-react",
    "@remixicon/react",
];

/// Packages whose icons turn a prop into a `<title>`, which is what a screen reader says.
pub(super) const TITLES: [(&str, &str); 3] = [("react-icons", "title"), ("@tabler/icons-react", "title"), ("@phosphor-icons/react", "alt")];

/// Packages whose `Image` is an `<img>`.
pub(super) const IMAGES: [&str; 12] = [
    "next/image", "next/legacy/image", "next/future/image", "@unpic/react", "@imagekit/next", "@imagekit/react", "@chakra-ui/react",
    "@mantine/core", "@heroui/react", "@nextui-org/react", "antd", "react-bootstrap",
];

pub(super) const PDF: &str = "@react-pdf/renderer";

/// Packages that put their `Image` on a canvas or in a document.
pub(super) const DRAWINGS: [&str; 4] = [PDF, "react-konva", "@react-three/drei", "@pixi/react"];

/// Packages that make an email.
pub(super) const EMAILS: [&str; 3] = ["@react-email", "react-email", "jsx-email"];

/// Packages that make a picture.
pub(super) const PICTURES: [&str; 3] = ["next/og", "@vercel/og", "satori"];

/// What `PDF` has for a page that shows or sends a document. Everything else in it is a part of one.
pub(super) const PDF_ON_PAGES: [&str; 8] =
    ["BlobProvider", "PDFDownloadLink", "PDFViewer", "pdf", "renderToBuffer", "renderToFile", "renderToStream", "usePDF"];

/// Whether an import is of this package, or of a part of it such as `@headlessui/react/field`.
pub(crate) fn is_of(from: &str, package: &str) -> bool {
    from.strip_prefix(package).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A file of the app: `./image`, `@/components/image`, `~/image`, `#image` or `src/image`.
pub(crate) fn is_own(from: &str) -> bool {
    from.starts_with(['.', '/', '~', '#']) || ["@/", "src/", "app/", "components/", "lib/", "ui/"].iter().any(|start| from.starts_with(start))
}
