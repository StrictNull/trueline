//! Names, labels, keys and focus.

use super::{run, run_file, says};
use crate::component::Design;
use crate::finding::Level;

#[test]
fn an_image_needs_alt_and_a_drawing_does_not() {
    says("image-alt", &[
        ("import { Image } from 'lucide-react';", "<Image />", ""),
        ("import { Image } from 'react-konva';", "<Image image={a} />", ""),
        ("import { Image } from '@react-pdf/renderer';", "<Image src='a' />", ""),
        ("import { Image } from '@acme/icons-react';", "<Image />", ""),
        ("import { Image } from './AppIcons';", "<Image />", ""),
        ("import { ImageResponse } from 'next/og';", "<img src='a' />", ""),
        ("import Image from 'next/image';", "<Image src='a' />", "!"),
        ("import { Image } from '@unpic/react';", "<Image src='a' />", "!"),
        ("import { Image } from '@/lexicon/image';", "<Image src='a' />", "!"),
        ("", "<Image src='a' />", "!"),
        ("import { Image } from 'acme-gallery';", "<Image src='a' />", "?"),
        ("import { Image } from 'acme-gallery';", "<Image src='a' alt='' />", ""),
        // Without `alt`, and still with a name or without a need for one.
        ("", "<img src='a' role='presentation' />", ""),
        ("", "<img src='a' role='none' />", ""),
        ("", "<img src='a' aria-hidden='true' />", ""),
        ("", "<span aria-hidden><img src='a' /></span>", ""),
        ("", "<img src='a' aria-label='Map' />", ""),
        ("", "<img src='a' aria-labelledby='map' />", ""),
        ("", "<img src='a' role='img' />", "!"),
        ("", "<img src='a' aria-hidden={quiet} />", "!"),
        ("", "<img src='a' aria-hidden='false' />", "!"),
        ("", "<img src='a' aria-label='' />", "!"),
    ]);
}

#[test]
fn some_packages_connect_a_label_themselves() {
    let headless = "import { Field, Input, Label, Switch } from '@headlessui/react';";
    let aria = "import { Checkbox, Group, Input, Label, NumberField, TextField } from 'react-aria-components';";
    let radix = "import { Form, Label } from 'radix-ui';";
    let base = "import { Field } from '@base-ui/react/field'; import { Input } from '@base-ui/react/input';";
    let own = "import { TextField } from 'react-aria-components'; import { Input, Label } from './field';";
    says("field-label", &[
        (headless, "<Field><Label>Name</Label><Input /></Field>", ""),
        (headless, "<Switch.Group><Switch.Label>Mail</Switch.Label><Switch /></Switch.Group>", ""),
        ("import * as Headless from '@headlessui/react'; import { Input } from './input';", "<Headless.Field><Headless.Label>Name</Headless.Label><Input /></Headless.Field>", ""),
        (aria, "<TextField><Label>Name</Label><Input /></TextField>", ""),
        (aria, "<NumberField><Label>Count</Label><Group><Input /></Group></NumberField>", ""),
        (aria, "<TextField aria-label='Name'><Input /></TextField>", ""),
        (aria, "<Checkbox slot='selection' />", ""),
        (radix, "<Form.Field><Form.Label>Name</Form.Label><Form.Control asChild><input /></Form.Control></Form.Field>", ""),
        (radix, "<Label.Root>Name <input /></Label.Root>", ""),
        ("import * as Form from '@radix-ui/react-form';", "<Form.Field><Form.Label>Name</Form.Label><Form.Control asChild><textarea /></Form.Control></Form.Field>", ""),
        (base, "<Field.Root><Field.Label>Name</Field.Label><Input /></Field.Root>", ""),
        // The label can be the one of the package with other classes, and the props can hold a name.
        (own, "<TextField><Label>Name</Label><Input /></TextField>", "?"),
        (aria, "<TextField {...props}><Input /></TextField>", "?"),
        // No label, nothing that hands it on, and a field that does not connect anything.
        (headless, "<Field><Input /></Field>", "!"),
        (aria, "<TextField><Input /></TextField>", "!"),
        (aria, "<TextField><Label>Name</Label><input /></TextField>", "!"),
        (radix, "<Form.Field><Form.Label>Name</Form.Label><input /></Form.Field>", "!"),
        (headless, "<div><Label>Name</Label><Input /></div>", "!"),
        ("import { Field, Label } from './field'; import { Input } from './input';", "<Field><Label>Name</Label><Input /></Field>", "!"),
        ("import { Input } from '@headlessui/react'; import { Field, Label } from './field';", "<Field><Label>Name</Label><Input /></Field>", "!"),
    ]);
}

#[test]
fn another_element_can_show_the_focus() {
    says("focus-removed", &[
        ("", "<button className='group outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", ""),
        ("", "<button className='group/row outline-none'><b><i className='dark:group-focus/row:underline'>x</i></b></button>", ""),
        ("", "<button className='group/row group outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", ""),
        ("", "<button className='outline-none'><b className='in-focus-visible:ring-2'>x</b></button>", ""),
        ("", "<div><input type='checkbox' aria-label='a' className='peer outline-none' /><i className='peer-focus-visible:ring-2' /></div>", ""),
        ("", "<div><input type='radio' aria-label='a' className='peer/one outline-none' />{on && <i className='peer-focus-visible/one:ring-2' />}</div>", ""),
        ("", "<label className='group'><input type='checkbox' className='outline-none' /><i className='group-focus-within:ring-2' /></label>", ""),
        ("", "<label className='group'><input type='checkbox' className='outline-none' /><i className='group-has-[:focus-visible]:ring-2' /></label>", ""),
        // A component can know that something in it has focus.
        ("", "<Group className='group'><button className='outline-none'>x</button><i className='group-focus-visible:ring-2' /></Group>", ""),
        // Nothing has the mark, it has another name, or it is around the element and never has focus itself.
        ("", "<button className='outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", "!"),
        ("", "<button className='group/row outline-none'><b className='group-focus-visible:ring-2'>x</b></button>", "!"),
        ("", "<button className='group outline-none'><b className='group-focus-visible/row:ring-2'>x</b></button>", "!"),
        ("", "<div className='group'><button className='outline-none'>x</button><i className='group-focus-visible:ring-2' /></div>", "!"),
        // It stands somewhere else, or shows something else.
        ("", "<><button className='group outline-none'>x</button><b className='group-focus-visible:ring-2'>x</b></>", "!"),
        ("", "<div><i className='peer-focus-visible:ring-2' /><button className='peer outline-none'>x</button></div>", "!"),
        ("", "<div><button className='peer outline-none'>x</button><p><i className='peer-focus-visible:ring-2' /></p></div>", "!"),
        ("", "<button className='group outline-none'><b className='group-hover:underline'>x</b></button>", "!"),
        ("", "<button className='group outline-none'><b className='group-focus-visible:outline-none'>x</b></button>", "!"),
    ]);
}

/// After `outline-none` an outline has no style in Tailwind 4, and no colour in Tailwind 3. A width brings neither back.
#[test]
fn an_outline_that_does_not_come_back() {
    let says = |classes: &str, tailwind: u32| {
        let r = run(&format!("<button className='{classes}'>x</button>"), |c| c.tailwind = tailwind);
        r.findings.into_iter().find(|f| f.rule == "focus-removed").map(|f| f.message)
    };
    for (classes, is_shown) in [
        ("outline-none focus-visible:outline-2", [false, false]), ("outline-hidden focus-visible:outline-2", [false, false]),
        ("outline-none focus-visible:outline-solid", [true, false]), ("outline-none focus-visible:outline-primary", [false, true]),
        ("focus:outline-none focus-visible:outline-2 focus-visible:outline-dashed", [true, false]),
        ("outline-none focus-visible:outline-[var(--primary)]", [false, true]),
        ("outline-none focus-visible:outline-offset-2", [false, false]), ("outline-none focus:shadow-none", [false, false]),
        ("outline-none focus:bg-transparent", [false, false]), ("outline-none focus:bg-primary", [true, true]),
        // Here it only goes for people who use a mouse.
        ("not-focus-visible:outline-none focus-visible:outline-2", [true, true]),
    ] {
        assert_eq!([4, 3].map(|tailwind| says(classes, tailwind).is_none()), is_shown, "{classes}");
    }
    let with = |tailwind: u32| says("outline-none focus-visible:outline-2", tailwind).unwrap();
    let start = "Hides the focus outline and shows nothing in its place. Next to `outline-none`, `focus-visible:outline-2` also needs a";
    assert_eq!(with(4), format!("{start} style: add `focus-visible:outline-solid`."));
    assert_eq!(with(3), format!("{start} colour."));
}

#[test]
fn keys_can_work_through_a_parent() {
    says("static-click", &[
        ("", "<div role='tablist' onKeyDown={move}><div role='tab' onClick={pick}>x</div></div>", ""),
        ("", "<div onKeyDown={move}><ul role='menu'><li role='menuitemcheckbox' onClick={pick}>x</li></ul></div>", ""),
        ("", "<div role='radiogroup' {...keys}><div role='radio' onClick={pick}>x</div></div>", ""),
        // The parent is in another file, or a component.
        ("", "<div role='tab' onClick={pick}>x</div>", ""),
        ("", "<div role='radio' onClick={pick}>x</div>", ""),
        ("", "<div role='menuitemradio' onClick={pick}>x</div>", ""),
        ("", "<div role='row' onClick={pick}>x</div>", ""),
        ("", "<RadioGroup role='radiogroup'><div role='radio' onClick={pick}>x</div></RadioGroup>", ""),
        ("", "<div role='tablist'><div role='tab' onClick={pick}>x</div></div>", "!"),
        ("", "<div role='menu'><div><div role='menuitemradio' onClick={pick}>x</div></div></div>", "!"),
        ("", "<div {...props}><div role='grid'><div role='row' onClick={pick}>x</div></div></div>", "!"),
        ("", "<table><tbody><tr role='row' onClick={pick}><td>x</td></tr></tbody></table>", "!"),
        // Nothing around a button does its work.
        ("", "<div onKeyDown={move}><div role='button' onClick={pick}>x</div></div>", "!"),
    ]);
}

/// Trueline's `Field` gives its label to controls that know it, and a plain `<input>` does not.
#[test]
fn a_label_reaches_what_the_field_knows() {
    let found = |control: &str, contracts: &[&str]| {
        let imports = "import { Input } from \"@/components/ui/input\"; import { Input as Plain } from \"@base-ui/react/input\";";
        let jsx = format!("<Field><FieldLabel>Name</FieldLabel>{control}</Field>");
        let r = run_file(&format!("{imports} export const A = () => {jsx};"), |c| {
            c.design = Some(Design { contracts: contracts.iter().map(|n| n.to_string()).collect(), ..Design::default() });
        });
        r.findings.iter().filter(|f| f.rule == "field-label").map(|f| f.level).collect::<Vec<_>>()
    };
    assert_eq!(found("<Input />", &["field", "input"]), []);
    assert_eq!(found("<Select><SelectTrigger /></Select>", &["field", "select"]), []);
    assert_eq!(found("<Checkbox />", &["field", "checkbox"]), []);
    assert_eq!(found("<Plain />", &["field"]), []);
    // One that the project had already. It can be made with Base UI, and then it knows the field too.
    assert_eq!(found("<Input />", &["field"]), [Level::Warn]);
    assert_eq!(found("<FieldControl render={<Input />} />", &["field"]), []);
    assert_eq!(found("<FieldControl render={<input type=\"email\" />} />", &["field"]), []);
    assert_eq!(found("<input type=\"email\" />", &["field", "input"]), [Level::Block]);
    assert_eq!(found("<div><textarea /></div>", &["field", "input"]), [Level::Block]);
    assert_eq!(found("<input id=\"name\" /><label htmlFor=\"name\">Name</label>", &["field"]), []);
    // A field of the project itself, without a contract.
    assert_eq!(found("<Input />", &["input"]), [Level::Block]);
}
