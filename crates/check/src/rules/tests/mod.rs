mod colors;
mod elements;
mod names;
mod sizes;

use crate::component::{self, Design};
use crate::finding::{By, Fix, Level};
use crate::rules::context::{Context, Files};
use crate::rules::{FileResult, check_file};
use crate::source;
use std::collections::BTreeSet;
use std::path::Path;
use trueline_tokens::css::Theme;
use trueline_tokens::shadcn;

const CSS: &str = "
@theme inline { --color-primary: var(--primary); --color-ink: var(--shop-ink); --color-success: var(--success); }
:root { --background: #fff; --foreground: #111; --primary: #f97316; --primary-foreground: #fff; --shop-ink: #111; --shop-soft: #555; --success: #166534; }
.dark { --background: #111; --foreground: #eee; }";

fn run(jsx: &str, change: impl Fn(&mut Context)) -> FileResult {
    run_file(&format!("import {{ Trash }} from 'lucide-react';\nexport const A = () => (<>\n{jsx}\n</>);"), change)
}

fn run_file(src: &str, change: impl Fn(&mut Context)) -> FileResult {
    let theme = Theme::parse(CSS);
    let mut context = Context {
        modes: theme.modes(shadcn::is_theme_color),
        theme,
        unseen: BTreeSet::new(),
        variables: ["--shop-ink", "--shop-soft", "--primary"].map(str::to_string).into(),
        set_apart: BTreeSet::new(),
        looked_up: BTreeSet::new(),
        is_part: false,
        variable_prefixes: BTreeSet::new(),
        files: Files::default(),
        tailwind: 4,
        global_focus: false,
        names: None,
        #[cfg(feature = "fs")]
        names3: None,
        design: None,
    };
    change(&mut context);
    let facts = source::read(Path::new("a.tsx"), src);
    assert!(!facts.failed, "did not parse: {src}");
    check_file("a.tsx", src, &facts, &context)
}

/// Rules that fired, with `!` for the ones that block.
fn fired(jsx: &str) -> Vec<String> {
    marks(&run(jsx, |_| {}))
}

fn marks(r: &FileResult) -> Vec<String> {
    r.findings.iter().map(|f| format!("{}{}", f.rule, if f.level == Level::Block { "!" } else { "" })).collect()
}

/// What one rule says about each of these, as `!` when it blocks, `?` when it warns and nothing when it is quiet. The first
/// part is what stands above the component.
fn says(rule: &str, all: &[(&str, &str, &str)]) {
    for (above, jsx, want) in all {
        let r = run_file(&format!("{above}\nexport const A = () => (<>\n{jsx}\n</>);"), |_| {});
        let got: String = r.findings.iter().filter(|f| f.rule == rule).map(|f| if f.level == Level::Block { '!' } else { '?' }).collect();
        assert_eq!(got, *want, "{rule} for {above} {jsx}");
    }
}

fn replacement(class: &str) -> Option<(String, By)> {
    let r = run(&format!("<p className=\"{class}\">x</p>"), |_| {});
    r.findings.iter().find_map(|f| f.fix.as_ref().and_then(|x| Some((x.replace.clone()?, x.by))))
}

/// The replacement for each class in a list, and whether it is certain to look the same.
fn fixes(classes: &str, change: impl Fn(&mut Context)) -> Vec<String> {
    let show = |f: Fix| format!("{}{}", f.replace.unwrap_or_else(|| "-".into()), if f.by == By::Trueline { "" } else { "?" });
    run(&format!("<p className=\"{classes}\">x</p>"), change).findings.into_iter().filter_map(|f| f.fix).map(show).collect()
}

#[test]
fn every_rule_is_on_the_list() {
    let (mut left, mut found) = (vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")], 0);
    while let Some(path) = left.pop() {
        if path.is_dir() {
            left.extend(std::fs::read_dir(path).unwrap().flatten().map(|file| file.path()));
            continue;
        }
        let text = std::fs::read_to_string(path).unwrap();
        for part in text.split("\", Level::").take(text.matches("\", Level::").count()) {
            let name = part.rsplit('"').next().unwrap();
            assert!(name == "\\" || crate::finding::RULES.contains(&name), "{name} is missing in finding.rs");
            found += 1;
        }
    }
    assert!(found > 20, "only {found} rules were found in the code");
    assert!(crate::finding::RULES.is_sorted());
}

/// Everything in here is correct code. A finding is a false alarm.
#[test]
fn stays_quiet_about_correct_code() {
    for jsx in [
        "<p className='bg-primary/10 text-ink p-4 rounded-lg'>x</p>",
        "<p className='w-[calc(100%-2rem)] h-[40vh] w-[50%] grid-cols-[1fr_auto]'>x</p>",
        "<p className='w-[var(--radix-select-trigger-width)]'>x</p>",
        "<p className='text-[var(--missing,#fff)]'>x</p>",
        "<div className='absolute inset-0 bg-black/50' />",
        "<a href='#abc' id='#fff'>x</a>",
        "<button aria-label='Delete'><Trash /></button>",
        "<button><Trash /> Delete</button>",
        "<button><Trash /><span className='sr-only'>Delete</span></button>",
        "<IconButton label='Undo'><Trash /></IconButton>",
        "<Button {...props}><Trash /></Button>",
        "<label>Name <input /></label>",
        "<FieldLabel>Accept <Checkbox /></FieldLabel>",
        "<><Label htmlFor='n'>Name</Label><Input id='n' /></>",
        "<Input id={id} />",
        "<FormControl><Input /></FormControl>",
        "<input type='hidden' />",
        "<input type='file' className='sr-only' />",
        "<Field label='Name'><Input /></Field>",
        "<div role='option' tabIndex={-1} onClick={pick}>x</div>",
        "<div onClick={(e) => e.stopPropagation()}>x</div>",
        "<div role='button' tabIndex={0} onKeyDown={k} onClick={go}>x</div>",
        "<img src='a' alt='' />",
        "<button className='outline-none focus-visible:ring-2'>x</button>",
        "<div className='focus-within:ring-2'><select aria-label='a' className='outline-none' /></div>",
        "<button className={`outline-none ${focused ? 'bg-muted' : ''}`}>x</button>",
        "<div tabIndex={0}>x</div>",
        "<span className='bg-primary' />",
        "<span className='bg-primary text-white'><AcmeLogo className='size-5' /></span>",
        "<button><AcmeLogo className='size-5' /></button>",
    ] {
        let blocking: Vec<_> = fired(jsx).into_iter().filter(|r| r.ends_with('!')).collect();
        assert!(blocking.is_empty(), "{jsx} gave {blocking:?}");
    }
}

#[test]
fn finds_what_it_should() {
    for (jsx, rule) in [
        ("<p className='text-emerald-500'>x</p>", "palette-class!"),
        ("<p className={on ? 'bg-red-50' : ''}>x</p>", "palette-class!"),
        ("<p className='text-white'>x</p>", "palette-class"),
        ("<p className='w-[37px]'>x</p>", "raw-size!"),
        ("<p className='leading-[0.98]'>x</p>", "raw-size!"),
        ("<p className='text-[10px]'>x</p>", "small-text"),
        ("<p className='font-extralight text-4xl'>x</p>", "thin-text"),
        ("<p className='font-light'>x</p>", "thin-text"),
        ("<p className='text-sm font-light'>x</p>", "thin-text"),
        ("<p className='bg-[#fff]'>x</p>", "raw-color!"),
        ("<p className='shadow-[0_1px_2px_rgba(0,0,0,0.1)]'>x</p>", "raw-color!"),
        ("<p style={{ color: '#fff' }}>x</p>", "raw-color!"),
        ("<path fill='#ff0000' />", "raw-color!"),
        ("<Swatch color='#ff0000' />", "raw-color"),
        ("<p className='text-[var(--shop-soft)]'>x</p>", "token-syntax"),
        ("<p className='text-[var(--nope)]'>x</p>", "unknown-token!"),
        ("<p className={`bg-${color}-500`}>x</p>", "dynamic-class"),
        ("<p className='ml-4'>x</p>", "physical-direction"),
        ("<img src='a' />", "image-alt!"),
        ("<button><Trash /></button>", "control-name!"),
        ("<input placeholder='Name' />", "field-label!"),
        ("<div><Label>Name</Label><Input /></div>", "field-label!"),
        ("<Input id='n' />", "field-label"),
        ("<div onClick={go}>x</div>", "static-click!"),
        ("<div onClick={go}><button>x</button></div>", "static-click"),
        ("<div className='fixed inset-0' onClick={close} />", "static-click"),
        ("<button className='outline-none'>x</button>", "focus-removed!"),
        ("<input aria-label='a' className='outline-none' />", "focus-removed"),
        ("<SelectTrigger><SelectValue /></SelectTrigger>", "field-label!"),
        ("<div><Label>Paid</Label><Switch checked={on} /></div>", "field-label!"),
        ("<SettingRow title='Paid'><Switch checked={on} /></SettingRow>", "field-label"),
        ("<Checkbox checked={on} className='focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:ring-3 aria-invalid:ring-destructive/20' aria-label='a' />", "focus-removed"),
        ("<Popup className={cn('fixed top-1/2 left-1/2 w-full max-w-lg', '-translate-x-1/2 -translate-y-1/2', className)} />", "reflow"),
        ("<div tabIndex={2}>x</div>", "tab-order!"),
        ("<button className='size-4'>x</button>", "target-size"),
        ("<p className='bg-emerald-600 text-white'>x</p>", "contrast-text!"),
        ("<button className='bg-emerald-500 text-white' aria-label='a'><Trash /></button>", "contrast-ui!"),
        ("<span className='bg-emerald-500 text-white'><Trash /></span>", "contrast-ui"),
    ] {
        let got = fired(jsx);
        assert!(got.iter().any(|r| r == rule), "{jsx} should give {rule}, gave {got:?}");
    }
}

#[test]
fn what_a_design_already_settles() {
    let contract = |name: &str| {
        let yaml = format!("contract: 1\nname: {name}\nsummary: x\ncategory: forms\nparts: {{ root: {{ required: true }} }}\nstates: [rest]
tokens: {{ root: {{ background: color.surface.page, color: color.text.default }} }}
accessibility: {{ role: checkbox, contrast: [{{ part: root.color, on: root, min: 4.5 }}] }}\nguidance: {{ do: [x], avoid: [x] }}\n");
        trueline_contracts::Contract::parse(&yaml).unwrap()
    };
    let rules = |jsx: &str, name: Option<&str>| {
        let r = run(jsx, |c| {
            let part = |name: &str| component::Component { contract: contract(name), file: String::new(), borrowed: BTreeSet::new() };
            c.design = name.map(|n| Design {
                contracts: [n.to_string()].into(),
                components: [("a.tsx".to_string(), part(n))].into(),
                colors: [("background".to_string(), "color.text.default".to_string())].into(),
                ..Design::default()
            });
        });
        r.findings.iter().map(|f| f.rule).filter(|r| !r.starts_with("contract-")).collect::<Vec<_>>()
    };
    // A tick that only shows on a checked background, which the contract measures.
    let tick = "<p className='bg-white text-background'>x</p>";
    assert!(rules(tick, None).contains(&"contrast-text"));
    assert!(!rules(tick, Some("tick")).contains(&"contrast-text"));
    // The tokens measure this pair, whatever the project calls it. What they need for a line is too little for text.
    let measured = |on: &str, min: f64| {
        let names = [("background", "color.text.default"), ("white", "color.surface.page")];
        let r = run(tick, |c| {
            c.design = Some(Design {
                colors: names.map(|(class, token)| (class.to_string(), token.to_string())).into(),
                measured: [(("color.text.default".to_string(), on.to_string()), min)].into(),
                ..Design::default()
            });
        });
        !r.findings.iter().any(|f| f.rule == "contrast-text")
    };
    assert!(measured("color.surface.page", 4.5) && !measured("color.surface.page", 3.0) && !measured("color.surface.raised", 4.5));
}

#[test]
fn exceptions_need_a_reason() {
    let r = run("{/* trueline-allow raw-size: matches the printed ticket */}\n<p className='w-[302px]'>x</p>\n<p className='w-[303px]'>x</p>", |_| {});
    assert_eq!(r.excepted.len(), 1);
    assert_eq!(r.findings.iter().map(|f| f.found.as_str()).collect::<Vec<_>>(), ["w-[303px]"]);
    let r = run("{/* trueline-allow raw-size */}\n<p className='w-[302px]'>x</p>", |_| {});
    assert_eq!(r.findings.iter().map(|f| f.rule).collect::<Vec<_>>(), ["exception-reason", "raw-size"]);
    // A name that does not exist would let nothing through, and nobody would see why.
    let r = run("{/* trueline-allow raw-sizes: ticket */}\n<p className='w-[302px]'>x</p>", |_| {});
    assert_eq!(r.findings.iter().map(|f| f.rule).collect::<Vec<_>>(), ["exception-reason", "raw-size"]);
    assert_eq!(r.findings[0].message, "There is no rule called `raw-sizes`, so this exception does nothing. Did you mean `raw-size`?");
    let r = run("{/* trueline-allow target-size: the map has a list beside it */}\n<p>x</p>", |_| {});
    assert_eq!(r.findings.len(), 0, "a rule that only the browser knows is one too");
    // It covers one rule, not everything on the line.
    let r = run("{/* trueline-allow raw-size: ticket */}\n<p className='w-[302px] bg-[#fff]'>x</p>", |_| {});
    assert_eq!(r.findings.iter().map(|f| f.rule).collect::<Vec<_>>(), ["raw-color"]);
}

#[test]
fn project_settings_matter() {
    let count = |jsx: &str, change: fn(&mut Context)| run(jsx, change).findings.len();
    assert_eq!(count("<button className='outline-none'>x</button>", |c| c.global_focus = true), 0);
    assert_eq!(count("<button className='outline-none shadow-none'>x</button>", |c| c.global_focus = true), 1);
    assert_eq!(count("<p style={{ fill: 'var(--color-sold)' }}>x</p>", |c| c.tailwind = 3), 1);
    assert_eq!(count("<p style={{ fill: 'var(--color-sold)' }}>x</p>", |c| {
        c.tailwind = 3;
        c.variable_prefixes.insert("--color-".into());
    }), 0);
    // Tailwind 4 provides --spacing, Tailwind 3 does not.
    let jsx = "<p className='gap-[calc(var(--spacing)*4)]'>x</p>";
    assert_eq!((count(jsx, |_| {}), count(jsx, |c| c.tailwind = 3)), (0, 1));
}
