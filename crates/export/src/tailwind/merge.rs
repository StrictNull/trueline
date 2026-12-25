//! The settings for tailwind-merge, so that it knows the names of this design.


/// Where a version of tailwind-merge takes names of our own.
pub(crate) struct Merge {
    pub(crate) types: &'static str,
    /// Key in its theme, namespace.
    pub(crate) theme: &'static [(&'static str, &'static str)],
    /// Group of classes, start of the class, namespace.
    pub(crate) groups: &'static [(&'static str, &'static str, &'static str)],
}

/// Version 2 of tailwind-merge, which was made for Tailwind 3.
pub(super) const MERGE_2: Merge = Merge {
    types: "<string, string>",
    theme: &[
        ("spacing", "--spacing-"), ("borderRadius", "--radius-"), ("borderWidth", "--border-width-"), ("opacity", "--opacity-"), ("blur", "--blur-"),
    ],
    groups: &[
        ("font-size", "text", "--text-"), ("font-family", "font", "--font-"), ("font-weight", "font", "--font-weight-"),
        ("tracking", "tracking", "--tracking-"), ("max-w", "max-w", "--container-"), ("shadow", "shadow", "--shadow-"),
        ("ease", "ease", "--ease-"), ("duration", "duration", "--transition-duration-"), ("z", "z", "--z-index-"),
        ("outline-w", "outline", "--outline-width-"),
    ],
};

/// Version 3 of tailwind-merge, which was made for Tailwind 4.
pub(super) const MERGE_3: Merge = Merge {
    types: "",
    theme: &[
        ("text", "--text-"), ("font", "--font-"), ("\"font-weight\"", "--font-weight-"), ("tracking", "--tracking-"),
        ("spacing", "--spacing-"), ("container", "--container-"), ("radius", "--radius-"), ("shadow", "--shadow-"),
        ("blur", "--blur-"), ("ease", "--ease-"),
    ],
    groups: &[
        ("duration", "duration", "--transition-duration-"), ("z", "z", "--z-index-"), ("opacity", "opacity", "--opacity-"),
        ("border-w", "border", "--border-width-"), ("outline-w", "outline", "--outline-width-"),
        ("divide-x", "divide-x", "--border-width-"), ("divide-y", "divide-y", "--border-width-"),
        // One side at a time, or `border-t-thin` is taken for a colour.
        ("border-w-x", "border-x", "--border-width-"), ("border-w-y", "border-y", "--border-width-"),
        ("border-w-s", "border-s", "--border-width-"), ("border-w-e", "border-e", "--border-width-"),
        ("border-w-t", "border-t", "--border-width-"), ("border-w-r", "border-r", "--border-width-"),
        ("border-w-b", "border-b", "--border-width-"), ("border-w-l", "border-l", "--border-width-"),
    ],
};
