use super::draft::renamed;
use super::share_helper;

#[test]
fn a_word_with_the_name_of_the_token() {
    for (word, variable, want) in [
        ("text-destructive-foreground", "--color-destructive-foreground", "text-ui-destructive-foreground"),
        ("hover:rounded-t-card", "--radius-card", "hover:rounded-t-ui-card"),
        ("--info-border", "--info-border", "--ui-info-border"),
        ("z-sticky", "--z-index-sticky", "z-ui-sticky"),
    ] {
        assert_eq!(renamed(word, variable), want);
    }
}

#[test]
fn only_the_standard_helper_is_replaced() {
    let standard = "import { clsx, type ClassValue } from 'clsx'\nimport { twMerge } from \"tailwind-merge\"\n\n\
export function cn(...inputs: ClassValue[]) {\n  return twMerge(clsx(inputs))\n}\n";
    assert_eq!(share_helper(standard).unwrap(), "export { cn } from './trueline'\n");
    let split = standard.replace("import { clsx, type ClassValue } from 'clsx'", "import type { ClassValue } from \"clsx\";\nimport { clsx } from \"clsx\";");
    assert_eq!(share_helper(&split).unwrap(), "export { cn } from \"./trueline\";\n", "a type can have a line of its own");
    // Words in a comment are no import, and an apostrophe in one is no text.
    let note = "/*\nimport helpers for class names\n*/\n";
    assert_eq!(share_helper(&format!("{note}{standard}")).unwrap(), format!("{note}\nexport {{ cn }} from './trueline'\n"));
    let noted = standard.replace("{ clsx, type ClassValue }", "{\n  clsx, // don't rename\n  type ClassValue,\n}");
    assert_eq!(share_helper(&format!("{noted}// It's the only helper here\n")).unwrap(), "export { cn } from './trueline'\n// It's the only helper here\n");
    // An import can take several lines, and other code in the file can call `cn`.
    let long = standard.replace("{ twMerge }", "{\n  twMerge,\n}").replace("{ clsx, type ClassValue }", "{\n  clsx,\n  type ClassValue,\n}");
    assert_eq!(share_helper(&long).unwrap(), "export { cn } from './trueline'\n");
    let ring = "export function ring(more?: string) {\n  return cn(\"focus-visible:ring-2\", more)\n}\n";
    assert_eq!(share_helper(&format!("{long}\n{ring}")).unwrap(), format!("import {{ cn }} from './trueline'\nexport {{ cn }}\n\n{ring}"));
    let more = format!("{standard}\nexport const join = (a: string) => clsx(a);\n");
    let out = share_helper(&more).unwrap();
    assert!(out.contains("from 'clsx'") && !out.contains("tailwind-merge") && out.contains("export const join"), "{out}");
    assert_eq!(share_helper(&standard.replace("clsx(inputs)", "clsx(inputs, \"x\")")), None);
    // These know names that the generated one does not.
    let made = "import { extendTailwindMerge } from \"tailwind-merge\"\n\nconst twMerge = extendTailwindMerge({ extend: {} })";
    for other in [made, "import { twMerge } from \"./tw-merge\"", "import { extendTailwindMerge as twMerge } from \"tailwind-merge\""] {
        assert_eq!(share_helper(&standard.replace("import { twMerge } from \"tailwind-merge\"", other)), None, "{other}");
    }
    let both = format!("{}\nexport const other = extendTailwindMerge({{}})\n", standard.replace("{ twMerge }", "{ extendTailwindMerge, twMerge }"));
    assert!(share_helper(&both).unwrap().contains("import { extendTailwindMerge, twMerge }"), "a name that is still used keeps its import");
}
