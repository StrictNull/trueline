use super::{Content, Facts, Place, read};
use std::path::Path;

fn facts(src: &str) -> Facts {
    let f = read(Path::new("a.tsx"), src);
    assert!(!f.failed, "did not parse: {src}");
    f
}

fn content(src: &str) -> Content {
    let icons = "import { Trash, Loader2 } from 'lucide-react'; import { FaTrash } from 'react-icons/fa'; import { Heart } from '@phosphor-icons/react';";
    facts(&format!("{icons} export const A = () => {src}")).elements[0].content
}

/// The parser leaves out the `\r` in a text over several lines, and every place has to be the one in the file.
#[test]
fn a_text_with_the_line_ends_of_windows() {
    for end in ["\n", "\r\n"] {
        let src = ["const A = () => <a className={`", "  flex", "  after:content-['→'] ${more} p-[1rem]", "`}>x</a>;"].join(end);
        let texts: Vec<(String, usize)> = facts(&src).texts.into_iter().map(|t| (t.text, t.start)).collect();
        assert_eq!(texts.len(), 2);
        assert!(texts.iter().all(|(text, start)| src[*start..].starts_with(text.as_str())) && texts[1].0.starts_with(" p-[1rem]"), "{texts:?}");
    }
}

#[test]
fn a_variable_that_is_only_read_is_not_set() {
    let of = |code: &str| facts(&format!("export const paint = () => {code};")).variables;
    assert!(of("getComputedStyle(page).getPropertyValue('--moss')").is_empty());
    assert_eq!(of("page.style.setProperty('--moss', color)").len(), 1);
    assert_eq!(of("page.style.setProperty('--moss', getComputedStyle(page).getPropertyValue('--fern'))").into_iter().collect::<Vec<_>>(), ["--moss"]);
    assert_eq!(of("getComputedStyle(set({ '--fern': color })).getPropertyValue('--moss')").into_iter().collect::<Vec<_>>(), ["--fern"]);
}

#[test]
fn button_content() {
    for (src, want) in [
        ("<button><Trash /></button>", Content::Icon),
        ("<button> <svg/> </button>", Content::Icon),
        ("<button><Trash /> Delete</button>", Content::Text),
        ("<button><Trash /><span className='sr-only'>Delete</span></button>", Content::Text),
        ("<button>{label}</button>", Content::Unknown),
        ("<button>{busy ? <Loader2 /> : <Trash />}</button>", Content::Icon),
        ("<button>{busy ? <Loader2 /> : 'Save'}</button>", Content::Unknown),
        ("<button>{busy && <Loader2 />}</button>", Content::Icon),
        ("<button><Avatar user={u} /></button>", Content::Unknown),
        ("<button><AcmeLogo className='size-5' /></button>", Content::Graphic),
        ("<button><AcmeLogo className='size-5' />{label}</button>", Content::Unknown),
        ("<button><Tile className='size-5'>{label}</Tile></button>", Content::Unknown),
        ("<button><img src='a' alt='Home' /></button>", Content::Text),
        ("<button><img src='a' alt='' /></button>", Content::Icon),
        ("<button></button>", Content::Empty),
        ("<button><item.icon /></button>", Content::Icon),
        // A `<title>` is a name, also when a package makes it. A hidden icon has none.
        ("<button><svg><title>Delete</title></svg></button>", Content::Text),
        ("<button><Trash><title>Delete</title></Trash></button>", Content::Text),
        ("<button><Trash aria-hidden><title>Delete</title></Trash></button>", Content::Icon),
        ("<button><FaTrash title='Delete' /></button>", Content::Text),
        ("<button><FaTrash title={t('delete')} /></button>", Content::Text),
        ("<button><FaTrash title='' /></button>", Content::Icon),
        ("<button><Heart alt='Save' /></button>", Content::Text),
        ("<button><Trash title='Delete' /></button>", Content::Icon),
    ] {
        assert_eq!(content(src), want, "{src}");
    }
}

#[test]
fn class_text_is_found_wherever_it_lives() {
    let src = r#"const s = { paid: "bg-emerald-100" };
const v = cva("base", { variants: { size: { sm: "h-8" } } });
const A = () => <div className={cn("a", on ? "b" : `c-${x} d`, { "e": yes })} style={{ color: "red" }} iconClassName="f" />"#;
    let f = facts(src);
    let get = |t: &str| f.texts.iter().find(|x| x.text == t).unwrap_or_else(|| panic!("missing {t}"));
    assert_eq!(get("bg-emerald-100").place, Place::Property("paid".into()));
    assert_eq!(get("h-8").place, Place::Class);
    for t in ["a", "b", "e"] {
        assert_eq!((get(t).place.clone(), get(t).element), (Place::Class, Some(0)), "{t}");
    }
    assert!(get("c-").open_end && get(" d").open_start);
    assert_eq!(get("red").place, Place::Style("color".into()));
    assert_eq!(get("f").element, None);
    assert!(f.texts.iter().all(|t| src[t.start..].starts_with(&t.text)));
}

/// What code looks for is no class, also when it stands between them.
#[test]
fn texts_that_are_only_compared() {
    let f = facts(r#"
const A = ({ c }) => <p className={cn(c === "a1" ? "b1" : "", sizes["a2"], c.includes("a3") && "b2", c.replace("a4", "o1"), ["a5"].includes(c) && { "b3": c != "a6" })} />;
const to = (c) => { switch (c) { case "a7": return "o2"; } return "a8" in c ? "o3" + c.indexOf("a9") : c.at("o4"); };"#);
    let with = |start: &str| f.texts.iter().filter(|t| t.text.starts_with(start)).map(|t| t.place.clone()).collect::<Vec<_>>();
    assert_eq!(with("a"), vec![Place::Compared; 9]);
    assert_eq!(with("b"), vec![Place::Class; 3]);
    assert_eq!(with("o"), vec![Place::Other; 4]);
}

#[test]
fn where_a_name_comes_from() {
    let f = facts(r#"
import Photo, { Image as Picture, type Shape } from "acme";
import * as Form from "acme/form";
import type { Kind } from "kinds";
import "acme/styles.css";
const A = () => <Form.Field />;"#);
    let of = |name: &str| f.origin(name).map(|(from, name)| format!("{from} {name}"));
    assert_eq!(of("Photo").as_deref(), Some("acme default"));
    assert_eq!(of("Picture").as_deref(), Some("acme Image"));
    assert_eq!(of("Form.Field").as_deref(), Some("acme/form Field"));
    assert_eq!(of("Picture.Root").as_deref(), Some("acme Image.Root"));
    assert_eq!([of("Shape"), of("Kind"), of("Other")], [None, None, None], "a type is no element");
}

#[test]
fn options_of_a_component() {
    let f = facts(r#"
const look = cva("base", {
  variants: { size: { sm: "h-8", "icon-only": ["h-9", big && "w-9"] }, wide: { true: "w-full" } },
  compoundVariants: [{ size: "sm", class: "p-1" }],
  defaultVariants: { size: "sm", wide: false },
});
interface A { side?: "top" | "end"; label: string }
export type B = Omit<Base, "className"> & { busy?: boolean };
export function C({ side = "top", busy, ...props }: A & B) { return <p className={look({ size: "icon-only" })} {...props} />; }"#);
    let prop = |name: &str, variant| f.props.iter().filter(|p| p.name == name && p.variant == variant).collect::<Vec<_>>();
    let list = |v: &[&str]| Some(v.iter().map(|v| (*v).to_string()).collect::<Vec<_>>());
    assert_eq!((prop("size", true)[0].values.clone(), prop("size", true)[0].default.as_deref()), (list(&["sm", "icon-only"]), Some("sm")));
    assert_eq!((prop("wide", true)[0].values.clone(), prop("wide", true)[0].default.as_deref()), (list(&["true"]), Some("false")));
    assert_eq!(prop("side", false)[0].values, list(&["top", "end"]));
    assert_eq!(prop("side", false)[1].default.as_deref(), Some("top"));
    assert!(!prop("busy", false).is_empty() && prop("className", false).is_empty());
    let classes: Vec<&str> = f.texts.iter().filter(|t| t.place == Place::Class).map(|t| t.text.as_str()).collect();
    assert_eq!(classes, ["base", "h-8", "h-9", "w-9", "w-full", "p-1"]);
}

#[test]
fn family_tree() {
    let f = facts("const A = () => <a><b><c/></b><d/></a>");
    assert_eq!(f.descendants(0).count(), 3);
    assert_eq!(f.descendants(1).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["c"]);
    assert_eq!(f.ancestors(2).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["b", "a"]);
}
