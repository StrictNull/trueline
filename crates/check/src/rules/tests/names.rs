//! What a class means, and which one takes its place.

use super::{CSS, fired, fixes, replacement, run, run_file, says};
use crate::component::Design;
use crate::finding::{By, Finding};
use crate::names::Names;
use crate::rules::context::{Context, Files};
use crate::source;
use std::path::Path;
use trueline_tokens::css::Theme;
use trueline_tokens::shadcn;

#[test]
fn a_class_reads_its_variable_where_the_theme_says() {
    let with = |css: &str, change: &dyn Fn(&mut Context)| {
        fixes("text-[var(--shop-soft)]", |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
            change(c);
        }).join(" ")
    };
    let night = ".night { --shop-soft: #aaa; }";
    // The class has the value itself.
    assert_eq!(with(&format!("@theme inline {{ --color-soft: var(--shop-soft); }} {night}"), &|_| {}), "text-soft");
    // Tailwind reads it once for the page, so a part of the page with another value keeps the one of the page.
    let plain = "@theme { --color-soft: var(--shop-soft); }";
    assert_eq!(with(plain, &|_| {}), "text-soft");
    assert_eq!(with(&format!("{plain} @media (prefers-color-scheme: dark) {{ :root {{ --shop-soft: #aaa; }} }} html.dark {{ --shop-soft: #bbb; }}"), &|_| {}), "text-soft");
    for part in [night, ".dark { --shop-soft: #aaa; }", "body { --shop-soft: #aaa; }", "main { --shop-soft: #aaa; }", ".night { --color-soft: #aaa; }"] {
        assert_eq!(with(&format!("{plain} {part}"), &|_| {}), "text-soft?", "{part}");
    }
    assert_eq!(with(plain, &|c| c.set_apart = ["--color-soft".to_string()].into()), "text-soft?");
    // A class has the value of the page, and the code gives this variable another one.
    let rules = |css: &str| {
        let r = run("<p className='text-[var(--shop-soft)]'>x</p>", |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
            c.set_apart = ["--shop-soft".to_string()].into();
        });
        r.findings.iter().map(|f| f.rule).collect::<Vec<_>>()
    };
    for css in [plain, "", "@theme inline { --color-soft: var(--shop-soft); }"] {
        assert_eq!(rules(css), [""; 0], "{css}");
    }
}

#[test]
fn a_class_called_after_its_variable_comes_first() {
    let with = |css: &str, class: &str| {
        fixes(class, |c| {
            c.theme = Theme::parse(&format!("{CSS}\n{css}"));
            c.modes = c.theme.modes(shadcn::is_theme_color);
            c.variables.extend(["--color-moss", "--color-base"].map(String::from));
        }).join(" ")
    };
    // Two names for one colour. The class reads the variable, so it follows wherever that changes.
    let two = "@theme { --color-moss: #0f766e; --color-accent: var(--color-moss); }";
    for more in ["", ".night { --color-moss: #5eead4; }"] {
        assert_eq!(with(&format!("{two} {more}"), "bg-[var(--color-moss)] hover:text-(--color-moss)/50"), "bg-moss hover:text-moss/50", "{more}");
    }
    // Here the class has the value itself, and nobody knows everything that can give the variable another one.
    let inline = "@theme inline { --color-moss: var(--shop-moss); } :root { --shop-moss: #0f766e; }";
    for css in [inline, "@theme inline { --color-moss: #0f766e; }"] {
        assert_eq!(with(css, "bg-[var(--color-moss)]"), "bg-moss?", "{css}");
    }
    // The variable behind it is what the class has.
    assert_eq!(with(&inline.replace("shop-moss", "shop-ink"), "bg-[var(--shop-ink)]"), "bg-ink");
    assert_eq!(with("@theme inline { --color-moss: color-mix(in oklab, var(--shop-ink) 50%, white); }", "bg-[var(--color-moss)]"), "bg-moss?");
    // With `reference` nothing on the page has the variable.
    assert_eq!(with("@theme reference { --color-moss: #0f766e; }", "bg-[var(--color-moss)]"), "bg-moss?");
    // The class would be a size, or a colour where three numbers are.
    assert_eq!(["bg", "text"].map(|prefix| with("@theme { --color-base: #0f766e; }", &format!("{prefix}-[var(--color-base)]"))), ["bg-base", "-?"]);
    assert_eq!(with("@theme { --color-moss: 175 77% 26%; }", "bg-[hsl(var(--color-moss))]"), "bg-moss?");
}

#[test]
fn a_class_that_says_something_else_is_no_replacement() {
    let with = |css: &str, class: &str, private: &[&str]| {
        let css = format!("{CSS}\n{css}");
        fixes(class, |c| {
            c.theme = Theme::parse(&css);
            c.modes = c.theme.modes(shadcn::is_theme_color);
            let names = ["--color-moss", "--color-gr\u{f8}nn", "--color-moss\\.pale", "--color-moss-1\\.5", "--color-_moss", "--color-gray-200", "--color-moss-500"];
            c.variables.extend(names.map(String::from));
            c.names = Some(Names::new(c.theme.names(), [css.as_str()]));
            c.design = (!private.is_empty()).then(|| Design { private: private.iter().map(|name| (name.to_string(), Vec::new())).collect(), ..Design::default() });
        }).join(" ")
    };
    let moss = "@theme { --color-moss: #0f766e; }";
    assert_eq!(with(moss, "bg-[var(--color-moss)] border-(--color-moss)", &[]), "bg-moss border-moss");
    for (more, want) in [
        // Tailwind takes these first.
        ("@theme { --background-color-moss: #fff; }", "-?"), ("@theme { --fill-moss: #fff; }", "bg-moss"),
        ("@theme { --text-color-moss: #fff; --border-color-moss: #fff; }", "bg-moss"),
        // The app has more in a class with this name.
        ("@utility bg-moss { font-weight: 700; }", "-?"), (".bg-moss { background-image: none; }", "-?"), (".text-moss { color: red; }", "bg-moss"),
    ] {
        assert_eq!(with(&format!("{moss} {more}"), "bg-[var(--color-moss)]", &[]), want, "{more}");
    }
    assert_eq!(with(".p-4 { padding: 3px; }", "p-[1rem] m-[1rem]", &[]), "p-4? m-4");
    // Tailwind does not see such a name in the code.
    for (name, want) in [("gr\u{f8}nn", "-?"), ("moss\\.pale", "-?"), ("_moss", "-?"), ("moss-1\\.5", "bg-moss-1.5")] {
        assert_eq!(with(&format!("@theme {{ --color-{name}: #0f766e; }}"), &format!("bg-[var(--color-{name})]"), &[]), want, "{name}");
    }
    // These would be a finding themselves.
    assert_eq!(with("@theme { --color-gray-200: #e4e4e7; }", "bg-[var(--color-gray-200)]", &[]), "-?");
    let steps = "@theme { --color-moss-500: #15803d; }";
    assert_eq!((with(steps, "bg-[var(--color-moss-500)]", &[]), with(steps, "bg-[var(--color-moss-500)]", &["moss-500"])), ("bg-moss-500".into(), "-?".into()));
    assert_eq!((with(steps, "bg-[#15803d]", &[]), with(steps, "bg-[#15803d]", &["moss-500"])), ("bg-moss-500?".into(), "-?".into()));
    // A raw colour gets no name either whose class shows another one.
    for (more, want) in [("", "bg-moss?"), ("@theme { --background-color-moss: #fff; }", "-?"), (".bg-moss { background-image: none; }", "-?")] {
        assert_eq!(with(&format!("@theme {{ --color-moss: #15803d; }} {more}"), "bg-[#15803d]", &[]), want, "{more}");
    }
    assert_eq!(with("@theme { --color-gr\u{f8}nn: #15803d; }", "bg-[#15803d]", &[]), "-?");
    // Of a picture nothing is left in a class for a colour.
    assert_eq!(["image", "color"].map(|kind| with(moss, &format!("bg-({kind}:--color-moss)"), &[])), ["", "bg-moss"]);
}

#[test]
fn a_class_that_a_script_looks_for_keeps_its_name() {
    let fixed = |script: &str| {
        let r = run_file(&format!("export const A = () => <button className='p-[1rem]' onClick={{(e) => {script}}}>x</button>;"), |_| {});
        r.findings.iter().any(|f| f.fix.as_ref().is_some_and(|fix| fix.by == By::Trueline))
    };
    for (script, want) in [
        ("e.currentTarget.classList.remove('p-[1rem]')", false), ("e.currentTarget.classList.toggle('open', on('x'), 'p-[1rem]')", false),
        ("e.currentTarget.className.includes('p-[1rem]')", false), ("e.currentTarget.classList.remove('open')", true),
        ("e.currentTarget.classList.add('open')", true), ("(e.currentTarget?.classList)?.remove('p-[1rem]')", false),
        ("className.split(' ').includes('p-[1rem]')", false),
        ("[...e.currentTarget.classList].some((c) => c === 'p-[1rem]')", false), ("Array.from(e.currentTarget.classList).includes('p-[1rem]')", false),
        ("new Set(e.currentTarget.className.split(' ')).has('p-[1rem]')", false),
        ("[className, 'p-4'].filter(Boolean).includes('p-[1rem]')", true), ("[props.className, 'p-4'].join(' ')", true),
    ] {
        assert_eq!(fixed(script), want, "{script}");
    }
    // Code around a class can have the word `className` in it, and in the name of a function.
    for code in [
        "<p className={classNames('p-[1rem]', on && 'open')}>x</p>", "<div>{(() => { if (on) return <p className='p-[1rem]'>x</p>; return null; })()}</div>",
        "<div>{[{ icon: <i className='p-[1rem]' />, k: 1 }].map((x) => <b key={x.k}>{x.icon}</b>)}</div>",
    ] {
        let of = |looked_up: &[&str]| {
            let r = run_file(&format!("export const A = ({{ on }}) => {code};"), |c| c.looked_up = looked_up.iter().map(|s| s.to_string()).collect());
            r.findings.iter().find(|f| f.rule == "raw-size").and_then(|f| Some(f.fix.as_ref()?.by))
        };
        // Another file can look for it too.
        assert_eq!((of(&[]), of(&["p-[1rem]"])), (Some(By::Trueline), Some(By::Agent)), "{code}");
    }
}

/// What is centred is in the middle of a page that starts on the right too, and `start-1/2` would move it.
#[test]
fn half_of_the_width_is_the_same_from_both_sides() {
    says("physical-direction", &[
        ("", "<p className='absolute left-1/2 -translate-x-1/2'>x</p>", ""),
        ("", "<p className='absolute left-[50%] translate-x-[-50%]'>x</p>", ""),
        ("", "<p className='absolute right-1/2 translate-x-1/2'>x</p>", ""),
        ("", "<p className='absolute left-1/2 -translate-1/2'>x</p>", ""),
        ("", "<p className='absolute after:left-1/2 after:-translate-x-1/2'>x</p>", ""),
        ("", "<p className='absolute left-1/2'>x</p>", "?"),
        ("", "<p className='absolute left-1/2 -translate-y-1/2'>x</p>", "?"),
        ("", "<p className='absolute left-1/2 translate-x-1/2'>x</p>", "?"),
        ("", "<p className='absolute left-1/3 -translate-x-1/2'>x</p>", "?"),
    ]);
}

/// Outside of `className` and `cn()` only the words can tell.
#[test]
fn only_a_list_of_classes_is_read_as_one() {
    let found = |src: &str| run_file(src, |_| {}).findings.into_iter().map(|f| f.found).collect::<Vec<_>>();
    for src in [
        "const help = 'Write p-[1rem] and text-red-500 here';",
        "const help = 'bg-red-500 is a raw colour, so it needs another name';",
        "const is = (c) => c === 'bg-red-500' || c !== 'p-[1rem]' || 'bg-red-500' in c || ['bg-red-500', 'p-[1rem]'].includes(c);",
        "const is = (c) => c.includes('p-[1rem]') || c.startsWith('bg-red-500') || c.endsWith('bg-red-500') || c.indexOf('p-[1rem]') > 0;",
        "const to = (c) => c.replace('bg-red-500', 'bg-primary').split('p-[1rem]')[0].match('bg-red-500');",
        "const to = (c) => { switch (c) { case 'bg-red-500': return 1; } };",
        "const A = ({ c }) => <p className={cn(c === 'bg-red-500' && 'p-4', sizes['p-[1rem]'], c.includes('bg-red-500') ? 'p-2' : '')}>x</p>;",
        "const A = () => <p title='p-[1rem]' aria-label='bg-red-500' aria-description={`p-[1rem]`}>{'bg-red-500'} {on ? 'p-[1rem]' : `bg-red-500`}</p>;",
        "const A = () => <><img alt='bg-red-500' src='a' /><Input label='p-[1rem]' placeholder={on ? 'bg-red-500' : ''} /></>;",
        "const A = () => <p title={t('p-[1rem]')} aria-label={say(['bg-red-500'])}>x</p>;",
        "const done = () => toast.success('bg-red-500');",
    ] {
        assert_eq!(found(src), [""; 0], "{src}");
    }
    for (src, want) in [
        ("const looks = { active: 'bg-red-500 p-[1rem]', quiet: 'card-title text-red-600' };", &["bg-red-500", "p-[1rem]", "text-red-600"][..]),
        ("const look = 'inline-flex items-center hover:bg-red-500';", &["hover:bg-red-500"]),
        ("const look = 'group prose flex p-[1rem]';", &["p-[1rem]"]),
        ("const all = ['bg-red-500', `p-[1rem] ${more}`];", &["bg-red-500", "p-[1rem]"]),
        ("const A = () => <Card look='bg-red-500' title={<b className='p-[1rem]'>x</b>} />;", &["bg-red-500", "p-[1rem]"]),
        ("const A = () => <Card classNameTitle='bg-red-500' />;", &["bg-red-500"]),
        ("const to = (c) => c.replace('bg-primary', 'bg-red-500');", &["bg-red-500"]),
        ("const A = ({ c }) => <p className={c === 'a' ? 'bg-red-500' : { sm: 'p-[1rem]' }[c]}>x</p>;", &["bg-red-500", "p-[1rem]"]),
        // `className` is one, whatever stands in it.
        ("const A = () => <p className='some own words bg-red-500'>x</p>;", &["bg-red-500"]),
    ] {
        assert_eq!(found(src), want, "{src}");
    }
    // Names of the project count as well.
    let themed = |src: &str| {
        let names = |c: &mut Context| c.names = Some(Names::new([("--color-ink", "#111")], [".box-title {}", "@utility card { a: b }"]));
        run_file(src, names).findings.len()
    };
    assert_eq!((themed("const a = 'card ink text-ink w-[37px]';"), themed("const a = 'see ink w-[37px]';")), (1, 0));
}

/// `p-[1rem]` wins from the `p-6` of a card that puts one behind the other, and `p-4` does not.
#[test]
fn a_class_for_a_component_can_lose_there() {
    let files = [
        ("src/lib/utils.ts", "import { clsx } from 'clsx'; import { twMerge } from 'tailwind-merge'; export const cn = (...a) => twMerge(clsx(a));"),
        ("src/lib/names.ts", "export const cn = (...a) => a.join(' ');"),
        ("src/ui/card.tsx", "import { cn } from '@/lib/utils'; export const Card = ({ className }) => <div className={cn('p-6', className)} />;"),
        ("src/ui/box/index.tsx", "import { twMerge as cn } from 'tailwind-merge'; export const Box = ({ className }) => <div className={cn('p-6', className)} />;"),
        ("src/ui/tile.tsx", "export const Tile = ({ className }) => <div className={`p-6 ${className}`} />;"),
        ("src/ui/panel.tsx", "import { cn } from '../lib/names'; export const Panel = ({ className }) => <div className={cn('p-6', className)} />;"),
        ("src/ui/day.tsx", "import { format } from '@/lib/utils'; export const Day = ({ className }) => <div className={`p-6 ${className}`} />;"),
        ("src/shop/row.tsx", "import { cn } from '@/lib/utils'; export const Row = () => null;"),
        ("src/cart/row.tsx", "export const Row = () => null;"),
    ];
    let facts = files.map(|(name, src)| (name, source::read(Path::new(name), src)));
    let by = |import: &str, name: &str| {
        let src = format!("{import}
export const A = () => <{name} className='p-[1rem]' />;");
        run_file(&src, |c| c.files = Files::new(facts.iter().map(|(name, f)| (*name, f)))).findings[0].fix.as_ref().unwrap().by
    };
    for (import, name) in [
        ("import { Card } from '@/ui/card';", "Card"), ("import { Card } from '../ui/card.tsx';", "Card"), ("import { Box } from '~/ui/box';", "Box"),
        ("import { Row } from './shop/row';", "Row"), ("import Link from 'next/link';", "Link"), ("import { motion } from 'motion/react';", "motion.div"),
        ("import { X } from 'lucide-react';", "X"), ("", "div"),
    ] {
        assert_eq!(by(import, name), By::Trueline, "{import}");
    }
    for (import, name) in [
        ("import { Tile } from '@/ui/tile';", "Tile"), ("import { Panel } from '@/ui/panel';", "Panel"), ("import { Day } from '@/ui/day';", "Day"),
        // One of the two does not, a file that only exports others says nothing, and nobody knows this package.
        ("import { Row } from './row';", "Row"), ("import { Card } from '@/ui';", "Card"), ("import { Card } from '@acme/ui';", "Card"), ("", "Card"),
    ] {
        assert_eq!(by(import, name), By::Agent, "{import}");
    }
}

/// What `check --fix` changes has to look and work the same.
#[test]
fn only_class_lists_are_changed_without_a_question() {
    let by = |src: &str| {
        let facts = source::read(Path::new("a.tsx"), src);
        let fixes = run_file(src, |c| c.files = Files::new([("a.tsx", &facts)].into_iter())).findings.into_iter().filter_map(|f| f.fix);
        fixes.map(|f| (f.by, f.replace.unwrap())).collect::<Vec<_>>()
    };
    let (merge, apart) = ("import { twMerge as cn } from 'tailwind-merge';", "import { twMerge as cn } from 'tailwind-merge'; import { Card } from '@acme/ui';");
    for (import, src) in [
        ("", "const A = () => <p className='p-[1rem]'>x</p>;"), ("", "const A = () => <p {...rest} className='p-[1rem]'>x</p>;"),
        (merge, "const A = () => <div className={cn('p-[1rem]', b)} />;"), (merge, "const a = cva('p-[1rem]');"),
        (merge, "const a = { className: 'p-[1rem]' };"), (merge, "const a = { className: 'p-[1rem]' }; const A = () => <p {...a} />;"),
    ] {
        assert_eq!(by(&format!("{import} {src}")), [(By::Trueline, "p-4".to_string())], "{src}");
    }
    for (import, src) in [
        ("", "const a = 'p-[1rem]';"), ("", "const a = { sm: 'p-[1rem]' };"), ("", "const A = () => <Card room='p-[1rem]' />;"), ("", "set('p-[1rem]');"),
        // Another class can come along, and here both of them stay.
        ("", "const A = () => <div className={cn('p-[1rem]', b)} />;"), ("", "const A = () => <div className={`p-[1rem] ${b}`} />;"), ("", "const a = cva('p-[1rem]');"),
        // It ends up in a component of a package that nobody knows.
        (apart, "const A = () => <Card contentClassName='p-[1rem]' />;"), (apart, "const a = { className: 'p-[1rem]' }; const A = () => <Card {...a} />;"),
        (apart, "const a = cn('p-[1rem]'); const A = () => <Card className={a} />;"),
    ] {
        assert_eq!(by(&format!("{import} {src}")), [(By::Agent, "p-4".to_string())], "{src}");
    }
}

#[test]
fn replacements_keep_variants_sign_and_opacity() {
    for (class, want, by) in [
        ("hover:text-[var(--shop-ink)]/50", "hover:text-ink/50", By::Trueline),
        ("md:-mt-[1rem]", "md:-mt-4", By::Trueline),
        ("md:!mt-[1rem]", "md:!mt-4", By::Trueline),
        ("mt-[1rem]!", "mt-4!", By::Trueline),
        ("sm:top-[-8rem]", "sm:-top-32", By::Trueline),
        ("!-mt-[-1rem]", "!mt-4", By::Trueline),
        ("p-[16px]", "p-4", By::Agent),
        ("ring-[3px]", "ring-3", By::Agent),
        ("sm:border-t-[14px]", "sm:border-t-14", By::Agent),
        ("underline-offset-[3px]", "underline-offset-3", By::Agent),
        ("-outline-offset-[1px]", "-outline-offset-1", By::Agent),
        // The whole shadow is not its colour.
        ("shadow-[var(--shop-ink)]", "shadow-ink", By::Agent),
        ("hover:drop-shadow-(--shop-ink)", "hover:drop-shadow-ink", By::Agent),
        ("shadow-(color:--shop-ink)", "shadow-ink", By::Trueline),
        ("ring-[var(--shop-ink)]", "ring-ink", By::Trueline),
        ("text-[14px]", "text-sm", By::Agent),
        ("dark:bg-emerald-500", "dark:bg-success", By::Agent),
        ("ml-4", "ms-4", By::Agent),
        // Only the class itself, and not what it is about.
        ("[&_.left-nav]:left-4", "[&_.left-nav]:start-4", By::Agent),
        ("rounded-l-lg", "rounded-s-lg", By::Agent),
        ("sm:rounded-tl-lg", "sm:rounded-ss-lg", By::Agent),
        ("rounded-tr-lg", "rounded-se-lg", By::Agent),
        ("rounded-br-lg", "rounded-ee-lg", By::Agent),
        ("rounded-bl", "rounded-es", By::Agent),
    ] {
        assert_eq!(replacement(class), Some((want.to_string(), by)), "{class}");
    }
    // There is no warning token in this theme, so no class is suggested.
    assert_eq!(replacement("text-amber-500"), None);
    // Nor is there half a pixel in the scale. Tailwind 3 has few steps for lines, and there both classes for a shadow are the same.
    assert_eq!(replacement("border-[1.5px]"), None);
    assert_eq!(fixes("ring-[3px] shadow-[var(--shop-ink)]", |c| c.tailwind = 3), ["-?", "shadow-ink"]);
}

/// Classes that together do what they should, close to those that do not.
#[test]
fn classes_that_work_together() {
    let quiet = |jsx: &str| {
        let found = fired(jsx);
        assert!(!found.iter().any(|r| r.starts_with("reflow") || r.starts_with("focus-removed")), "{jsx} gave {found:?}");
    };
    let ring = "focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive";
    for classes in [
        // Only the colour changes, and the ring itself comes with focus.
        format!("{ring} aria-invalid:ring-destructive/20"),
        // The colour of the ring or of the edge still comes with focus.
        format!("{ring} aria-invalid:ring-3"),
        "focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:ring-3 aria-invalid:ring-destructive/20".to_string(),
        format!("{ring} aria-invalid:ring-3 aria-invalid:ring-destructive/20 aria-invalid:focus-visible:ring-ring"),
        format!("{ring} aria-invalid:ring-3 aria-invalid:ring-destructive/20 focus-visible:outline-2"),
    ] {
        quiet(&format!("<Checkbox aria-label='a' className='{classes}' />"));
    }
    let centred = "fixed top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2";
    for classes in [
        format!("{centred} w-full max-h-[85vh]"),
        format!("{centred} w-full overflow-y-auto h-dvh"),
        // A sign that the page loads.
        format!("{centred} text-muted-foreground"),
        // On the page itself, which scrolls.
        centred.replace("fixed", "absolute") + " w-full",
        "fixed top-4 inset-x-0 w-full".to_string(),
    ] {
        quiet(&format!("<Popup className='{classes}' />"));
    }
    let own = format!("<Popup look={{cva('{centred} w-full', {{ variants: {{ size: {{ sm: 'max-w-sm' }} }} }})}} />");
    assert!(fired(&own).contains(&"reflow".to_string()), "in a list of its own");
}

#[test]
fn a_replacement_never_changes_which_class_wins() {
    let by = |jsx: &str| {
        let fixes = run(jsx, |_| ()).findings.into_iter().filter(|f| f.found.contains('[')).filter_map(|f| f.fix);
        fixes.map(|f| f.by).collect::<Vec<_>>()
    };
    let one = |classes: &str| by(&format!("<p className=\"{classes}\">x</p>"));
    for classes in [
        "text-[var(--shop-ink)] text-current", "hover:text-[var(--shop-ink)] hover:text-current", "w-[8rem] w-40", "w-40 w-[8rem]",
    ] {
        assert_eq!(one(classes), [By::Agent], "{classes}");
    }
    for classes in [
        // It wins or loses as before, or the other one is about something else.
        "text-[var(--shop-ink)] text-white", "w-[8rem] w-24", "text-[var(--shop-ink)] text-lg text-center", "w-[8rem] md:w-40", "w-[8rem] w-40!", "p-[1rem] px-8",
    ] {
        assert_eq!(one(classes), [By::Trueline], "{classes}");
    }
    assert_eq!(by("<p className={`w-[8rem] ${wide ? \"w-40\" : \"\"}`}>x</p>"), [By::Agent], "in another text of the same list");
    assert_eq!(by("<p className=\"w-[8rem]\"><b className=\"w-40\">x</b></p>"), [By::Trueline], "another element");
}

#[test]
fn invented_and_raw_names() {
    let found = |class: &str, adopted: bool| {
        let r = run(&format!("<p className=\"{class}\">x</p>"), |c| {
            c.names = Some(Names::new([("--color-ink", "#111"), ("--color-paper", "#fff")], [".fancy-box {}"]));
            c.design = adopted.then(|| Design { private: [("brand-600".to_string(), vec!["primary".to_string()])].into(), ..Design::default() });
        });
        let text = |f: &Finding| format!("{} {}", f.rule, f.fix.as_ref().and_then(|x| x.replace.clone()).unwrap_or_default());
        r.findings.iter().map(text).collect::<Vec<_>>()
    };
    assert_eq!(found("hover:!bg-papr/50", false), ["unknown-token hover:!bg-paper/50"]);
    assert_eq!(found("bg-paper text-ink fancy-box top-bar p-3.5 group", true), Vec::<String>::new());
    assert_eq!(found("bg-brand-600/50", true), ["private-token bg-primary/50"]);
    assert_eq!(found("bg-(--primitive-brand-600)", true), ["private-token "]);
    // Without a design folder nothing is private, and the name just does not exist.
    assert_eq!(found("bg-brand-600", false), ["unknown-token "]);
}
